use crate::terrain::{AREA, Biome, Rng, distance};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const EPISODE_LIMIT: usize = 32;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Personality {
    pub curiosity: f32,
    pub caution: f32,
    pub patience: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resource {
    Food,
    Water,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Intent {
    Arrived,
    ExploreNew,
    ExploreFamiliar,
    LookForFood,
    LookForWater,
    NearbyFood,
    NearbyWater,
    RecallFood,
    RecallWater,
    Eat,
    Drink,
    Rest,
    GoHome,
    FollowParent,
    Experiment,
    Craft,
    Dead,
}

impl Intent {
    pub fn recall(self) -> bool {
        matches!(self, Self::RecallFood | Self::RecallWater)
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Decision {
    pub intent: Intent,
    pub destination: Option<usize>,
    pub since_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EpisodeKind {
    Arrived,
    MemoryStarted,
    DiscoveredFood,
    Ate,
    FoundFoodEmpty,
    DiscoveredSpring,
    Drank,
    Rested,
    Born,
    LearnedFoodSite,
    LearnedSpring,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Episode {
    pub tick: u64,
    pub position: usize,
    pub kind: EpisodeKind,
    pub from_recall: bool,
    pub expectation: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_agent: Option<usize>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Place {
    pub position: usize,
    pub resource: Resource,
    pub last_seen: u64,
    pub successes: u32,
    pub misses: u32,
    pub reliability: f32,
    pub retry_after: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learned_from: Option<usize>,
}

// One online logistic unit learns a food-availability prior from biome and season.
#[derive(Clone, Default, Serialize, Deserialize)]
struct FoodModel {
    weights: [f32; 7],
}

impl FoodModel {
    fn features(biome: Biome, season: usize) -> [usize; 3] {
        [0, if biome == Biome::Forest { 1 } else { 2 }, 3 + season]
    }

    fn predict(&self, biome: Biome, season: usize) -> f32 {
        let score: f32 = Self::features(biome, season)
            .iter()
            .map(|&i| self.weights[i])
            .sum();
        1.0 / (1.0 + (-score).exp())
    }

    fn observe(&mut self, biome: Biome, season: usize, success: bool) {
        let error = f32::from(u8::from(success)) - self.predict(biome, season);
        for i in Self::features(biome, season) {
            self.weights[i] = (self.weights[i] + 0.24 * error).clamp(-4.0, 4.0);
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Mind {
    pub personality: Personality,
    pub decision: Decision,
    pub places: Vec<Place>,
    pub episodes: VecDeque<Episode>,
    pub visited_cells: u32,
    pub recall_trips: u32,
    pub successful_returns: u32,
    pub empty_patches: u32,
    pub frustration: f32,
    visits: Vec<u8>,
    boredom: f32,
    food_model: FoodModel,
}

pub struct Observation {
    pub tick: u64,
    pub position: usize,
    pub resource: Resource,
    pub biome: Biome,
    pub season: usize,
    pub success: bool,
    pub from_recall: bool,
}

impl Mind {
    pub fn valid(&self) -> bool {
        self.visits.len() == AREA && self.places.iter().all(|place| place.position < AREA)
    }

    pub fn new(seed: u32, id: usize, position: usize) -> Self {
        let mut rng = Rng::new(seed ^ 0xa13fe734 ^ (id as u32).wrapping_mul(0x9e3779b9));
        let personality = Personality {
            curiosity: 0.12 + rng.unit() * 0.76,
            caution: 0.12 + rng.unit() * 0.76,
            patience: 0.12 + rng.unit() * 0.76,
        };
        let mut mind = Self {
            personality,
            decision: Decision {
                intent: Intent::Arrived,
                destination: None,
                since_tick: 0,
            },
            places: Vec::new(),
            episodes: VecDeque::new(),
            visited_cells: 0,
            recall_trips: 0,
            successful_returns: 0,
            empty_patches: 0,
            frustration: 0.0,
            visits: vec![0; AREA],
            boredom: 0.0,
            food_model: FoodModel::default(),
        };
        mind.enter(position);
        mind.remember(0, position, EpisodeKind::Arrived, false, None);
        mind
    }

    pub fn begin_recording(&mut self, tick: u64, position: usize) {
        self.episodes.clear();
        self.decision.since_tick = tick;
        self.remember(tick, position, EpisodeKind::MemoryStarted, false, None);
    }

    pub fn begin_life(&mut self, tick: u64, position: usize) {
        self.episodes.clear();
        self.decision.since_tick = tick;
        self.remember(tick, position, EpisodeKind::Born, false, None);
    }

    pub fn learn_place(&mut self, place: Place, teacher: usize, tick: u64, kind: EpisodeKind) {
        let confidence = (place.reliability * 0.83).min(0.76);
        self.places.push(Place {
            reliability: confidence,
            successes: 0,
            misses: 0,
            learned_from: Some(teacher),
            ..place
        });
        self.remember(tick, place.position, kind, false, Some(confidence));
        self.episodes[0].source_agent = Some(teacher);
    }

    pub fn remember(
        &mut self,
        tick: u64,
        position: usize,
        kind: EpisodeKind,
        from_recall: bool,
        expectation: Option<f32>,
    ) {
        self.episodes.push_front(Episode {
            tick,
            position,
            kind,
            from_recall,
            expectation,
            source_agent: None,
        });
        self.episodes.truncate(EPISODE_LIMIT);
    }

    pub fn enter(&mut self, position: usize) {
        let visits = &mut self.visits[position];
        if *visits == 0 {
            self.visited_cells += 1;
            self.boredom = (self.boredom - 0.18).max(0.0);
        } else {
            self.boredom = (self.boredom + 0.035).min(1.0);
        }
        *visits = visits.saturating_add(1);
    }

    pub fn unfamiliar(&self, position: usize) -> bool {
        self.visits[position] == 0
    }

    pub fn curiosity(&self) -> f32 {
        (0.09 + 0.70 * self.personality.curiosity + 0.31 * self.boredom + 0.16 * self.frustration)
            .min(1.0)
    }

    pub fn exploration_score(&self, position: usize) -> f32 {
        let novelty = 1.0 / (1.0 + f32::from(self.visits[position]));
        (2.0 * self.curiosity() - 0.75) * novelty
    }

    pub fn decide(&mut self, tick: u64, intent: Intent, destination: Option<usize>) {
        if self.decision.intent == intent && self.decision.destination == destination {
            return;
        }
        if intent.recall() {
            self.recall_trips += 1;
        }
        self.decision = Decision {
            intent,
            destination,
            since_tick: tick,
        };
    }

    pub fn observe(&mut self, observation: Observation) {
        let Observation {
            tick,
            position,
            resource,
            biome,
            season,
            success,
            from_recall,
        } = observation;
        let index = self
            .places
            .iter()
            .position(|place| place.position == position && place.resource == resource);
        let first = index.is_none();
        let index = index.unwrap_or_else(|| {
            self.places.push(Place {
                position,
                resource,
                last_seen: tick,
                successes: 0,
                misses: 0,
                reliability: if resource == Resource::Food {
                    self.food_model.predict(biome, season)
                } else {
                    0.85
                },
                retry_after: 0,
                learned_from: None,
            });
            self.places.len() - 1
        });
        let place = &mut self.places[index];
        let reward = f32::from(u8::from(success));
        place.reliability += 0.36 * (reward - place.reliability);
        place.last_seen = tick;
        if success {
            place.successes += 1;
            place.retry_after = 0;
            self.frustration *= 0.58;
            if from_recall {
                self.successful_returns += 1;
            }
        } else {
            place.misses += 1;
            self.empty_patches += 1;
            self.frustration = (self.frustration + 0.32).min(1.0);
            place.retry_after = tick + (36.0 + 132.0 * self.personality.patience) as u64;
        }
        let expectation = place.reliability;
        if resource == Resource::Food {
            self.food_model.observe(biome, season, success);
        }
        let kind = match (resource, success, first) {
            (Resource::Food, false, _) => EpisodeKind::FoundFoodEmpty,
            (Resource::Food, true, true) => EpisodeKind::DiscoveredFood,
            (Resource::Food, true, false) => EpisodeKind::Ate,
            (Resource::Water, _, true) => EpisodeKind::DiscoveredSpring,
            (Resource::Water, _, false) => EpisodeKind::Drank,
        };
        self.remember(tick, position, kind, from_recall, Some(expectation));
    }

    pub fn recalled_places(
        &self,
        from: usize,
        resource: Resource,
        tick: u64,
        season: usize,
        biome_at: impl Fn(usize) -> Biome,
    ) -> Vec<(usize, f32)> {
        if crate::learning() == crate::Learning::NoRecall {
            return Vec::new();
        }
        let mut candidates: Vec<_> = self
            .places
            .iter()
            .filter_map(|place| {
                let range = distance(from, place.position);
                if (crate::learning() == crate::Learning::Decay
                    && tick.saturating_sub(place.last_seen) >= crate::sim::TICKS_PER_DAY)
                    || place.resource != resource
                    || !(1..=30).contains(&range)
                    || place.retry_after > tick
                {
                    return None;
                }
                let prior = if resource == Resource::Food {
                    self.food_model.predict(biome_at(place.position), season)
                } else {
                    1.0
                };
                let age = (tick - place.last_seen) as f32;
                let freshness = if resource == Resource::Food {
                    0.7 + 0.3 / (1.0 + age / 280.0)
                } else {
                    1.0
                };
                let score = (10.0 * place.reliability * freshness
                    + 3.0 * prior
                    + 5.0 * self.personality.caution)
                    - range as f32;
                Some((place.position, score))
            })
            .collect();
        candidates.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        candidates.truncate(4);
        candidates
    }

    pub fn food_expectation(&self, biome: Biome, season: usize) -> f32 {
        self.food_model.predict(biome, season)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_visit_reduces_expectations_and_defers_return() {
        let mut mind = Mind::new(42, 0, 100);
        let observation = |tick, success| Observation {
            tick,
            position: 105,
            resource: Resource::Food,
            biome: Biome::Forest,
            season: 0,
            success,
            from_recall: tick > 1,
        };
        mind.observe(observation(1, true));
        let old_confidence = mind.places[0].reliability;
        let old_prediction = mind.food_expectation(Biome::Forest, 0);
        assert_eq!(
            mind.recalled_places(100, Resource::Food, 2, 0, |_| Biome::Forest)[0].0,
            105
        );

        mind.observe(observation(2, false));
        let site = mind.places[0];
        assert!(site.reliability < old_confidence);
        assert!(mind.food_expectation(Biome::Forest, 0) < old_prediction);
        assert!(
            mind.recalled_places(100, Resource::Food, 3, 0, |_| Biome::Forest)
                .is_empty()
        );
        assert_eq!(
            mind.recalled_places(100, Resource::Food, site.retry_after, 0, |_| Biome::Forest)[0].0,
            105
        );
        assert_eq!(mind.episodes[0].kind, EpisodeKind::FoundFoodEmpty);
        assert_eq!(mind.empty_patches, 1);
    }
}
