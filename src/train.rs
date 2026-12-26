//! Trains a brain's output weights with an evolution strategy on survival tests.

use crate::controller::{Brain, normal};
use crate::sim::World;
use crate::terrain::Rng;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const AGENTS: usize = 20;
pub const TICKS: u64 = 4032;
const PAIRS: usize = 16;
const WORLDS: usize = 2;
const NOISE: f32 = 0.1;
const RATE: f32 = 0.03;
const TRAINING_SEEDS: u32 = 100_000;
// Used to judge progress. The final test seeds in the plan must stay different.
pub const VALIDATION_SEEDS: std::ops::Range<u32> = 5001..5021;

pub fn survival(brain: Option<Arc<Brain>>, seed: u32, food_share: f32) -> f64 {
    let mut world = World::new_experiment(seed, AGENTS, food_share);
    world.set_brain(brain);
    world.advance(TICKS);
    world.survival_score()
}

/// Scores every brain on every world. Rows are brains.
pub fn score_all(brains: &[Option<Arc<Brain>>], seeds: &[u32], food_share: f32) -> Vec<Vec<f64>> {
    let jobs = brains.len() * seeds.len();
    let next = AtomicUsize::new(0);
    // Leave room for the rest of the computer.
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(2) - 1);
    let mut flat = vec![0.0; jobs];
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(jobs))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let job = next.fetch_add(1, Ordering::Relaxed);
                        if job >= jobs {
                            return done;
                        }
                        let brain = brains[job / seeds.len()].clone();
                        let seed = seeds[job % seeds.len()];
                        done.push((job, survival(brain, seed, food_share)));
                    }
                })
            })
            .collect();
        for worker in workers {
            for (job, score) in worker.join().expect("simulation thread failed") {
                flat[job] = score;
            }
        }
    });
    flat.chunks(seeds.len()).map(<[f64]>::to_vec).collect()
}

pub fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

pub fn random_output(brain: &Brain, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(seed ^ 0x7b1d_44e3);
    brain.output.iter().map(|_| normal(&mut rng)).collect()
}

pub fn train(brain: &Brain, generations: usize, seed: u32, food_share: f32) -> Brain {
    let mut rng = Rng::new(seed ^ 0x1c80_317f);
    let size = brain.output.len();
    let mut center = brain.output.clone();
    let (mut first, mut second) = (vec![0.0_f32; size], vec![0.0_f32; size]);
    for generation in 0..generations {
        let noise: Vec<Vec<f32>> = (0..PAIRS)
            .map(|_| (0..size).map(|_| normal(&mut rng)).collect())
            .collect();
        let candidates: Vec<_> = noise
            .iter()
            .flat_map(|n| [NOISE, -NOISE].map(|sign| (n, sign)))
            .map(|(n, sign)| {
                let output = center.iter().zip(n).map(|(c, n)| c + sign * n).collect();
                Some(Arc::new(brain.with_output(output)))
            })
            .collect();
        // Every candidate in a generation faces the same worlds.
        let start = TRAINING_SEEDS + (generation * WORLDS) as u32;
        let seeds: Vec<_> = (start..start + WORLDS as u32).collect();
        let scores: Vec<_> = score_all(&candidates, &seeds, food_share)
            .iter()
            .map(|row| mean(row))
            .collect();
        let ranks = centered_ranks(&scores);
        let step = generation as i32 + 1;
        for k in 0..size {
            let gradient = (0..PAIRS)
                .map(|p| (ranks[2 * p] - ranks[2 * p + 1]) * noise[p][k])
                .sum::<f32>()
                / (2 * PAIRS) as f32;
            first[k] = 0.9 * first[k] + 0.1 * gradient;
            second[k] = 0.999 * second[k] + 0.001 * gradient * gradient;
            let (m, v) = (
                first[k] / (1.0 - 0.9_f32.powi(step)),
                second[k] / (1.0 - 0.999_f32.powi(step)),
            );
            center[k] += RATE * m / (v.sqrt() + 1e-8);
        }
        if step % 5 == 0 || step == 1 {
            eprintln!(
                "generation {step}/{generations}: candidates average {:.3}",
                mean(&scores)
            );
        }
    }
    brain.with_output(center)
}

// Ranks from -0.5 to 0.5. Equal scores share their average rank.
fn centered_ranks(scores: &[f64]) -> Vec<f32> {
    let count = |test: &dyn Fn(f64) -> bool| scores.iter().filter(|s| test(**s)).count() as f32;
    scores
        .iter()
        .map(|&score| {
            let below = count(&|s| s < score);
            let equal = count(&|s| s == score) - 1.0;
            (below + equal / 2.0) / (scores.len() - 1) as f32 - 0.5
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_are_centered_and_share_ties() {
        assert_eq!(centered_ranks(&[0.2, 0.9, 0.5]), [-0.5, 0.5, 0.0]);
        assert_eq!(centered_ranks(&[0.4, 0.4, 0.4]), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn parallel_scores_match_single_runs() {
        let brain = Brain::random(30, 0.2, 0.9, 1, crate::controller::View::Steer);
        let brains = [
            None,
            Some(Arc::new(brain.with_output(random_output(&brain, 1)))),
        ];
        let scores = score_all(&brains, &[11, 12], 0.006);
        for (row, brain) in scores.iter().zip(&brains) {
            assert_eq!(row[1], survival(brain.clone(), 12, 0.006));
        }
        assert_ne!(scores[0], scores[1]);
    }
}
