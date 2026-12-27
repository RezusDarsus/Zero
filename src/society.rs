use crate::cognition::{EpisodeKind, Place, Resource};
use crate::culture::Culture;
use crate::sim::{Activity, Agent, TICKS_PER_DAY};
use crate::terrain::{Rng, distance};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub const TICKS_PER_AGE_YEAR: u64 = TICKS_PER_DAY * 2;
pub const ADULT_AGE: u64 = 18;
const FAMILY_LIMIT: usize = 3;
const POPULATION_LIMIT: usize = 96;
const FRIENDSHIP: f32 = 0.42;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Life {
    pub born_at: u64,
    pub starting_age: u64,
    pub lifespan: u64,
    pub died_at: Option<u64>,
    pub generation: u32,
    pub parents: Option<[usize; 2]>,
    pub natal_family: Option<usize>,
    pub household: Option<usize>,
    pub food_portion: bool,
    pub water_portion: bool,
    #[serde(default)]
    pub water_bonus: f32,
    pub gifts_given: u32,
    pub gifts_received: u32,
    pub lessons_given: u32,
    pub lessons_received: u32,
}

impl Life {
    pub fn founder(seed: u32, id: usize) -> Self {
        let mut life = Self::child(seed, id, 0, 0, None, None);
        let mut rng = Rng::new(seed ^ (id as u32).wrapping_mul(0x28ac81fa) ^ 0xba315);
        life.starting_age = 19 + u64::from(rng.next() % 23);
        life
    }

    fn child(
        seed: u32,
        id: usize,
        tick: u64,
        generation: u32,
        parents: Option<[usize; 2]>,
        family: Option<usize>,
    ) -> Self {
        let mut rng = Rng::new(seed ^ (id as u32).wrapping_mul(0x39de89a7) ^ 0xa721);
        Self {
            born_at: tick,
            lifespan: 68 + u64::from(rng.next() % 25),
            generation,
            parents,
            natal_family: family,
            ..Self::default()
        }
    }

    pub fn age(&self, now: u64) -> u64 {
        self.starting_age
            + self.died_at.unwrap_or(now).saturating_sub(self.born_at) / TICKS_PER_AGE_YEAR
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Family {
    pub id: usize,
    pub parents: [usize; 2],
    pub children: Vec<usize>,
    pub home: usize,
    pub founded_at: u64,
    pub next_birth: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Bond {
    pub trust: f32,
    pub meetings: u32,
    pub last_met: u64,
    pub shared: u32,
    pub lessons: u32,
    last_lesson: Option<u64>,
    #[serde(default)]
    last_craft_lesson: Option<u64>,
    #[serde(default)]
    pub craft_lessons: u32,
}

#[derive(Clone, Serialize, Deserialize)]
struct RecordedEvent {
    tick: u64,
    kind: String,
    people: Vec<usize>,
    message: String,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Census {
    pub tick: u64,
    pub alive: usize,
    pub children: usize,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Society {
    pub founders: usize,
    pub families: Vec<Family>,
    bonds: BTreeMap<usize, BTreeMap<usize, Bond>>,
    events: VecDeque<RecordedEvent>,
    #[serde(default)]
    milestones: VecDeque<RecordedEvent>,
    census: VecDeque<Census>,
    births: usize,
    gifts: u64,
    lessons: u64,
    family_lessons: u64,
}

#[derive(Serialize)]
pub struct SocietyView<'a> {
    pub founders: usize,
    pub births: usize,
    pub deaths: usize,
    pub children: usize,
    pub households: usize,
    pub generations: u32,
    pub gifts: u64,
    pub lessons: u64,
    pub family_lessons: u64,
    pub ticks_per_age_year: u64,
    pub homes: Vec<usize>,
    pub census: &'a VecDeque<Census>,
    events: &'a VecDeque<RecordedEvent>,
    milestones: &'a VecDeque<RecordedEvent>,
}

#[derive(Serialize)]
pub struct Relationship<'a> {
    pub id: usize,
    pub bond: &'a Bond,
    pub friend: bool,
}

impl Society {
    pub fn initialize(&mut self, agents: &mut [Agent], seed: u32, tick: u64) {
        self.founders = agents.len();
        for agent in agents.iter_mut() {
            agent.life = Life::founder(seed, agent.id);
            agent.life.born_at = tick;
            if agent.activity == Activity::Dead {
                agent.life.died_at = Some(tick);
            }
        }
        self.record_census(tick, agents);
        self.record(
            tick,
            "society",
            &[],
            "The island began keeping a record of its society.".into(),
        );
    }

    pub fn view(&self, tick: u64, agents: &[Agent], alive: usize) -> SocietyView<'_> {
        let homes: Vec<_> = self
            .families
            .iter()
            .filter(|family| {
                family.parents.iter().chain(&family.children).any(|&id| {
                    living(&agents[id])
                        && (agents[id].life.household == Some(family.id)
                            || agents[id].life.age(tick) < ADULT_AGE)
                })
            })
            .map(|family| family.home)
            .collect();
        SocietyView {
            founders: self.founders,
            births: self.births,
            deaths: agents.len() - alive,
            children: agents
                .iter()
                .filter(|a| living(a) && a.life.age(tick) < ADULT_AGE)
                .count(),
            households: homes.len(),
            homes,
            generations: agents
                .iter()
                .map(|a| a.life.generation)
                .max()
                .map_or(0, |generation| generation + 1),
            gifts: self.gifts,
            lessons: self.lessons,
            family_lessons: self.family_lessons,
            ticks_per_age_year: TICKS_PER_AGE_YEAR,
            census: &self.census,
            events: &self.events,
            milestones: &self.milestones,
        }
    }

    pub fn relationships(&self, id: usize) -> Vec<Relationship<'_>> {
        let mut result = Vec::new();
        fn relationship(id: usize, bond: &Bond) -> Relationship<'_> {
            Relationship {
                id,
                friend: bond.trust >= FRIENDSHIP,
                bond,
            }
        }
        if let Some(neighbors) = self.bonds.get(&id) {
            result.extend(
                neighbors
                    .iter()
                    .map(|(&other, bond)| relationship(other, bond)),
            );
        }
        for (&other, neighbors) in self.bonds.range(..id) {
            if let Some(bond) = neighbors.get(&id) {
                result.push(relationship(other, bond));
            }
        }
        result.sort_unstable_by(|a, b| b.bond.trust.total_cmp(&a.bond.trust).then(a.id.cmp(&b.id)));
        result
    }

