//! Predicts what a steering brain will sense next. Surprise is how wrong the prediction was.
//! It only watches: it never changes what the brain does.

use crate::controller::STEER_SENSES;
use serde::{Deserialize, Serialize};

pub const ACTIONS: usize = 5;
// Senses with less spread than this are not worth more surprise.
const SMALLEST_SPREAD: f32 = 0.01;

/// Moments from a life: the brain's activity, what it chose, and what it sensed next.
#[derive(Clone, Default)]
pub struct Diary {
    pub units: Vec<f32>,
    pub actions: Vec<u8>,
    pub next: Vec<[f32; STEER_SENSES]>,
}

impl Diary {
    pub fn add(&mut self, other: &Self) {
        self.units.extend(&other.units);
        self.actions.extend(&other.actions);
        self.next.extend(&other.next);
    }

    fn moments(&self) -> impl Iterator<Item = (&[f32], u8, &[f32; STEER_SENSES])> {
        let size = self.units.len() / self.actions.len().max(1);
        self.units
            .chunks_exact(size.max(1))
            .zip(&self.actions)
            .zip(&self.next)
            .map(|((units, &action), next)| (units, action, next))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Foresight {
    // For each action and sense: one weight per unit, then an offset.
    weights: Vec<f32>,
    // The usual size of the mistake for each sense.
    spread: Vec<f32>,
    /// The level that 1 in 100 moments of the check lives exceeded. New worlds can differ.
    pub limit: f32,
}

/// How unexpected a moment was. 1 is a usual mistake.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Surprise {
    pub tick: u64,
    pub amount: f32,
    /// The most unexpected sense, what was expected and what came.
    pub sense: usize,
    pub expected: f32,
    pub sensed: f32,
}

impl Foresight {
    /// Learns from one set of lives and measures its usual mistakes on another.
    pub fn learn(lessons: &Diary, check: &Diary) -> Self {
        let units = lessons.units.len() / lessons.actions.len();
        let width = units + 1;
        // One independent fit per action.
        let fit = &|action: usize| {
            let mut gram = vec![0.0; width * width];
            let mut targets = vec![0.0; STEER_SENSES * width];
            let mut row = vec![1.0; width];
            for (state, _, next) in lessons
                .moments()
                .filter(|(_, a, _)| usize::from(*a) == action)
            {
                row[..units].copy_from_slice(state);
                for (i, &a) in row.iter().enumerate() {
                    for (sum, &b) in gram[i * width..].iter_mut().zip(&row[..=i]) {
                        *sum += f64::from(a) * f64::from(b);
                    }
                }
                for (target, &y) in targets.chunks_exact_mut(width).zip(next) {
                    for (sum, &x) in target.iter_mut().zip(&row) {
                        *sum += f64::from(x) * f64::from(y);
                    }
                }
            }
            ridge(gram, &targets, width)
        };
        let weights = std::thread::scope(|scope| {
            let fits: Vec<_> = (0..ACTIONS)
                .map(|action| scope.spawn(move || fit(action)))
                .collect();
            fits.into_iter()
                .flat_map(|fit| fit.join().expect("prediction thread failed"))
                .collect()
        });
        let mut foresight = Self {
            weights,
            spread: vec![1.0; STEER_SENSES],
            limit: f32::INFINITY,
        };
        let mistakes: Vec<[f32; STEER_SENSES]> = check
            .moments()
            .map(|(state, action, next)| {
                let expected = foresight.expect(state, action);
                std::array::from_fn(|k| next[k] - expected[k])
            })
            .collect();
        for (k, spread) in foresight.spread.iter_mut().enumerate() {
            let squares: f32 = mistakes.iter().map(|m| m[k] * m[k]).sum();
            *spread = (squares / mistakes.len() as f32)
                .sqrt()
                .max(SMALLEST_SPREAD);
        }
        let mut amounts: Vec<f32> = mistakes.iter().map(|m| foresight.amount(m)).collect();
        amounts.sort_unstable_by(f32::total_cmp);
        foresight.limit = amounts[(amounts.len() * 99 / 100).min(amounts.len() - 1)];
        foresight
    }

    pub fn valid(&self, units: usize) -> bool {
        self.weights.len() == ACTIONS * STEER_SENSES * (units + 1)
            && self.spread.len() == STEER_SENSES
    }

