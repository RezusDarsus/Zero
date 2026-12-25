use crate::{sim::Agent, terrain::Rng};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Genome {
    pub pairs: [[f32; 2]; 5],
    pub mutations: u8,
}
impl Genome {
    pub fn founder(seed: u32, id: usize) -> Self {
        let mut rng = Rng::new(seed ^ (id as u32).wrapping_mul(0x821794ab));
        Self {
            pairs: std::array::from_fn(|_| [rng.unit(), rng.unit()]),
            mutations: 0,
        }
    }
    pub fn inherit(seed: u32, id: usize, a: &Self, b: &Self) -> Self {
        let mut rng = Rng::new(seed ^ (id as u32).wrapping_mul(0x582a91ef));
        let mut mutations = 0;
        let pairs = std::array::from_fn(|i| {
            [a, b].map(|parent| {
                let value = parent.pairs[i][rng.next() as usize % 2];
                if rng.unit() < 0.025 {
                    mutations += 1;
                    (value + 0.24 * (rng.unit() - 0.5)).clamp(0., 1.)
                } else {
                    value
                }
            })
        });
        Self { pairs, mutations }
    }
    pub fn value(&self, i: usize) -> f32 {
        (self.pairs[i][0] + self.pairs[i][1]) * 0.5
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Speech {
    pub words: [String; 3],
    pub evidence: [u8; 3],
    pub understood: u64,
    pub reply: String,
}

impl Agent {
    pub fn express(&mut self, genome: Genome) {
        self.mind.personality.curiosity = genome.value(0);
        self.mind.personality.caution = genome.value(1);
        self.mind.personality.patience = genome.value(2);
        self.genome = Some(genome);
    }
}

// A demonstration grounds the sound. A familiar sound can convey the meaning on its own.
pub fn demonstrate(tick: u64, speaker: &mut Agent, listener: &mut Agent, i: usize) -> bool {
    let s = &mut speaker.speech;
    let l = &mut listener.speech;
    if s.words[i].is_empty() {
        let mut rng = Rng::new((tick as u32) ^ (speaker.id as u32).wrapping_mul(71389) ^ i as u32);
        let sounds = [
            "ka", "mi", "ru", "ta", "lo", "si", "na", "po", "ve", "mu", "da", "ki",
        ];
        loop {
            let word = format!(
                "{}{}",
                sounds[rng.next() as usize % 12],
                sounds[rng.next() as usize % 12]
            );
            if !s.words.contains(&word) && !l.words.contains(&word) {
                s.words[i] = word;
                s.evidence[i] = 2;
                break;
            }
        }
    }
    if l.words[i] == s.words[i] {
        let known = l.evidence[i] >= 2;
        l.evidence[i] = l.evidence[i].saturating_add(1).min(6);
        l.understood += u64::from(known);
        s.evidence[i] = s.evidence[i].saturating_add(1).min(6);
        return known;
    }
    if l.evidence[i] > 1 {
        l.evidence[i] -= 1
    } else if !l.words.contains(&s.words[i]) {
        l.words[i] = s.words[i].clone();
        l.evidence[i] = 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inheritance_and_mutation() {
        let a = Genome {
            pairs: [[0.25; 2]; 5],
            mutations: 0,
        };
        let b = Genome {
            pairs: [[0.75; 2]; 5],
            mutations: 0,
        };
        let mut total = 0;
        for id in 0..500 {
            let g = Genome::inherit(42, id, &a, &b);
            assert_eq!(g.pairs, Genome::inherit(42, id, &a, &b).pairs);
            let changes = g
                .pairs
                .iter()
                .flat_map(|p| [p[0] != 0.25, p[1] != 0.75])
                .filter(|x| *x)
                .count();
            assert_eq!(changes, g.mutations as usize);
            total += changes;
        }
        assert!(total > 0 && total < 300);
    }
}