    pub fn valid(&self, count: usize) -> bool {
        (20..=50).contains(&self.founders)
            && self.founders <= count
            && self.births == count - self.founders
            && self.families.iter().enumerate().all(|(i, family)| {
                family.id == i
                    && family.home < crate::terrain::AREA
                    && family
                        .parents
                        .iter()
                        .chain(&family.children)
                        .all(|&id| id < count)
            })
    }

    pub fn death(&mut self, tick: u64, agent: &Agent, message: String) {
        let mut affected = vec![agent.id];
        if let Some(family) = agent.life.household.map(|id| &self.families[id]) {
            affected.extend(family.parents.into_iter().filter(|&id| id != agent.id));
            affected.extend(&family.children);
        }
        if let Some(parents) = agent.life.parents {
            affected.extend(parents);
        }
        self.record(tick, "death", &affected, message);
    }

    pub fn came_of_age(&mut self, tick: u64, agent: &Agent) {
        let mut people = vec![agent.id];
        if let Some(parents) = agent.life.parents {
            people.extend(parents);
        }
        self.record(
            tick,
            "milestone",
            &people,
            format!("{} reached adulthood.", agent.name),
        );
    }

    pub fn step(&mut self, tick: u64, seed: u32, agents: &mut Vec<Agent>, culture: &mut Culture) {
        let alive: Vec<_> = agents.iter().filter(|a| living(a)).map(|a| a.id).collect();
        for (i, &first) in alive.iter().enumerate() {
            for &second in &alive[i + 1..] {
                if distance(agents[first].position, agents[second].position) > 2 {
                    continue;
                }
                let eligible = can_parent(&agents[first], tick)
                    && can_parent(&agents[second], tick)
                    && agents[first].life.household.is_none()
                    && agents[second].life.household.is_none();
                let (left, right) = agents.split_at_mut(second);
                let (a, b) = (&mut left[first], &mut right[0]);
                let paired = self.meet(tick, a, b, culture);
                if eligible && paired && !related(first, second, agents) {
                    let id = self.families.len();
                    let family = Family {
                        id,
                        parents: [first, second],
                        children: Vec::new(),
                        home: agents[first].position,
                        founded_at: tick,
                        next_birth: tick + 2 * TICKS_PER_DAY,
                    };
                    self.families.push(family);
                    agents[first].life.household = Some(id);
                    agents[second].life.household = Some(id);
                    self.record(
                        tick,
                        "family",
                        &[first, second],
                        format!(
                            "{} and {} formed a household.",
                            agents[first].name, agents[second].name
                        ),
                    );
                }
            }
        }

        let mut living_count = alive.len();
        for family_id in 0..self.families.len() {
            if living_count >= POPULATION_LIMIT {
                break;
            }
            let family = &mut self.families[family_id];
            let [a, b] = family.parents;
            if family.children.len() >= FAMILY_LIMIT
                || tick < family.next_birth
                || !can_parent(&agents[a], tick)
                || !can_parent(&agents[b], tick)
                || [a, b]
                    .iter()
                    .all(|&id| distance(agents[id].position, family.home) > 5)
            {
                continue;
            }
            let id = agents.len();
            let generation = agents[a].life.generation.max(agents[b].life.generation) + 1;
            let life = Life::child(seed, id, tick, generation, Some([a, b]), Some(family_id));
            let mut child = Agent::newborn(seed, id, family.home, tick, life);
            child.express(crate::evolution::Genome::inherit(
                seed,
                id,
                agents[a].genome.as_ref().unwrap(),
                agents[b].genome.as_ref().unwrap(),
            ));
            let message = format!(
                "{} was born to {} and {}.",
                child.name, agents[a].name, agents[b].name
            );
            agents.push(child);
            family.children.push(id);
            family.next_birth = tick + (4 + family.children.len() as u64) * TICKS_PER_DAY;
            living_count += 1;
            self.births += 1;
            self.record(tick, "birth", &[id, a, b], message);
        }
        if tick.is_multiple_of(TICKS_PER_DAY) {
            self.record_census(tick, agents);
        }
    }