    pub fn expect(&self, units: &[f32], action: u8) -> [f32; STEER_SENSES] {
        let width = units.len() + 1;
        let start = usize::from(action) * STEER_SENSES * width;
        let rows = &self.weights[start..start + STEER_SENSES * width];
        std::array::from_fn(|k| {
            let row = &rows[k * width..(k + 1) * width];
            row[..units.len()]
                .iter()
                .zip(units)
                .map(|(w, x)| w * x)
                .sum::<f32>()
                + row[units.len()]
        })
    }

    pub fn surprise(
        &self,
        tick: u64,
        units: &[f32],
        action: u8,
        sensed: &[f32; STEER_SENSES],
    ) -> Surprise {
        let expected = self.expect(units, action);
        let mistakes: [f32; STEER_SENSES] = std::array::from_fn(|k| sensed[k] - expected[k]);
        let size = |k: usize| (mistakes[k] / self.spread[k]).abs();
        let sense = (1..STEER_SENSES)
            .max_by(|&a, &b| size(a).total_cmp(&size(b)))
            .unwrap();
        Surprise {
            tick,
            amount: self.amount(&mistakes),
            sense,
            expected: expected[sense],
            sensed: sensed[sense],
        }
    }

    // The first sense is a constant.
    fn amount(&self, mistakes: &[f32; STEER_SENSES]) -> f32 {
        let squares: f32 = (1..STEER_SENSES)
            .map(|k| (mistakes[k] / self.spread[k]).powi(2))
            .sum();
        (squares / (STEER_SENSES - 1) as f32).sqrt()
    }
}

// Least squares with a small penalty, by Cholesky decomposition. Uses the lower half of gram.
fn ridge(mut lower: Vec<f64>, targets: &[f64], width: usize) -> Vec<f32> {
    let mean_size = (0..width).map(|i| lower[i * width + i]).sum::<f64>() / width as f64;
    for i in 0..width {
        lower[i * width + i] += 1e-6 * mean_size + 1e-9;
        for j in 0..=i {
            let known: f64 = (0..j)
                .map(|k| lower[i * width + k] * lower[j * width + k])
                .sum();
            let rest = lower[i * width + j] - known;
            lower[i * width + j] = if i == j {
                rest.sqrt()
            } else {
                rest / lower[j * width + j]
            };
        }
    }
    let mut weights = Vec::with_capacity(targets.len());
    for target in targets.chunks_exact(width) {
        let mut x = target.to_vec();
        for i in 0..width {
            let known: f64 = (0..i).map(|k| lower[i * width + k] * x[k]).sum();
            x[i] = (x[i] - known) / lower[i * width + i];
        }
        for i in (0..width).rev() {
            let known: f64 = (i + 1..width).map(|k| lower[k * width + i] * x[k]).sum();
            x[i] = (x[i] - known) / lower[i * width + i];
        }
        weights.extend(x.iter().map(|&x| x as f32));
    }
    weights
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Rng;

    #[test]
    fn it_learns_what_follows_and_is_surprised_by_a_broken_rule() {
        // Sense 1 follows unit 0, but action 3 turns it around. Sense 2 is pure chance.
        let life = |seed| {
            let mut rng = Rng::new(seed);
            let mut diary = Diary::default();
            for i in 0..4000 {
                let units = [rng.unit(), rng.unit(), rng.unit()];
                let action = (i % ACTIONS) as u8;
                let mut next = [0.0; STEER_SENSES];
                next[0] = 1.0;
                next[1] = if action == 3 { -units[0] } else { units[0] } + 0.05 * rng.unit();
                next[2] = rng.unit();
                diary.units.extend(units);
                diary.actions.push(action);
                diary.next.push(next);
            }
            diary
        };
        let foresight = Foresight::learn(&life(1), &life(2));
        assert!(foresight.valid(3));
        let units = [0.8, 0.5, 0.5];
        assert!((foresight.expect(&units, 0)[1] - 0.825).abs() < 0.01);
        assert!((foresight.expect(&units, 3)[1] + 0.775).abs() < 0.01);
        let mut sensed = [0.0; STEER_SENSES];
        (sensed[1], sensed[2]) = (0.82, 0.6);
        let usual = foresight.surprise(5, &units, 0, &sensed);
        let broken = foresight.surprise(5, &units, 3, &sensed);
        assert!(usual.amount < foresight.limit);
        assert!(broken.amount > 5.0 * foresight.limit);
        assert_eq!((broken.sense, broken.tick, broken.sensed), (1, 5, 0.82));
    }
}
