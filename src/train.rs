//! Trains a brain's output weights with an evolution strategy on survival tests.

use crate::controller::{Brain, HIDDEN, hidden_layer, normal};
use crate::foresight::{Diary, Foresight};
use crate::sim::{Lessons, World};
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

// Runs independent jobs and returns their results in order.
fn in_parallel<T: Send>(jobs: usize, run: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    // Leave room for the rest of the computer.
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(2) - 1);
    let mut results: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(jobs))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let job = next.fetch_add(1, Ordering::Relaxed);
                        if job >= jobs {
                            return done;
                        }
                        done.push((job, run(job)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("simulation thread failed"))
            .collect()
    });
    results.sort_unstable_by_key(|(job, _)| *job);
    results.into_iter().map(|(_, result)| result).collect()
}

/// Scores every brain on every world. Rows are brains.
pub fn score_all(brains: &[Option<Arc<Brain>>], seeds: &[u32], food_share: f32) -> Vec<Vec<f64>> {
    in_parallel(brains.len() * seeds.len(), |job| {
        let brain = brains[job / seeds.len()].clone();
        survival(brain, seeds[job % seeds.len()], food_share)
    })
    .chunks(seeds.len())
    .map(<[f64]>::to_vec)
    .collect()
}

pub fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

pub fn untrained(brain: &Brain, seed: u32) -> Brain {
    let mut rng = Rng::new(seed ^ 0x7b1d_44e3);
    let output = brain.output.iter().map(|_| normal(&mut rng)).collect();
    let hidden = (0..brain.hidden_size()).map(|_| normal(&mut rng)).collect();
    brain.with_layers(hidden, output)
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

/// Teaches a steering brain to choose like the teacher. The teacher acts in the first round.
/// After that the brain acts and the teacher only says what it would have done.
pub fn teach(brain: &Brain, rounds: usize, seed: u32, food_share: f32) -> Brain {
    const WORLDS_PER_ROUND: usize = 10;
    let mut rng = Rng::new(seed ^ 0x3d92_a6f1);
    let mut brain = brain.clone();
    let mut lessons = Lessons::default();
    let mut layers = None;
    for round in 0..rounds {
        let shared = Arc::new(brain.clone());
        let first = TRAINING_SEEDS + (round * WORLDS_PER_ROUND) as u32;
        let results = in_parallel(WORLDS_PER_ROUND, |i| {
            let mut world = World::new_experiment(first + i as u32, AGENTS, food_share);
            world.set_brain(Some(shared.clone()));
            world.lessons = Some(Lessons {
                teacher_acts: round == 0,
                ..Lessons::default()
            });
            world.advance(TICKS);
            (world.survival_score(), world.lessons.unwrap())
        });
        let (mut agreed, mut count) = (0, 0);
        for (_, new) in &results {
            lessons.units.extend(&new.units);
            lessons.choices.extend(&new.choices);
            agreed += new.agreed;
            count += new.count;
        }
        let layers = layers.get_or_insert_with(|| Layers::new(&brain, &lessons, &mut rng));
        layers.fit(&lessons, 400, &mut rng);
        brain = layers.apply_to(&brain);
        eprintln!(
            "round {}/{rounds}: survival {:.3}, agrees with the teacher {:.3}",
            round + 1,
            mean(&results.iter().map(|r| r.0).collect::<Vec<_>>()),
            agreed as f64 / count as f64
        );
    }
    brain
}

/// Lets a trained brain live normally and learn what it senses after each choice.
pub fn learn_foresight(brain: &Brain, food_share: f32) -> Brain {
    // Worlds the brain was not trained on. The last five only measure its usual mistakes.
    const WORLDS: usize = 20;
    const CHECK: usize = 5;
    let shared = Arc::new(brain.clone());
    let lives = in_parallel(WORLDS, |i| {
        let seed = TRAINING_SEEDS + 10_000 + i as u32;
        let mut world = World::new_experiment(seed, AGENTS, food_share);
        world.set_brain(Some(shared.clone()));
        world.diary = Some(Diary::default());
        world.advance(TICKS);
        world.diary.unwrap()
    });
    let join = |lives: &[Diary]| {
        let mut all = Diary::default();
        lives.iter().for_each(|life| all.add(life));
        all
    };
    let (lessons, check) = lives.split_at(WORLDS - CHECK);
    let mut brain = brain.clone();
    brain.foresight = Some(Foresight::learn(&join(lessons), &join(check)));
    brain
}

// The two trained layers. They read units rescaled to mean 0 and spread 1.
struct Layers {
    center: Vec<f32>,
    spread: Vec<f32>,
    hidden: Vec<f32>,
    output: Vec<f32>,
    // Adam's running averages for all weights, hidden first.
    first: Vec<f32>,
    second: Vec<f32>,
    step: i32,
}

impl Layers {
    fn new(brain: &Brain, lessons: &Lessons, rng: &mut Rng) -> Self {
        let units = brain.units;
        let n = lessons.choices.len() as f64;
        let mut sums = vec![(0.0_f64, 0.0_f64); units];
        for row in lessons.units.chunks_exact(units) {
            for ((sum, squares), &x) in sums.iter_mut().zip(row) {
                *sum += f64::from(x);
                *squares += f64::from(x) * f64::from(x);
            }
        }
        let spread = |&(sum, squares): &(f64, f64)| {
            (squares / n - (sum / n).powi(2)).max(0.0).sqrt() as f32 + 1e-6
        };
        let mut weights = |count: usize, inputs: usize| -> Vec<f32> {
            let size = (1.0 / inputs as f32).sqrt();
            (0..count).map(|_| normal(rng) * size).collect()
        };
        let mut hidden = weights(units * HIDDEN, units);
        hidden.extend([0.0; HIDDEN]);
        let output = weights(brain.output.len(), HIDDEN);
        let total = hidden.len() + output.len();
        Self {
            center: sums.iter().map(|s| (s.0 / n) as f32).collect(),
            spread: sums.iter().map(spread).collect(),
            hidden,
            output,
            first: vec![0.0; total],
            second: vec![0.0; total],
            step: 0,
        }
    }

    // Cross-entropy with Adam, on random moments from every round so far.
    fn fit(&mut self, lessons: &Lessons, steps: usize, rng: &mut Rng) {
        const BATCH: usize = 1024;
        const RATE: f32 = 0.002;
        let units = self.center.len();
        let hidden_size = self.hidden.len();
        for step in 0..steps {
            let mut gradient = vec![0.0; hidden_size + self.output.len()];
            for _ in 0..BATCH {
                let k = rng.next() as usize % lessons.choices.len();
                self.add_gradient(
                    &lessons.units[k * units..(k + 1) * units],
                    usize::from(lessons.choices[k]),
                    &mut gradient,
                );
            }
            self.step += 1;
            // Smaller steps towards the end of each round.
            let rate =
                RATE * (1.0 - 0.9 * step as f32 / steps as f32) / (1.0 - 0.9_f32.powi(self.step));
            let correction = 1.0 / (1.0 - 0.999_f32.powi(self.step));
            let weights = self.hidden.iter_mut().chain(&mut self.output);
            let averages = self.first.iter_mut().zip(&mut self.second);
            for ((weight, (m, v)), g) in weights.zip(averages).zip(gradient) {
                let g = g / BATCH as f32;
                *m = 0.9 * *m + 0.1 * g;
                *v = 0.999 * *v + 0.001 * g * g;
                *weight -= rate * *m / ((*v * correction).sqrt() + 1e-8);
            }
        }
    }

    fn add_gradient(&self, units: &[f32], taught: usize, gradient: &mut [f32]) {
        let x: Vec<f32> = units
            .iter()
            .zip(self.center.iter().zip(&self.spread))
            .map(|(x, (center, spread))| (x - center) / spread)
            .collect();
        let layer = hidden_layer(&self.hidden, &x);
        let scores: Vec<f32> = self
            .output
            .chunks_exact(layer.len())
            .map(|w| w.iter().zip(&layer).map(|(w, x)| w * x).sum())
            .collect();
        let top = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let total: f32 = scores.iter().map(|s| (s - top).exp()).sum();
        let (hidden, output) = gradient.split_at_mut(self.hidden.len());
        let mut back = [0.0; HIDDEN];
        for (choice, score) in scores.iter().enumerate() {
            let error = (score - top).exp() / total - f32::from(u8::from(choice == taught));
            let range = choice * layer.len()..(choice + 1) * layer.len();
            for (sum, x) in output[range.clone()].iter_mut().zip(&layer) {
                *sum += error * x;
            }
            for (sum, w) in back.iter_mut().zip(&self.output[range]) {
                *sum += error * w;
            }
        }
        for (error, value) in back.iter_mut().zip(&layer) {
            if *value <= 0.0 {
                *error = 0.0;
            }
        }
        // The offsets behave like one more unit that is always 1.
        for (row, x) in hidden.chunks_exact_mut(HIDDEN).zip(x.iter().chain(&[1.0])) {
            for (sum, error) in row.iter_mut().zip(&back) {
                *sum += error * x;
            }
        }
    }

    // Folds the rescaling into the weights.
    fn apply_to(&self, brain: &Brain) -> Brain {
        let mut hidden = self.hidden.clone();
        let (rows, offsets) = hidden.split_at_mut(self.center.len() * HIDDEN);
        for (row, (center, spread)) in rows
            .chunks_exact_mut(HIDDEN)
            .zip(self.center.iter().zip(&self.spread))
        {
            for (weight, offset) in row.iter_mut().zip(offsets.iter_mut()) {
                *weight /= spread;
                *offset -= *weight * center;
            }
        }
        brain.with_layers(hidden, self.output.clone())
    }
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
    use crate::controller::View;

    #[test]
    fn ranks_are_centered_and_share_ties() {
        assert_eq!(centered_ranks(&[0.2, 0.9, 0.5]), [-0.5, 0.5, 0.0]);
        assert_eq!(centered_ranks(&[0.4, 0.4, 0.4]), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn layers_learn_a_rule_that_needs_two_units_together() {
        // The right choice depends on whether two units agree, which no weighted sum can tell.
        let brain = Brain::random(4, 0.5, 0.9, 1, View::Steer);
        let mut rng = Rng::new(3);
        let mut lessons = Lessons::default();
        for _ in 0..4000 {
            let units: Vec<f32> = (0..4).map(|_| 0.3 + 0.1 * (rng.unit() - 0.5)).collect();
            lessons
                .choices
                .push(u8::from((units[0] > 0.3) == (units[1] > 0.3)));
            lessons.units.extend(units);
        }
        let mut layers = Layers::new(&brain, &lessons, &mut rng);

        // The gradient matches small changes to the loss.
        let (units, taught) = (&lessons.units[..4], usize::from(lessons.choices[0]));
        let mut gradient = vec![0.0; layers.hidden.len() + layers.output.len()];
        layers.add_gradient(units, taught, &mut gradient);
        let loss = |layers: &Layers| {
            let x: Vec<f32> = (0..4)
                .map(|i| (units[i] - layers.center[i]) / layers.spread[i])
                .collect();
            let layer = hidden_layer(&layers.hidden, &x);
            let scores: Vec<f64> = layers
                .output
                .chunks_exact(layer.len())
                .map(|w| w.iter().zip(&layer).map(|(w, x)| f64::from(w * x)).sum())
                .collect();
            scores.iter().map(|s| s.exp()).sum::<f64>().ln() - scores[taught]
        };
        let largest = |range: std::ops::Range<usize>| {
            range
                .max_by(|&a, &b| gradient[a].abs().total_cmp(&gradient[b].abs()))
                .unwrap()
        };
        let split = layers.hidden.len();
        for k in [largest(0..split), largest(split..gradient.len())] {
            let mut change = |by: f32| {
                let weight = if k < split {
                    &mut layers.hidden[k]
                } else {
                    &mut layers.output[k - split]
                };
                *weight += by;
                loss(&layers)
            };
            let slope = (change(0.01) - change(-0.02)) / 0.02;
            change(0.01);
            assert!((slope - f64::from(gradient[k])).abs() < 0.02 * slope.abs() + 1e-3);
        }

        layers.fit(&lessons, 300, &mut rng);
        let brain = layers.apply_to(&brain);
        assert!(brain.valid());
        let right = lessons
            .units
            .chunks_exact(4)
            .zip(&lessons.choices)
            .filter(|(units, taught)| {
                brain.choose(units) == View::Steer.choices()[usize::from(**taught)]
            })
            .count();
        assert!(right > 3600, "{right}");
    }

    #[test]
    fn parallel_scores_match_single_runs() {
        let brain = Brain::random(30, 0.2, 0.9, 1, View::Steer);
        let brains = [None, Some(Arc::new(untrained(&brain, 1)))];
        let scores = score_all(&brains, &[11, 12], 0.006);
        for (row, brain) in scores.iter().zip(&brains) {
            assert_eq!(row[1], survival(brain.clone(), 12, 0.006));
        }
        assert_ne!(scores[0], scores[1]);
    }
}
