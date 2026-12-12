//! Offline encoder comparison on logged live play (`models/<character>/../frames.jsonl`, see `src/dataset.rs`).
//!   cargo run --release --example compare_encoders -- models/frames.jsonl [more.jsonl ...]
//! Both encoders are trained on the same runs to predict the discounted return of each decision state and scored on
//! held-out runs (every 5th finished run of each character), over several seeds:
//! - flat (production `model::Agent`): every entity bag and the numerics go through one MLP to z.
//! - self-first: character, deck, relics, potions and player numerics are encoded first into a "self" vector, then
//!   combined with hand, enemies, powers and the screen/phase numerics.
//!
//! Lower held-out MSE means the state representation predicts how the run goes better.

use std::path::PathBuf;

use anyhow::{Result, bail};
use sts2_tas::dataset::{Record, load};
use sts2_tas::encode::{BAG_LEN, BAGS, STATE_DIM, StateObs, VOCAB, state_obs};
use sts2_tas::model::{Agent, NetConfig};
use tch::nn::{self, Module, OptimizerConfig};
use tch::{Device, Kind, Tensor};

const GAMMA: f32 = 0.99;
const EPOCHS: usize = 30;
const BATCH: usize = 128;
const SEEDS: [i64; 3] = [1, 2, 3];
/// Player scalars at the front of `state_obs` numerics (hp .. gold, floor, act, ascension).
const SELF_SCALARS: i64 = 13;
const SELF_BAGS: [i64; 4] = [1, 2, 3, 7];
const SITUATION_BAGS: [i64; 4] = [0, 4, 5, 6];

struct Sample {
    state: StateObs,
    ret: f32,
}

/// Discounted returns per finished run. A run ends at `done` or where the run id changes (an agent restart mid-run);
/// runs without `done` (cut off, or still being played) are dropped. Every 5th finished run of each character is held
/// out, so every character is in both sets.
fn split(records: Vec<Record>) -> (Vec<Sample>, Vec<Sample>, usize) {
    let mut runs: Vec<Vec<Record>> = Vec::new();
    for r in records {
        match runs.last_mut() {
            Some(run) if !run.last().unwrap().done && run.last().unwrap().run == r.run => {
                run.push(r)
            }
            _ => runs.push(vec![r]),
        }
    }
    runs.retain(|run| run.last().is_some_and(|r| r.done));
    let count = runs.len();
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let (mut train, mut test) = (Vec::new(), Vec::new());
    for run in runs {
        let character = run[0].snapshot.character().unwrap_or("").to_string();
        let nth = seen.entry(character).or_default();
        *nth += 1;
        let mut ret = 0.0;
        let mut samples: Vec<Sample> = run
            .iter()
            .rev()
            .map(|r| {
                ret = r.reward + GAMMA * ret;
                Sample {
                    state: state_obs(&r.snapshot),
                    ret,
                }
            })
            .collect();
        samples.reverse();
        if (*nth).is_multiple_of(5) {
            test.extend(samples)
        } else {
            train.extend(samples)
        }
    }
    (train, test, count)
}

fn tensors(samples: &[&Sample]) -> (Tensor, Tensor) {
    let numeric: Vec<f32> = samples
        .iter()
        .flat_map(|s| s.state.numeric.iter().copied())
        .collect();
    let bags: Vec<i64> = samples
        .iter()
        .flat_map(|s| s.state.bags.iter().copied())
        .collect();
    let b = samples.len() as i64;
    (
        Tensor::from_slice(&numeric).view([b, STATE_DIM as i64]),
        Tensor::from_slice(&bags).view([b, BAGS as i64, BAG_LEN as i64]),
    )
}

/// Mean-pooled embeddings of the chosen bags: [B, bags * embed].
fn pooled(embedding: &nn::Embedding, bags: &Tensor, which: &[i64]) -> Tensor {
    let picked = bags.index_select(1, &Tensor::from_slice(which));
    let mask = picked.ne(0).unsqueeze(-1).to_kind(Kind::Float);
    let sum =
        (embedding.forward(&picked) * &mask).sum_dim_intlist([2i64].as_slice(), false, Kind::Float);
    (sum / mask
        .sum_dim_intlist([2i64].as_slice(), false, Kind::Float)
        .clamp_min(1.0))
    .flatten(1, 2)
}