    fn meet(&mut self, tick: u64, a: &mut Agent, b: &mut Agent, culture: &mut Culture) -> bool {
        let family = a.life.parents.is_some_and(|p| p.contains(&b.id))
            || b.life.parents.is_some_and(|p| p.contains(&a.id))
            || a.life.parents.is_some() && a.life.parents == b.life.parents
            || a.life.household.is_some() && a.life.household == b.life.household;
        let bond = self.bonds.entry(a.id).or_default().entry(b.id).or_default();
        let previous = bond.trust;
        bond.trust = (bond.trust + if family { 0.20 } else { 0.13 }).min(1.0);
        bond.meetings += 1;
        bond.last_met = tick;
        let mut events = Vec::new();
        if !family && previous < FRIENDSHIP && bond.trust >= FRIENDSHIP {
            events.push((
                "friendship",
                format!("{} and {} became friends.", a.name, b.name),
            ));
        }
        if family || bond.trust >= FRIENDSHIP {
            for first_gives in [true, false] {
                let (giver, receiver) = if first_gives {
                    (&mut *a, &mut *b)
                } else {
                    (&mut *b, &mut *a)
                };
                if let Some(resource) = share(giver, receiver, family) {
                    let item = if resource == Resource::Food {
                        "food"
                    } else {
                        "water"
                    };
                    events.push((
                        "help",
                        format!("{} shared {} with {}.", giver.name, item, receiver.name),
                    ));
                    bond.trust = (bond.trust + 0.08).min(1.0);
                    bond.shared += 1;
                    self.gifts += 1;
                }
            }
            let allow_lessons = match crate::learning() {
                crate::Learning::Full => true,
                crate::Learning::Peers => a.life.generation == b.life.generation,
                _ => false,
            };
            if allow_lessons && bond.last_lesson.is_none_or(|last| tick - last >= 36) {
                let first_teaches = a.life.age(tick) >= b.life.age(tick);
                let (teacher, learner) = if first_teaches {
                    (&mut *a, &mut *b)
                } else {
                    (&mut *b, &mut *a)
                };
                let lesson =
                    teach(tick, teacher, learner).or_else(|| teach(tick, learner, teacher));
                if let Some(message) = lesson {
                    events.push(("lesson", message));
                    bond.lessons += 1;
                    bond.last_lesson = Some(tick);
                    self.lessons += 1;
                    self.family_lessons += u64::from(family);
                }
            }
            if allow_lessons && bond.last_craft_lesson.is_none_or(|last| tick - last >= 42) {
                let older_first = a.life.generation < b.life.generation
                    || a.life.generation == b.life.generation
                        && a.life.age(tick) >= b.life.age(tick);
                let (teacher, learner) = if older_first {
                    (&mut *a, &mut *b)
                } else {
                    (&mut *b, &mut *a)
                };
                if teach_craft(tick, teacher, learner, culture)
                    || teach_craft(tick, learner, teacher, culture)
                {
                    bond.craft_lessons += 1;
                    bond.last_craft_lesson = Some(tick);
                }
            }
        }
        let paired = bond.trust >= 0.68 && bond.meetings >= 5;
        for (kind, message) in events {
            self.record(tick, kind, &[a.id, b.id], message);
        }
        paired
    }

