//! Online masked PPO: the agent acts in the live game, transitions accumulate, and every `rollout`
//! transitions the weights are updated in place (clipped policy loss + value loss - entropy + JEPA loss).

use std::path::{Path, PathBuf};

use anyhow::Result;
use rand::Rng;
use serde::{Deserialize, Serialize};
use tch::nn::{self, OptimizerConfig};
use tch::{Device, Kind, Tensor};

use crate::encode::{ActionObs, StateObs};
use crate::model::{Agent, NetConfig};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PpoConfig {
    pub gamma: f64,
    pub lambda: f64,
    pub clip: f64,
    pub epochs: usize,
    pub lr: f64,
    pub value_coef: f64,
    pub entropy_coef: f64,
    pub jepa_coef: f64,
    pub tau: f64,
    pub rollout: usize,
    pub max_grad_norm: f64,
}

impl Default for PpoConfig {
    fn default() -> Self {
        Self {
            gamma: 0.99,
            lambda: 0.95,
            clip: 0.2,
            epochs: 4,
            lr: 3e-4,
            value_coef: 0.5,
            entropy_coef: 0.01,
            jepa_coef: 0.5,
            tau: 0.99,
            rollout: 128,
            max_grad_norm: 0.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Transition {
    pub state: StateObs,
    pub options: Vec<ActionObs>,
    pub chosen: usize,
    pub logp: f32,
    pub value: f32,
    pub reward: f32,
    pub done: bool,
    pub next_state: StateObs,
}

#[derive(Debug, Clone, Copy)]
pub struct Decision {
    pub index: usize,
    pub logp: f32,
    pub value: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct UpdateStats {
    pub policy_loss: f64,
    pub value_loss: f64,
    pub entropy: f64,
    pub jepa_loss: f64,
    pub transitions: usize,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Meta {
    updates: u64,
    transitions: u64,
}

pub struct Learner {
    pub agent: Agent,
    pub cfg: PpoConfig,
    pub updates: u64,
    pub transitions: u64,
    pub dir: PathBuf,
    optimizer: nn::Optimizer,
    buffer: Vec<Transition>,
}

/// Generalized advantage estimation; `next_values[t]` is V(s'_t).
pub fn gae(
    rewards: &[f32],
    values: &[f32],
    next_values: &[f32],
    dones: &[bool],
    gamma: f64,
    lambda: f64,
) -> (Vec<f32>, Vec<f32>) {
    let mut advantages = vec![0.0f32; rewards.len()];
    let mut running = 0.0f64;
    for t in (0..rewards.len()).rev() {
        let alive = if dones[t] { 0.0 } else { 1.0 };
        let delta = f64::from(rewards[t]) + gamma * f64::from(next_values[t]) * alive
            - f64::from(values[t]);
        running = delta + gamma * lambda * alive * running;
        advantages[t] = running as f32;
    }
    let returns = advantages.iter().zip(values).map(|(a, v)| a + v).collect();
    (advantages, returns)
}

/// Samples an index from a probability vector.
pub fn sample(probs: &[f32], rng: &mut impl Rng) -> usize {
    let mut draw = rng.random::<f32>() * probs.iter().sum::<f32>();
    for (index, p) in probs.iter().enumerate() {
        draw -= p;
        if draw <= 0.0 {
            return index;
        }
    }
    probs.len() - 1
}

impl Learner {
    pub fn load_or_new(dir: &Path, cfg: PpoConfig, device: Device) -> Result<(Self, bool)> {
        let (agent, loaded) = Agent::load_or_new(dir, NetConfig::default(), device);
        let optimizer = nn::Adam::default().build(&agent.vs, cfg.lr)?;
        let meta: Meta = std::fs::read_to_string(dir.join("meta.json"))
            .ok()
            .filter(|_| loaded)
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let learner = Self {
            agent,
            cfg,
            updates: meta.updates,
            transitions: meta.transitions,
            dir: dir.to_path_buf(),
            optimizer,
            buffer: Vec::new(),
        };
        Ok((learner, loaded))
    }

    pub fn act(&self, state: &StateObs, options: &[ActionObs], rng: &mut impl Rng) -> Decision {
        let (probs, value) = self.agent.evaluate(state, options);
        let index = sample(&probs, rng);
        Decision {
            index,
            logp: probs[index].max(1e-8).ln(),
            value,
        }
    }

    pub fn pending(&self) -> usize {
        self.buffer.len()
    }

    /// Stores a transition; updates the weights once a full rollout is collected.
    pub fn record(&mut self, transition: Transition) -> Result<Option<UpdateStats>> {
        self.buffer.push(transition);
        self.transitions += 1;
        if self.buffer.len() < self.cfg.rollout {
            return Ok(None);
        }
        self.update().map(Some)
    }

    pub fn update(&mut self) -> Result<UpdateStats> {
        let batch = std::mem::take(&mut self.buffer);
        if batch.is_empty() {
            return Ok(UpdateStats::default());
        }
        let next_states: Vec<&StateObs> = batch.iter().map(|t| &t.next_state).collect();
        let next_values: Vec<f32> = tch::no_grad(|| {
            let z = self.agent.encode(&next_states);
            Vec::<f32>::try_from(self.agent.value(&z).to_device(Device::Cpu)).unwrap_or_default()
        });
        let rewards: Vec<f32> = batch.iter().map(|t| t.reward).collect();
        let values: Vec<f32> = batch.iter().map(|t| t.value).collect();
        let dones: Vec<bool> = batch.iter().map(|t| t.done).collect();
        let (advantages, returns) = gae(
            &rewards,
            &values,
            &next_values,
            &dones,
            self.cfg.gamma,
            self.cfg.lambda,
        );
        let adv = normalize(&advantages);
        let mut stats = UpdateStats {
            transitions: batch.len(),
            ..Default::default()
        };
        for _ in 0..self.cfg.epochs {
            stats = self.epoch(&batch, &adv, &returns)?;
            self.agent.update_target(self.cfg.tau);
        }
        self.updates += 1;
        self.save()?;
        Ok(stats)
    }

    fn epoch(&mut self, batch: &[Transition], adv: &[f32], returns: &[f32]) -> Result<UpdateStats> {
        let device = self.agent.device();
        let states: Vec<&StateObs> = batch.iter().map(|t| &t.state).collect();
        let next_states: Vec<&StateObs> = batch.iter().map(|t| &t.next_state).collect();
        let z = self.agent.encode(&states);
        let target = self.agent.encode_target(&next_states);
        let mut policy_terms = Vec::with_capacity(batch.len());
        let mut entropy_terms = Vec::with_capacity(batch.len());
        let mut predicted = Vec::with_capacity(batch.len());
        for (t, transition) in batch.iter().enumerate() {
            let zt = z.get(t as i64);
            let refs: Vec<&ActionObs> = transition.options.iter().collect();
            let options = self.agent.options(&refs);
            let logp_all = self
                .agent
                .logits(&zt, &options)
                .log_softmax(-1, Kind::Float);
            let logp = logp_all.get(transition.chosen as i64);
            let ratio = (logp - f64::from(transition.logp)).exp();
            let a = f64::from(adv[t]);
            let clipped = ratio.clamp(1.0 - self.cfg.clip, 1.0 + self.cfg.clip) * a;
            policy_terms.push(-(ratio * a).minimum(&clipped));
            entropy_terms.push(-(logp_all.exp() * &logp_all).sum(Kind::Float));
            predicted.push(
                self.agent
                    .predict(&zt, &options.get(transition.chosen as i64)),
            );
        }
        let policy_loss = Tensor::stack(&policy_terms, 0).mean(Kind::Float);
        let entropy = Tensor::stack(&entropy_terms, 0).mean(Kind::Float);
        let returns = Tensor::from_slice(returns).to_device(device);
        let value_loss = (self.agent.value(&z) - returns).square().mean(Kind::Float);
        let jepa_loss = (Tensor::stack(&predicted, 0) - target)
            .square()
            .mean(Kind::Float);
        let loss = &policy_loss + &value_loss * self.cfg.value_coef
            - &entropy * self.cfg.entropy_coef
            + &jepa_loss * self.cfg.jepa_coef;
        self.optimizer
            .backward_step_clip_norm(&loss, self.cfg.max_grad_norm);
        Ok(UpdateStats {
            policy_loss: policy_loss.double_value(&[]),
            value_loss: value_loss.double_value(&[]),
            entropy: entropy.double_value(&[]),
            jepa_loss: jepa_loss.double_value(&[]),
            transitions: batch.len(),
        })
    }

    pub fn save(&self) -> Result<()> {
        self.agent.save(&self.dir)?;
        let meta = Meta {
            updates: self.updates,
            transitions: self.transitions,
        };
        std::fs::write(
            self.dir.join("meta.json"),
            serde_json::to_string_pretty(&meta)?,
        )?;
        Ok(())
    }
}

fn normalize(values: &[f32]) -> Vec<f32> {
    let n = values.len() as f32;
    let mean = values.iter().sum::<f32>() / n;
    let std = (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n)
        .sqrt()
        .max(1e-6);
    values.iter().map(|v| (v - mean) / std).collect()
}
