//! A small recurrent brain with fixed wiring. Training changes only the output weights.

use crate::foresight::Foresight;
use crate::terrain::Rng;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const SENSES: usize = 13;
pub const STEER_SENSES: usize = 27;
/// Size of the layer between a steering brain's units and its choices.
pub const HIDDEN: usize = 64;
// Weak senses let the wiring hold on to the past for longer.
const STEER_INPUT: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Food,
    Water,
    Rest,
    Explore,
    /// One step: 0 is +x, 1 is +y, 2 is -x and 3 is -y.
    Move(usize),
}

/// What the brain can sense at each moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum View {
    /// Everything, including the best remembered food and water.
    #[default]
    Full,
    /// No remembered places.
    Present,
    /// No remembered places, and each other sense appears only now and then.
    Glimpses,
    /// Only its surroundings and its own last step. It chooses every step itself.
    Steer,
}

// One tick in eight on average, independently for each sense.
const GLIMPSE: f32 = 0.125;

impl View {
    pub fn senses(self) -> usize {
        if self == Self::Steer {
            STEER_SENSES
        } else {
            SENSES
        }
    }

    pub fn choices(self) -> &'static [Choice] {
        use Choice::*;
        if self == Self::Steer {
            &[Move(0), Move(1), Move(2), Move(3), Rest]
        } else {
            &[Food, Water, Rest, Explore]
        }
    }

    pub fn apply(self, senses: &mut [f32; SENSES], rng: &mut Rng) {
        if matches!(self, Self::Full | Self::Steer) {
            return;
        }
        senses[9] = 0.0;
        senses[10] = 0.0;
        if self == Self::Glimpses {
            // The first sense is a constant.
            for sense in &mut senses[1..] {
                if rng.unit() >= GLIMPSE {
                    *sense = 0.0;
                }
            }
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Brain {
    #[serde(default)]
    view: View,
    pub units: usize,
    // Connections into unit i are links[starts[i]..starts[i + 1]], as (source, weight).
    starts: Vec<usize>,
    links: Vec<(u32, f32)>,
    input: Vec<f32>,
    pub output: Vec<f32>,
    // Steering brains only: HIDDEN weights per unit, then HIDDEN offsets. Their output then
    // reads this layer, with HIDDEN + 1 weights per choice.
    #[serde(default)]
    hidden: Vec<f32>,
    /// Predicts the next senses, once it has been learned.
    #[serde(default)]
    pub foresight: Option<Foresight>,
}

impl Brain {
    pub fn view(&self) -> View {
        self.view
    }

    /// Symmetric, positive wiring with random placement, scaled to a spectral radius.
    pub fn random(units: usize, density: f32, radius: f32, seed: u32, view: View) -> Self {
        let mut rng = Rng::new(seed ^ 0x51ed_270b);
        let mut wiring = vec![0.0; units * units];
        for i in 0..units {
            for j in 0..i {
                if rng.unit() < density {
                    let weight = normal(&mut rng).abs();
                    wiring[i * units + j] = weight;
                    wiring[j * units + i] = weight;
                }
            }
        }
        Self::from_wiring(units, &wiring, radius, seed, view)
    }

    pub fn from_wiring(units: usize, wiring: &[f32], radius: f32, seed: u32, view: View) -> Self {
        assert_eq!(wiring.len(), units * units);
        let scale = match spectral_radius(units, wiring) {
            r if r > 0.0 => radius / r,
            _ => 0.0,
        };
        let mut starts = vec![0];
        let mut links = Vec::new();
        for row in wiring.chunks_exact(units) {
            links.extend(
                row.iter()
                    .enumerate()
                    .filter(|(_, weight)| **weight != 0.0)
                    .map(|(j, weight)| (j as u32, weight * scale)),
            );
            starts.push(links.len());
        }
        let mut rng = Rng::new(seed ^ 0x2f6b_14c9);
        let (scale, hidden, output) = if view == View::Steer {
            (STEER_INPUT, (units + 1) * HIDDEN, HIDDEN + 1)
        } else {
            (1.0, 0, units)
        };
        Self {
            view,
            units,
            starts,
            links,
            input: (0..units * view.senses())
                .map(|_| (rng.unit() - 0.5) * scale)
                .collect(),
            output: vec![0.0; view.choices().len() * output],
            hidden: vec![0.0; hidden],
            foresight: None,
        }
    }

    pub fn with_output(&self, output: Vec<f32>) -> Self {
        assert_eq!(output.len(), self.output.len());
        Self {
            output,
            ..self.clone()
        }
    }

    pub fn with_layers(&self, hidden: Vec<f32>, output: Vec<f32>) -> Self {
        assert_eq!(hidden.len(), self.hidden.len());
        Self {
            hidden,
            ..self.with_output(output)
        }
    }

    pub fn hidden_size(&self) -> usize {
        self.hidden.len()
    }

    pub fn valid(&self) -> bool {
        self.starts.len() == self.units + 1
            && self.starts[0] == 0
            && self.starts.is_sorted()
            && self.starts[self.units] == self.links.len()
            && self.links.iter().all(|&(j, _)| (j as usize) < self.units)
            && self.foresight.as_ref().is_none_or(|f| f.valid(self.units))
            && self.input.len() == self.units * self.view.senses()
            && if self.view == View::Steer {
                self.hidden.len() == (self.units + 1) * HIDDEN
                    && self.output.len() == (HIDDEN + 1) * self.view.choices().len()
            } else {
                self.hidden.is_empty()
                    && self.output.len() == self.units * self.view.choices().len()
            }
    }

    pub fn think(&self, senses: &[f32], state: &mut Vec<f32>) -> Choice {
        let width = self.view.senses();
        assert_eq!(senses.len(), width);
        state.resize(self.units, 0.0);
        let next: Vec<f32> = (0..self.units)
            .map(|i| {
                let recurrent: f32 = self.links[self.starts[i]..self.starts[i + 1]]
                    .iter()
                    .map(|&(j, weight)| weight * state[j as usize])
                    .sum();
                let sensed = dot(&self.input[i * width..(i + 1) * width], senses);
                (recurrent + sensed).tanh()
            })
            .collect();
        *state = next;
        self.choose(state)
    }

    /// The choice with the highest score for this activity.
    pub fn choose(&self, state: &[f32]) -> Choice {
        let mut best = (self.view.choices()[0], f32::NEG_INFINITY);
        for (&choice, score) in self.view.choices().iter().zip(self.scores(state)) {
            if score > best.1 {
                best = (choice, score);
            }
        }
        best.0
    }

    /// One score per choice, in the order of the view's choices.
    pub fn scores(&self, state: &[f32]) -> Vec<f32> {
        let layer;
        let read = if self.hidden.is_empty() {
            state
        } else {
            layer = hidden_layer(&self.hidden, state);
            &layer[..]
        };
        self.output
            .chunks_exact(read.len())
            .map(|weights| dot(weights, read))
            .collect()
    }

    /// The strongest connections as (unit, unit, weight), each pair once.
    pub fn strongest_links(&self, count: usize) -> Vec<(usize, u32, f32)> {
        let mut links: Vec<_> = (0..self.units)
            .flat_map(|i| {
                self.links[self.starts[i]..self.starts[i + 1]]
                    .iter()
                    .filter(move |link| (link.0 as usize) < i && link.1 != 0.0)
                    .map(move |&(j, weight)| (i, j, weight))
            })
            .collect();
        links.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
        links.truncate(count);
        links
    }
}

/// Values of the hidden layer, followed by a constant 1.
pub fn hidden_layer(weights: &[f32], state: &[f32]) -> [f32; HIDDEN + 1] {
    let mut layer = [1.0; HIDDEN + 1];
    let (rows, offsets) = weights.split_at(state.len() * HIDDEN);
    layer[..HIDDEN].copy_from_slice(offsets);
    for (row, x) in rows.chunks_exact(HIDDEN).zip(state) {
        for (sum, weight) in layer[..HIDDEN].iter_mut().zip(row) {
            *sum += weight * x;
        }
    }
    for value in &mut layer[..HIDDEN] {
        *value = value.max(0.0);
    }
    layer
}

pub fn normal(rng: &mut Rng) -> f32 {
    (-2.0 * (1.0 - rng.unit()).ln()).sqrt() * (TAU * rng.unit()).cos()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

// Power iteration on the squared matrix, valid because the wiring is symmetric.
fn spectral_radius(units: usize, wiring: &[f32]) -> f32 {
    let multiply =
        |v: &[f32]| -> Vec<f32> { wiring.chunks_exact(units).map(|row| dot(row, v)).collect() };
    let mut v: Vec<f32> = (0..units).map(|i| 1.0 + (i % 7) as f32 * 0.01).collect();
    let mut radius = 0.0;
    for _ in 0..500 {
        let next = multiply(&multiply(&v));
        let size = dot(&next, &next).sqrt();
        if size == 0.0 {
            return 0.0;
        }
        radius = (size / dot(&v, &v).sqrt()).sqrt();
        v = next.iter().map(|x| x / size).collect();
    }
    radius
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_hide_only_what_they_should() {
        let seen = |view: View| {
            let mut rng = Rng::new(1);
            let mut counts = [0; SENSES];
            for _ in 0..8000 {
                let mut senses = [1.0; SENSES];
                view.apply(&mut senses, &mut rng);
                for (count, sense) in counts.iter_mut().zip(senses) {
                    *count += usize::from(sense == 1.0);
                }
            }
            counts
        };
        assert_eq!(seen(View::Full), [8000; SENSES]);
        for view in [View::Present, View::Glimpses] {
            assert_eq!(seen(view)[9..11], [0, 0]);
            assert_eq!(seen(view)[0], 8000);
        }
        assert_eq!(seen(View::Present)[1..9], [8000; 8]);
        assert!(
            seen(View::Glimpses)[1..9]
                .iter()
                .all(|n| (850..1150).contains(n))
        );
    }

    #[test]
    fn wiring_is_scaled_and_symmetric() {
        let brain = Brain::random(60, 0.11, 0.9, 3, View::Steer);
        assert!(brain.valid());
        let mut wiring = vec![0.0; 60 * 60];
        for i in 0..60 {
            for &(j, weight) in &brain.links[brain.starts[i]..brain.starts[i + 1]] {
                wiring[i * 60 + j as usize] = weight;
            }
        }
        assert!((spectral_radius(60, &wiring) - 0.9).abs() < 1e-3);
        assert!((0..60).all(|i| wiring[i * 61] == 0.0));
        assert!((0..60).all(|i| (0..60).all(|j| wiring[i * 60 + j] == wiring[j * 60 + i])));
        // A known case: eigenvalues are 2 and -2.
        assert!((spectral_radius(2, &[0.0, 2.0, 2.0, 0.0]) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn past_senses_change_the_state_only_through_wiring() {
        let state_after = |brain: &Brain, first: f32| {
            let mut state = Vec::new();
            brain.think(&[first; SENSES], &mut state);
            brain.think(&[0.5; SENSES], &mut state);
            state
        };
        let wired = Brain::random(40, 0.2, 0.9, 5, View::Full);
        assert_ne!(state_after(&wired, 0.0), state_after(&wired, 1.0));
        let unwired = Brain::from_wiring(40, &[0.0; 1600], 0.9, 5, View::Full);
        assert_eq!(state_after(&unwired, 0.0), state_after(&unwired, 1.0));
    }
}
