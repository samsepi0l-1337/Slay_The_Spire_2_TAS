//! Actor-critic over a variable set of legal options plus an action-conditioned JEPA.
//! - Encoder: entity-bag embeddings (hand, deck, relics, potions, enemies, powers, context) + numerics -> deep MLP -> z.
//!   The deck/relic bags carry the accumulated effect of earlier choices (picked, removed, upgraded cards).
//! - Policy: deep MLP scores each legal option from [z, option features, option entity embedding]; softmax over
//!   legal options only, so illegal actions are masked by construction.
//! - JEPA: predictor(z, option) -> EMA-target encoder(s'), trained in latent space.

use std::path::Path;

use anyhow::Result;
use tch::nn::{self, Module};
use tch::{Device, Kind, Tensor};

use crate::encode::{ACTION_DIM, ActionObs, BAG_LEN, BAGS, STATE_DIM, StateObs, VOCAB};

#[derive(Debug, Clone, Copy)]
pub struct NetConfig {
    pub embed: i64,
    pub hidden: i64,
    pub latent: i64,
    pub depth: usize,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            embed: 32,
            hidden: 256,
            latent: 128,
            depth: 3,
        }
    }
}

pub fn mlp(p: nn::Path, input: i64, hidden: i64, output: i64, depth: usize) -> nn::Sequential {
    let mut seq = nn::seq();
    let mut width = input;
    for layer in 0..depth {
        seq = seq
            .add(nn::linear(
                &p / format!("l{layer}"),
                width,
                hidden,
                Default::default(),
            ))
            .add_fn(|x| x.relu());
        width = hidden;
    }
    seq.add(nn::linear(&p / "out", width, output, Default::default()))
}

/// Pack observations in batch order for either encoder.
pub fn state_tensors(states: &[&StateObs], device: Device) -> (Tensor, Tensor) {
    let numeric: Vec<f32> = states
        .iter()
        .flat_map(|s| s.numeric.iter().copied())
        .collect();
    let bags: Vec<i64> = states.iter().flat_map(|s| s.bags.iter().copied()).collect();
    let b = states.len() as i64;
    (
        Tensor::from_slice(&numeric)
            .view([b, STATE_DIM as i64])
            .to_device(device),
        Tensor::from_slice(&bags)
            .view([b, BAGS as i64, BAG_LEN as i64])
            .to_device(device),
    )
}

/// Mean embedding of each non-padding bag, flattened across bags.
pub fn pool_bags(embedding: &nn::Embedding, bags: &Tensor) -> Tensor {
    let mask = bags.ne(0).unsqueeze(-1).to_kind(Kind::Float);
    let summed =
        (embedding.forward(bags) * &mask).sum_dim_intlist([2i64].as_slice(), false, Kind::Float);
    let pooled = summed
        / mask
            .sum_dim_intlist([2i64].as_slice(), false, Kind::Float)
            .clamp_min(1.0);
    pooled.flatten(1, 2)
}

#[derive(Debug)]
pub struct Encoder {
    embedding: nn::Embedding,
    mlp: nn::Sequential,
}

impl Encoder {
    fn new(p: nn::Path, cfg: NetConfig) -> Self {
        let embedding = nn::embedding(&p / "embedding", VOCAB, cfg.embed, Default::default());
        let input = STATE_DIM as i64 + BAGS as i64 * cfg.embed;
        Self {
            embedding,
            mlp: mlp(&p / "mlp", input, cfg.hidden, cfg.latent, cfg.depth),
        }
    }

    /// numeric [B, STATE_DIM], bags [B, BAGS, BAG_LEN] -> z [B, latent]
    pub fn forward(&self, numeric: &Tensor, bags: &Tensor) -> Tensor {
        let pooled = pool_bags(&self.embedding, bags);
        self.mlp
            .forward(&Tensor::cat(&[numeric.shallow_clone(), pooled], 1))
    }
}

#[derive(Debug)]
pub struct Agent {
    pub vs: nn::VarStore,
    pub target_vs: nn::VarStore,
    pub cfg: NetConfig,
    encoder: Encoder,
    target: Encoder,
    option_embedding: nn::Embedding,
    policy: nn::Sequential,
    value: nn::Sequential,
    predictor: nn::Sequential,
}

impl Agent {
    pub fn new(cfg: NetConfig, device: Device) -> Self {
        let vs = nn::VarStore::new(device);
        let mut target_vs = nn::VarStore::new(device);
        let root = vs.root();
        let encoder = Encoder::new(&root / "encoder", cfg);
        let target = Encoder::new(&target_vs.root() / "encoder", cfg);
        let option_embedding = nn::embedding(
            &root / "option_embedding",
            VOCAB,
            cfg.embed,
            Default::default(),
        );
        let option_width = ACTION_DIM as i64 + cfg.embed;
        let policy = mlp(
            &root / "policy",
            cfg.latent + option_width,
            cfg.hidden,
            1,
            cfg.depth,
        );
        let value = mlp(&root / "value", cfg.latent, cfg.hidden, 1, cfg.depth - 1);
        let predictor = mlp(
            &root / "predictor",
            cfg.latent + option_width,
            cfg.hidden,
            cfg.latent,
            cfg.depth - 1,
        );
        target_vs
            .copy(&vs)
            .expect("target mirrors encoder variables");
        target_vs.freeze();
        Self {
            vs,
            target_vs,
            cfg,
            encoder,
            target,
            option_embedding,
            policy,
            value,
            predictor,
        }
    }