    fn record(&mut self, tick: u64, kind: &str, people: &[usize], message: String) {
        let entry = RecordedEvent {
            tick,
            kind: kind.into(),
            people: people.to_vec(),
            message,
        };
        if matches!(kind, "family" | "birth" | "milestone" | "death") {
            self.milestones.push_front(entry.clone());
            self.milestones.truncate(160);
        }
        self.events.push_front(entry);
        self.events.truncate(120);
    }

    fn record_census(&mut self, tick: u64, agents: &[Agent]) {
        let alive = agents.iter().filter(|agent| living(agent));
        self.census.push_back(Census {
            tick,
            alive: alive.clone().count(),
            children: alive
                .filter(|agent| agent.life.age(tick) < ADULT_AGE)
                .count(),
        });
        if self.census.len() > 112 {
            self.census.pop_front();
        }
    }
}

fn living(agent: &Agent) -> bool {
    agent.activity != Activity::Dead
}

fn can_parent(agent: &Agent, tick: u64) -> bool {
    living(agent) && agent.health >= 0.64 && (ADULT_AGE..=53).contains(&agent.life.age(tick))
}

fn related(a: usize, b: usize, agents: &[Agent]) -> bool {
    fn lineage(id: usize, agents: &[Agent]) -> Vec<usize> {
        let mut result = vec![id];
        if let Some(parents) = agents[id].life.parents {
            result.extend(parents);
            result.extend(
                parents
                    .into_iter()
                    .flat_map(|parent| agents[parent].life.parents.into_iter().flatten()),
            );
        }
        result
    }
    let a = lineage(a, agents);
    lineage(b, agents).iter().any(|id| a.contains(id))
}

fn share(giver: &mut Agent, receiver: &mut Agent, family: bool) -> Option<Resource> {
    let threshold = if family { 0.46 } else { 0.63 };
    let resource =
        if giver.life.water_portion && giver.thirst < 0.56 && receiver.thirst >= threshold {
            giver.life.water_portion = false;
            receiver.thirst =
                (receiver.thirst - 0.50 - std::mem::take(&mut giver.life.water_bonus)).max(0.04);
            receiver.drinks += 1;
            Resource::Water
        } else if giver.life.food_portion && giver.hunger < 0.57 && receiver.hunger >= threshold {
            giver.life.food_portion = false;
            receiver.hunger = (receiver.hunger - 0.48).max(0.04);
            receiver.meals += 1;
            Resource::Food
        } else {
            return None;
        };
    giver.life.gifts_given += 1;
    receiver.life.gifts_received += 1;
    Some(resource)
}

fn teach(tick: u64, teacher: &mut Agent, learner: &mut Agent) -> Option<String> {
    let place: Place = teacher
        .mind
        .places
        .iter()
        .copied()
        .filter(|place| {
            place.reliability >= 0.58
                && place.retry_after <= tick
                && distance(learner.position, place.position) <= 30
                && learner.mind.places.iter().all(|known| {
                    (known.position, known.resource) != (place.position, place.resource)
                })
        })
        .max_by(|a, b| {
            a.reliability
                .total_cmp(&b.reliability)
                .then(a.last_seen.cmp(&b.last_seen))
        })?;
    let kind = if place.resource == Resource::Food {
        EpisodeKind::LearnedFoodSite
    } else {
        EpisodeKind::LearnedSpring
    };
    let site = if place.resource == Resource::Food {
        "a food patch"
    } else {
        "a spring"
    };
    let topic = if place.resource == Resource::Food {
        0
    } else {
        1
    };
    if !crate::evolution::demonstrate(tick, teacher, learner, topic) {
        return None;
    }
    learner.mind.learn_place(place, teacher.id, tick, kind);
    teacher.life.lessons_given += 1;
    learner.life.lessons_received += 1;
    Some(format!(
        "{} taught {} where to find {}.",
        teacher.name, learner.name, site
    ))
}

fn teach_craft(tick: u64, a: &mut Agent, b: &mut Agent, culture: &mut Culture) -> bool {
    !a.workshop.recipes.is_empty()
        && crate::evolution::demonstrate(tick, a, b, 2)
        && culture.teach(tick, a, b)
}