fn mlp(p: nn::Path, input: i64, hidden: i64, output: i64, depth: usize) -> nn::Sequential {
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

struct SelfFirst {
    embedding: nn::Embedding,
    me: nn::Sequential,
    joint: nn::Sequential,
    value: nn::Sequential,
}

impl SelfFirst {
    fn new(p: &nn::Path, cfg: NetConfig) -> Self {
        let me_in = SELF_SCALARS + SELF_BAGS.len() as i64 * cfg.embed;
        let joint_in = cfg.latent + STATE_DIM as i64 + SITUATION_BAGS.len() as i64 * cfg.embed;
        Self {
            embedding: nn::embedding(p / "embedding", VOCAB, cfg.embed, Default::default()),
            me: mlp(p / "me", me_in, cfg.hidden, cfg.latent, 2),
            joint: mlp(p / "joint", joint_in, cfg.hidden, cfg.latent, cfg.depth),
            value: mlp(p / "value", cfg.latent, cfg.hidden, 1, cfg.depth - 1),
        }
    }

    fn forward(&self, samples: &[&Sample]) -> Tensor {
        let (numeric, bags) = tensors(samples);
        let (numeric, bags) = (&numeric, &bags);
        let me = self.me.forward(&Tensor::cat(
            &[
                numeric.narrow(1, 0, SELF_SCALARS),
                pooled(&self.embedding, bags, &SELF_BAGS),
            ],
            1,
        ));
        let z = self.joint.forward(&Tensor::cat(
            &[
                me,
                numeric.shallow_clone(),
                pooled(&self.embedding, bags, &SITUATION_BAGS),
            ],
            1,
        ));
        self.value.forward(&z).squeeze_dim(-1)
    }
}

/// Trains `predict` on `train` and returns held-out MSE.
fn fit(
    vs: &nn::VarStore,
    predict: &dyn Fn(&[&Sample]) -> Tensor,
    train: &[Sample],
    test: &[Sample],
) -> Result<f64> {
    let mut opt = nn::Adam::default().build(vs, 3e-4)?;
    for _ in 0..EPOCHS {
        let perm = Tensor::randperm(train.len() as i64, (Kind::Int64, Device::Cpu));
        let order: Vec<i64> = Vec::try_from(&perm)?;
        for chunk in order.chunks(BATCH) {
            let batch: Vec<&Sample> = chunk.iter().map(|&i| &train[i as usize]).collect();
            let rets = Tensor::from_slice(&batch.iter().map(|s| s.ret).collect::<Vec<f32>>());
            opt.backward_step(&(predict(&batch) - rets).square().mean(Kind::Float));
        }
    }
    let refs: Vec<&Sample> = test.iter().collect();
    let rets = Tensor::from_slice(&refs.iter().map(|s| s.ret).collect::<Vec<f32>>());
    Ok(tch::no_grad(|| {
        (predict(&refs) - rets)
            .square()
            .mean(Kind::Float)
            .double_value(&[])
    }))
}

fn stats(xs: &[f64]) -> (f64, f64) {
    let mean = xs.iter().sum::<f64>() / xs.len() as f64;
    (
        mean,
        (xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / xs.len() as f64).sqrt(),
    )
}

fn main() -> Result<()> {
    let paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if paths.is_empty() {
        bail!("usage: compare_encoders <frames.jsonl>...");
    }
    let mut records = Vec::new();
    for path in &paths {
        records.extend(load(path)?);
    }
    let (train, test, runs) = split(records);
    if test.is_empty() {
        bail!("need 5 finished runs of some character (have {runs} runs)");
    }
    let mean = train.iter().map(|s| s.ret).sum::<f32>() / train.len() as f32;
    let baseline = test
        .iter()
        .map(|s| f64::from((s.ret - mean).powi(2)))
        .sum::<f64>()
        / test.len() as f64;
    println!(
        "runs={runs} train={} test={} baseline_mse(mean return)={baseline:.4}",
        train.len(),
        test.len()
    );
    let cfg = NetConfig::default();
    let (mut flat, mut first) = (Vec::new(), Vec::new());
    for seed in SEEDS {
        tch::manual_seed(seed);
        let agent = Agent::new(cfg, Device::Cpu);
        flat.push(fit(
            &agent.vs,
            &|batch| {
                let states: Vec<&StateObs> = batch.iter().map(|s| &s.state).collect();
                agent.value(&agent.encode(&states))
            },
            &train,
            &test,
        )?);
        tch::manual_seed(seed);
        let vs = nn::VarStore::new(Device::Cpu);
        let net = SelfFirst::new(&vs.root(), cfg);
        first.push(fit(&vs, &|batch| net.forward(batch), &train, &test)?);
    }
    let ((fm, fs), (sm, ss)) = (stats(&flat), stats(&first));
    println!("flat       held-out mse {fm:.4} ± {fs:.4}  {flat:?}");
    println!("self-first held-out mse {sm:.4} ± {ss:.4}  {first:?}");
    Ok(())
}