    pub fn device(&self) -> Device {
        self.vs.device()
    }

    pub fn state_tensors(&self, states: &[&StateObs]) -> (Tensor, Tensor) {
        state_tensors(states, self.device())
    }

    pub fn encode(&self, states: &[&StateObs]) -> Tensor {
        let (numeric, bags) = self.state_tensors(states);
        self.encoder.forward(&numeric, &bags)
    }

    pub fn encode_target(&self, states: &[&StateObs]) -> Tensor {
        let (numeric, bags) = self.state_tensors(states);
        tch::no_grad(|| self.target.forward(&numeric, &bags))
    }

    /// [N, ACTION_DIM + embed] option features.
    pub fn options(&self, actions: &[&ActionObs]) -> Tensor {
        let numeric: Vec<f32> = actions
            .iter()
            .flat_map(|a| a.numeric.iter().copied())
            .collect();
        let tokens: Vec<i64> = actions.iter().map(|a| a.token).collect();
        let n = actions.len() as i64;
        let numeric = Tensor::from_slice(&numeric)
            .view([n, ACTION_DIM as i64])
            .to_device(self.device());
        let tokens = Tensor::from_slice(&tokens).to_device(self.device());
        Tensor::cat(&[numeric, self.option_embedding.forward(&tokens)], 1)
    }

    /// Logits [N] for options of one state, given z [latent].
    pub fn logits(&self, z: &Tensor, options: &Tensor) -> Tensor {
        self.batch_logits(&z.unsqueeze(0), &options.unsqueeze(0))
            .squeeze_dim(0)
    }

    /// Logits [B, N] for padded options [B, N, width] of B states z [B, latent].
    pub fn batch_logits(&self, z: &Tensor, options: &Tensor) -> Tensor {
        let size = options.size();
        let zs = z
            .unsqueeze(1)
            .expand([size[0], size[1], self.cfg.latent], false);
        self.policy
            .forward(&Tensor::cat(&[zs, options.shallow_clone()], -1))
            .squeeze_dim(-1)
    }

    /// Options of B states padded to the widest one: features [B, N, width] and legality mask [B, N].
    pub fn padded_options(&self, sets: &[&[ActionObs]]) -> (Tensor, Tensor) {
        let width = sets.iter().map(|s| s.len()).max().unwrap_or(0);
        let pad = ActionObs {
            numeric: vec![0.0; ACTION_DIM],
            token: 0,
        };
        let flat: Vec<&ActionObs> = sets
            .iter()
            .flat_map(|s| s.iter().chain(std::iter::repeat_n(&pad, width - s.len())))
            .collect();
        let legal: Vec<bool> = sets
            .iter()
            .flat_map(|s| (0..width).map(move |i| i < s.len()))
            .collect();
        let b = sets.len() as i64;
        let features = self.options(&flat).view([b, width as i64, -1]);
        let mask = Tensor::from_slice(&legal)
            .view([b, width as i64])
            .to_device(self.device());
        (features, mask)
    }

    pub fn value(&self, z: &Tensor) -> Tensor {
        self.value.forward(z).squeeze_dim(-1)
    }

    pub fn predict(&self, z: &Tensor, option: &Tensor) -> Tensor {
        self.predictor.forward(&Tensor::cat(
            &[z.shallow_clone(), option.shallow_clone()],
            -1,
        ))
    }

    /// Option probabilities and state value without building a graph.
    pub fn evaluate(&self, state: &StateObs, actions: &[ActionObs]) -> (Vec<f32>, f32) {
        tch::no_grad(|| {
            let z = self.encode(&[state]).squeeze_dim(0);
            let refs: Vec<&ActionObs> = actions.iter().collect();
            let probs = self
                .logits(&z, &self.options(&refs))
                .softmax(-1, Kind::Float);
            (
                Vec::<f32>::try_from(probs.to_device(Device::Cpu)).unwrap_or_default(),
                self.value(&z).double_value(&[]) as f32,
            )
        })
    }

    /// EMA update of the JEPA target encoder from the online encoder.
    pub fn update_target(&mut self, tau: f64) {
        let online = self.vs.variables();
        tch::no_grad(|| {
            for (name, mut target) in self.target_vs.variables() {
                let mixed = &target * tau + &online[&name] * (1.0 - tau);
                target.copy_(&mixed);
            }
        });
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        self.vs.save(dir.join("agent.safetensors"))?;
        self.target_vs.save(dir.join("target.safetensors"))?;
        Ok(())
    }

    /// Loads weights when present; a fresh agent otherwise (or when shapes changed).
    pub fn load_or_new(dir: &Path, cfg: NetConfig, device: Device) -> (Self, bool) {
        let mut agent = Self::new(cfg, device);
        let loaded = agent.vs.load(dir.join("agent.safetensors")).is_ok();
        if loaded
            && agent
                .target_vs
                .load(dir.join("target.safetensors"))
                .is_err()
        {
            agent
                .target_vs
                .copy(&agent.vs)
                .expect("target mirrors encoder variables");
        }
        if !loaded {
            agent = Self::new(cfg, device);
        }
        (agent, loaded)
    }
}
