use crate::cognition::{Decision, EpisodeKind, Intent, Mind, Observation, Personality, Resource};
use crate::controller::{Brain, Choice, SENSES, STEER_SENSES, View};
use crate::culture::{Culture, CultureView, Task, Work, Workshop};
use crate::evolution::{Genome, Speech};
use crate::foresight::{Diary, Surprise};
use crate::society::{ADULT_AGE, Life, Society, SocietyView, TICKS_PER_AGE_YEAR};
use crate::terrain::{self, AREA, Biome, Rng, Tile, WIDTH, distance, neighbors};
use serde::{Deserialize, Serialize, Serializer};
use std::collections::VecDeque;
use std::sync::Arc;

pub const MINUTES_PER_TICK: u64 = 10;
pub const TICKS_PER_DAY: u64 = 144;
const DAYS_PER_SEASON: u64 = 28;
const START_TICK: u64 = 6 * 6;
const EVENT_LIMIT: usize = 80;
const NAMES: [&str; 50] = [
    "Ada", "Ivo", "Mira", "Ren", "Nia", "Luka", "Tala", "Oren", "Sana", "Kian", "Edda", "Vera",
    "Pia", "Niko", "Iris", "Una", "Elio", "Vale", "Ari", "Alba", "Soren", "Rumi", "Noa", "Lina",
    "Cato", "Anya", "Lior", "Tavi", "Esme", "Ravi", "Zora", "Ilse", "Lumi", "Thea", "Juno", "Bea",
    "Asha", "Oona", "Milo", "Tess", "Pavel", "Enzo", "Mae", "Eira", "Leni", "Nell", "Aven", "Remy",
    "Mina", "Olin",
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Activity {
    Exploring,
    SeekingFood,
    SeekingWater,
    Eating,
    Drinking,
    Resting,
    ReturningHome,
    FollowingFamily,
    Experimenting,
    Crafting,
    Dead,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Agent {
    #[serde(default)]
    pub genome: Option<Genome>,
    #[serde(default)]
    pub speech: Speech,
    pub id: usize,
    pub name: String,
    pub position: usize,
    pub hunger: f32,
    pub thirst: f32,
    pub fatigue: f32,
    pub health: f32,
    pub activity: Activity,
    pub distance_m: f32,
    pub meals: u32,
    pub drinks: u32,
    pub mind: Mind,
    #[serde(default)]
    pub life: Life,
    #[serde(default)]
    pub workshop: Workshop,
    target: usize,
    previous: Option<usize>,
    pace: f32,
}

impl Agent {
    pub fn newborn(seed: u32, id: usize, position: usize, tick: u64, life: Life) -> Self {
        let mut mind = Mind::new(seed, id, position);
        mind.begin_life(tick, position);
        let first_name = NAMES[id % NAMES.len()];
        let name = if id < NAMES.len() {
            first_name.into()
        } else {
            format!("{first_name} {}", id / NAMES.len() + 1)
        };
        Self {
            id,
            name,
            position,
            life,
            genome: None,
            speech: Speech::default(),
            workshop: Workshop::default(),
            mind,
            activity: Activity::Resting,
            hunger: 0.18,
            thirst: 0.16,
            fatigue: 0.28,
            health: 1.0,
            distance_m: 0.0,
            meals: 0,
            drinks: 0,
            target: position,
            previous: None,
            pace: 0.94 + (id % 17) as f32 * 0.008,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    Storm,
}

#[derive(Debug, Serialize)]
pub struct Conditions {
    pub day: u64,
    pub minute: u64,
    pub season: &'static str,
    pub daylight: f32,
    pub temperature_c: f32,
    pub weather: Weather,
    #[serde(skip)]
    season_index: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub tick: u64,
    pub kind: String,
    pub agent_id: Option<usize>,
    pub message: String,
}

#[derive(Serialize)]
pub struct Snapshot<'a> {
    pub seed: u32,
    pub tick: u64,
    pub conditions: Conditions,
    pub population: usize,
    pub society: SocietyView<'a>,
    pub culture: CultureView<'a>,
    #[serde(serialize_with = "serialize_agents")]
    pub agents: &'a [Agent],
    pub events: &'a VecDeque<Event>,
    pub food: &'a [f32],
}

#[derive(Deserialize)]
pub struct PhaseOneSnapshot {
    seed: u32,
    tick: u64,
    conditions: PhaseOneConditions,
    agents: Vec<PhaseOneAgent>,
    events: VecDeque<Event>,
    food: Vec<f32>,
}

#[derive(Deserialize)]
struct PhaseOneConditions {
    weather: Weather,
}

#[derive(Deserialize)]
struct PhaseOneAgent {
    id: usize,
    name: String,
    position: usize,
    hunger: f32,
    thirst: f32,
    fatigue: f32,
    health: f32,
    activity: Activity,
    distance_m: f32,
    meals: u32,
    drinks: u32,
}

#[derive(Serialize)]
struct AgentView<'a> {
    id: usize,
    name: &'a str,
    position: usize,
    hunger: f32,
    thirst: f32,
    fatigue: f32,
    health: f32,
    activity: Activity,
    distance_m: f32,
    meals: u32,
    drinks: u32,
    genome: &'a Option<Genome>,
    speech: &'a Speech,
    personality: Personality,
    decision: Decision,
    curiosity: f32,
    frustration: f32,
    visited_cells: u32,
    recall_trips: u32,
    successful_returns: u32,
    empty_patches: u32,
    life: &'a Life,
}

fn serialize_agents<S: Serializer>(agents: &[Agent], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(agents.iter().map(|a| AgentView {
        id: a.id,
        name: &a.name,
        position: a.position,
        hunger: a.hunger,
        thirst: a.thirst,
        fatigue: a.fatigue,
        health: a.health,
        activity: a.activity,
        distance_m: a.distance_m,
        meals: a.meals,
        drinks: a.drinks,
        genome: &a.genome,
        speech: &a.speech,
        personality: a.mind.personality,
        decision: a.mind.decision,
        curiosity: a.mind.curiosity(),
        frustration: a.mind.frustration,
        visited_cells: a.mind.visited_cells,
        recall_trips: a.mind.recall_trips,
        successful_returns: a.mind.successful_returns,
        empty_patches: a.mind.empty_patches,
        life: &a.life,
    }))
}

#[derive(Serialize)]
pub struct Map<'a> {
    pub seed: u32,
    pub width: usize,
    pub meters_per_cell: f32,
    pub land_cells: usize,
    pub tiles: &'a [Tile],
}

// A brain's activity, and the direction of its last step until it is sensed.
#[derive(Clone, Default)]
struct BrainState {
    units: Vec<f32>,
    // What it sensed last, for the live page.
    senses: Option<[f32; STEER_SENSES]>,
    moved: Option<usize>,
    last_choice: Option<u8>,
    // Newest last.
    surprises: VecDeque<Surprise>,
    // How used it is to surprises in each sense, above the usual limit.
    used_to: [f32; STEER_SENSES],
    // A reaction in progress, and its remaining steps.
    reacting: Option<(Choice, u8)>,
    reactions: u32,
    // Used only by the teacher.
    heading: usize,
    food: Option<usize>,
    water: Option<usize>,
}

/// Moments collected while a teacher watches: the brain's activity and the teacher's choice.
#[derive(Clone, Default)]
pub struct Lessons {
    /// The teacher's choices are carried out, instead of the brain's.
    pub teacher_acts: bool,
    pub units: Vec<f32>,
    pub choices: Vec<u8>,
    pub agreed: u64,
    pub count: u64,
}

// How far a steering brain sees, in steps. Hand-written walkers with this sight lived about
// twice as long when they could remember places, so memory is worth having.
const STEER_SIGHT: usize = 3;

// Real food never gives a signal above 0.75.
const LURE: f32 = 5.0;
const VANISH_AFTER: u64 = 4;

/// What an agent does when it is surprised. These rules are written by hand, and only the
/// moment they start comes from the brain's own prediction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reaction {
    #[default]
    None,
    /// Stop and rest.
    Freeze,
    /// Go towards surprising food or water.
    Approach,
    /// Go away from it.
    Avoid,
}

impl std::str::FromStr for Reaction {
    type Err = ();

    fn from_str(name: &str) -> Result<Self, ()> {
        match name {
            "none" => Ok(Self::None),
            "freeze" => Ok(Self::Freeze),
            "approach" => Ok(Self::Approach),
            "avoid" => Ok(Self::Avoid),
            _ => Err(()),
        }
    }
}

const REACTION_STEPS: u8 = 2;
// Each reaction to a sense makes the next one need more surprise. This fades in about a day.
const GETS_USED_TO: f32 = 1.5;
const FORGETS: f32 = 0.99;

/// Unusual things the live page can show to one agent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Oddity {
    /// Food on all the ground the agent can see.
    Feast,
    /// A food signal far stronger than any real one.
    Lure,
    /// Something no sense can detect.
    Giant,
    /// Food all around that suddenly disappears.
    Vanish,
}

fn direction(from: usize, to: usize) -> usize {
    match to as isize - from as isize {
        1 => 0,
        -1 => 2,
        step if step > 0 => 1,
        _ => 3,
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    seed: u32,
    tick: u64,
    #[serde(skip)]
    tiles: Vec<Tile>,
    land_cells: usize,
    meters_per_cell: f32,
    food: Vec<f32>,
    #[serde(skip)]
    food_sites: Vec<usize>,
    agents: Vec<Agent>,
    events: VecDeque<Event>,
    weather: Weather,
    rng: Rng,
    #[serde(default)]
    society: Society,
    #[serde(default)]
    culture: Culture,
    // Experiment mode: the share of food sites that exist. None is the normal island.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    experiment: Option<f32>,
    // When set, this brain replaces the rules that choose between needs, rest and exploring.
    #[serde(skip)]
    brain: Option<Arc<Brain>>,
    #[serde(skip)]
    brain_states: Vec<BrainState>,
    #[serde(skip)]
    pub lessons: Option<Lessons>,
    #[serde(skip)]
    pub diary: Option<Diary>,
    #[serde(skip)]
    pub reaction: Reaction,
    // A false food signal for one agent: who, direction and last tick.
    #[serde(skip)]
    lure: Option<(usize, usize, u64)>,
    #[serde(skip)]
    visit_marks: Vec<u32>,
    #[serde(skip)]
    search_id: u32,
}

#[derive(Clone, Copy)]
struct Route {
    next: usize,
    destination: usize,
    length: usize,
}

// Removes food sites by a fixed draw per site, so a smaller share is a subset of a larger one.
// The remaining sites hold more, keeping total food about equal: finding food is the challenge.
fn concentrate_food(tiles: &mut [Tile], seed: u32, share: f32) {
    for (i, tile) in tiles.iter_mut().enumerate() {
        let draw = Rng::new(seed ^ 0x6f1d_93b5 ^ (i as u32).wrapping_mul(0x9e37_79b9)).unit();
        if draw >= share {
            tile.food_capacity = 0.0;
        } else {
            tile.food_capacity /= share;
        }
    }
}

impl World {
    pub fn import_phase_one(old: PhaseOneSnapshot) -> Result<Self, &'static str> {
        if !(20..=50).contains(&old.agents.len()) || old.food.len() != AREA {
            return Err("Invalid Phase 1 snapshot dimensions");
        }
        let mut world = Self::new(old.seed, old.agents.len());
        if old.agents.iter().enumerate().any(|(id, agent)| {
            agent.id != id
                || !world.tiles.get(agent.position).is_some_and(Tile::walkable)
                || ![agent.hunger, agent.thirst, agent.fatigue, agent.health]
                    .iter()
                    .all(|value| (0.0..=1.0).contains(value))
        }) || old
            .food
            .iter()
            .zip(&world.tiles)
            .any(|(amount, tile)| !(0.0..=tile.food_capacity).contains(amount))
        {
            return Err("Invalid Phase 1 agent position, needs, or resource stock");
        }
        world.tick = old.tick;
        world.weather = old.conditions.weather;
        world.food = old.food;
        world.events = old.events;
        for (agent, prior) in world.agents.iter_mut().zip(old.agents) {
            agent.name = prior.name;
            agent.position = prior.position;
            agent.hunger = prior.hunger;
            agent.thirst = prior.thirst;
            agent.fatigue = prior.fatigue;
            agent.health = prior.health;
            agent.activity = prior.activity;
            agent.distance_m = prior.distance_m;
            agent.meals = prior.meals;
            agent.drinks = prior.drinks;
            agent.target = prior.position;
            agent.mind = Mind::new(old.seed, agent.id, prior.position);
            agent.express(Genome::founder(old.seed, agent.id));
            agent.mind.begin_recording(old.tick, prior.position);
            if prior.activity == Activity::Dead {
                agent.mind.decide(old.tick, Intent::Dead, None);
            }
        }
        world.log(
            "world",
            None,
            "Inhabitants began recording personal memories.".into(),
        );
        world.society = Society::default();
        world
            .society
            .initialize(&mut world.agents, old.seed, old.tick);
        world.culture.started_at = Some(old.tick);
        Ok(world)
    }

    pub fn new(seed: u32, population: usize) -> Self {
        Self::create(seed, population, None)
    }

    pub fn new_experiment(seed: u32, population: usize, food_share: f32) -> Self {
        Self::create(seed, population, Some(food_share))
    }

    pub fn restart(&self, seed: u32) -> Self {
        Self::create(seed, self.society.founders, self.experiment)
    }

    pub fn experiment(&self) -> Option<f32> {
        self.experiment
    }

    pub fn set_brain(&mut self, brain: Option<Arc<Brain>>) {
        self.brain_states = vec![BrainState::default(); self.agents.len()];
        self.brain = brain;
    }

    // What a steering brain senses. Nothing here comes from the agent's place memory.
    fn surroundings(&mut self, id: usize, conditions: &Conditions) -> [f32; STEER_SENSES] {
        let from = self.agents[id].position;
        let food = self.route(from, STEER_SIGHT, |world, i| world.food[i] >= 1.0);
        let water = self.route(from, STEER_SIGHT, |world, i| world.tiles[i].spring);
        let agent = &self.agents[id];
        let mut senses = [0.0; STEER_SENSES];
        senses[..11].copy_from_slice(&[
            1.0,
            agent.hunger,
            agent.thirst,
            agent.fatigue,
            agent.health,
            conditions.daylight,
            conditions.temperature_c / 30.0,
            f32::from(u8::from(agent.life.food_portion)),
            f32::from(u8::from(agent.life.water_portion)),
            f32::from(u8::from(self.food[from] >= 1.0)),
            f32::from(u8::from(self.tiles[from].spring)),
        ]);
        // Nearest visible food and water: closeness, in the direction of the first step.
        for (offset, route) in [(11, food), (15, water)] {
            if let Some(route) = route {
                senses[offset + direction(from, route.next)] =
                    1.0 - route.length as f32 / (STEER_SIGHT + 1) as f32;
            }
        }
        if let Some((who, way, until)) = self.lure
            && who == id
            && self.tick <= until
        {
            senses[11..15].fill(0.0);
            senses[11 + way] = LURE;
        }
        for way in 0..4 {
            if self.step_from(from, way).is_none() {
                senses[19 + way] = 1.0;
            }
        }
        if let Some(way) = self.brain_states[id].moved.take() {
            senses[23 + way] = 1.0;
        }
        senses
    }

    fn record_lesson(&mut self, id: usize, choice: Choice, taught: Choice) -> Choice {
        let lessons = self.lessons.as_mut().unwrap();
        lessons.count += 1;
        lessons.agreed += u64::from(choice == taught);
        // Neighbouring moments are nearly the same, so one in eight is enough.
        if (self.tick as usize + id).is_multiple_of(8) {
            let taught = View::Steer.choices().iter().position(|&c| c == taught);
            lessons.units.extend(&self.brain_states[id].units);
            lessons.choices.push(taught.unwrap() as u8);
        }
        if lessons.teacher_acts { taught } else { choice }
    }

    // A hand-written walker with the brain's sight and a lasting memory of the last food and
    // water it saw. It shows the brain what to do during training and is never used in tests.
    fn teacher(&mut self, id: usize) -> Choice {
        let from = self.agents[id].position;
        let food_here = self.food[from] >= 1.0;
        let water_here = self.tiles[from].spring;
        let food = self.route(from, STEER_SIGHT, |world, i| world.food[i] >= 1.0);
        let water = self.route(from, STEER_SIGHT, |world, i| world.tiles[i].spring);
        let state = &mut self.brain_states[id];
        if food_here {
            state.food = Some(from);
        } else if let Some(route) = food {
            state.food = Some(route.destination);
        } else if state.food == Some(from) {
            state.food = None;
        }
        if water_here {
            state.water = Some(from);
        } else if let Some(route) = water {
            state.water = Some(route.destination);
        }
        let agent = &self.agents[id];
        let (hunger, thirst, fatigue) = (agent.hunger, agent.thirst, agent.fatigue);
        let resting = agent.activity == Activity::Resting;
        if fatigue > 0.9
            || (hunger.max(thirst) < 0.74 && (fatigue > 0.76 || (resting && fatigue > 0.14)))
        {
            return Choice::Rest;
        }
        let goal = if thirst > 0.5 && thirst + 0.09 >= hunger {
            state.water
        } else {
            state.food
        };
        if goal == Some(from) {
            return Choice::Rest;
        }
        if let Some(goal) = goal
            && let Some(route) = self.route(from, 60, |_, i| i == goal)
        {
            return Choice::Move(direction(from, route.next));
        }
        // Nothing to go to: walk straight, and turn when the way is blocked.
        let heading = self.brain_states[id].heading;
        let way = [0, 1, 3, 2]
            .into_iter()
            .map(|turn| (heading + turn) % 4)
            .find(|&way| self.step_from(from, way).is_some())
            .unwrap_or(heading);
        self.brain_states[id].heading = way;
        Choice::Move(way)
    }

    fn step_from(&self, from: usize, way: usize) -> Option<usize> {
        neighbors(from).find(|&i| direction(from, i) == way && self.tiles[i].walkable())
    }

    // The action that replaces the brain's choice while an agent reacts to a surprise.
    fn react(&mut self, id: usize, brain: &Brain) -> Option<Choice> {
        if self.reaction == Reaction::None {
            return None;
        }
        let limit = brain.foresight.as_ref()?.limit;
        let state = &mut self.brain_states[id];
        for used in &mut state.used_to {
            *used *= FORGETS;
        }
        if let Some(last) = state.surprises.back()
            && last.tick == self.tick
            && last.amount > limit * (1.0 + state.used_to[last.sense])
        {
            // Food signals are senses 11 to 14 and water signals 15 to 18.
            let towards = ((11..19).contains(&last.sense) && last.sensed > last.expected)
                .then(|| (last.sense - 11) % 4);
            let action = match self.reaction {
                Reaction::None => None,
                Reaction::Freeze => Some(Choice::Rest),
                Reaction::Approach => towards.map(Choice::Move),
                Reaction::Avoid => towards.map(|way| Choice::Move((way + 2) % 4)),
            };
            if let Some(action) = action {
                let used = &mut state.used_to[last.sense];
                *used = (1.0 + *used) * GETS_USED_TO - 1.0;
                state.reacting = Some((action, REACTION_STEPS));
                state.reactions += 1;
            }
        }
        let (action, steps) = state.reacting?;
        state.reacting = (steps > 1).then_some((action, steps - 1));
        Some(action)
    }

    // Called with new senses, before the brain has taken them in.
    fn compare_with_expectation(&mut self, id: usize, brain: &Brain, senses: &[f32; STEER_SENSES]) {
        let state = &mut self.brain_states[id];
        let Some(action) = state.last_choice else {
            return;
        };
        if let Some(foresight) = &brain.foresight {
            let surprise = foresight.surprise(self.tick, &state.units, action, senses);
            state.surprises.push_back(surprise);
            if state.surprises.len() > 72 {
                state.surprises.pop_front();
            }
        }
        if let Some(diary) = &mut self.diary
            && (self.tick as usize + id).is_multiple_of(4)
        {
            diary.units.extend(&state.units);
            diary.actions.push(action);
            diary.next.push(*senses);
        }
    }

    fn choose(&mut self, id: usize, conditions: &Conditions) -> Option<Choice> {
        let brain = self.brain.clone()?;
        if brain.view() == View::Steer {
            let senses = self.surroundings(id, conditions);
            self.brain_states[id].senses = Some(senses);
            self.compare_with_expectation(id, &brain, &senses);
            let choice = brain.think(&senses, &mut self.brain_states[id].units);
            let choice = self.react(id, &brain).unwrap_or(choice);
            let number = View::Steer.choices().iter().position(|&c| c == choice);
            self.brain_states[id].last_choice = number.map(|n| n as u8);
            if self.lessons.is_none() {
                return Some(choice);
            }
            let taught = self.teacher(id);
            return Some(self.record_lesson(id, choice, taught));
        }
        let from = self.agents[id].position;
        let near = |route: Option<Route>, radius: usize| {
            route.map_or(0.0, |r| 1.0 - r.length as f32 / (radius + 1) as f32)
        };
        let food = near(self.route(from, 6, |world, i| world.food[i] >= 1.0), 6);
        let water = near(self.route(from, 9, |world, i| world.tiles[i].spring), 9);
        let agent = &self.agents[id];
        let recalled = |resource| {
            agent
                .mind
                .recalled_places(from, resource, self.tick, conditions.season_index, |i| {
                    self.tiles[i].biome
                })
                .first()
                .map_or(0.0, |&(_, score)| ((score + 20.0) / 40.0).clamp(0.0, 1.0))
        };
        let mut senses: [f32; SENSES] = [
            1.0,
            agent.hunger,
            agent.thirst,
            agent.fatigue,
            agent.health,
            conditions.daylight,
            conditions.temperature_c / 30.0,
            food,
            water,
            recalled(Resource::Food),
            recalled(Resource::Water),
            f32::from(u8::from(agent.life.food_portion)),
            f32::from(u8::from(agent.life.water_portion)),
        ];
        let mut rng = Rng::new(
            self.seed ^ (self.tick as u32).rotate_left(13) ^ (id as u32).wrapping_mul(0x9e37_79b1),
        );
        brain.view().apply(&mut senses, &mut rng);
        Some(brain.think(&senses, &mut self.brain_states[id].units))
    }

    // Ticks lived by the founders, divided by the most they could have lived.
    pub fn survival_score(&self) -> f64 {
        let lived: u64 = self
            .agents
            .iter()
            .map(|a| a.life.died_at.unwrap_or(self.tick) - a.life.born_at)
            .sum();
        lived as f64 / (self.agents.len() as u64 * self.tick).max(1) as f64
    }

    fn create(seed: u32, population: usize, experiment: Option<f32>) -> Self {
        let mut tiles = terrain::generate(seed);
        if let Some(share) = experiment {
            concentrate_food(&mut tiles, seed, share);
        }
        let land_cells = tiles.iter().filter(|tile| tile.walkable()).count();
        let meters_per_cell = (1_000_000.0 / land_cells as f32).sqrt();
        let food = tiles.iter().map(|tile| tile.food_capacity).collect();
        let food_sites = tiles
            .iter()
            .enumerate()
            .filter_map(|(i, tile)| (tile.food_capacity > 0.0).then_some(i))
            .collect();
        let spawn: Vec<_> = tiles
            .iter()
            .enumerate()
            .filter_map(|(i, tile)| {
                (matches!(tile.biome, Biome::Meadow | Biome::Forest) && tile.elevation > 0.32)
                    .then_some(i)
            })
            .collect();
        let mut rng = Rng::new(seed ^ 49321);
        let agents = (0..population)
            .map(|id| {
                let position = spawn[rng.next() as usize % spawn.len()];
                let mut founder = Agent {
                    genome: None,
                    speech: Speech::default(),
                    id,
                    name: NAMES[id].into(),
                    position,
                    hunger: 0.14 + rng.unit() * 0.37,
                    thirst: 0.18 + rng.unit() * 0.43,
                    fatigue: 0.04 + rng.unit() * 0.36,
                    health: 1.0,
                    activity: Activity::Exploring,
                    distance_m: 0.0,
                    meals: 0,
                    drinks: 0,
                    mind: Mind::new(seed, id, position),
                    life: Life::default(),
                    workshop: Workshop::default(),
                    previous: None,
                    target: position,
                    pace: 0.85 + rng.unit() * 0.30,
                };
                founder.express(Genome::founder(seed, id));
                founder
            })
            .collect();
        let mut world = Self {
            seed,
            tick: 0,
            tiles,
            land_cells,
            meters_per_cell,
            food,
            food_sites,
            agents,
            events: VecDeque::new(),
            weather: Weather::Clear,
            rng,
            society: Society::default(),
            culture: Culture {
                started_at: Some(0),
                ..Culture::default()
            },
            experiment,
            brain: None,
            brain_states: Vec::new(),
            lessons: None,
            diary: None,
            reaction: Reaction::None,
            lure: None,
            visit_marks: vec![0; AREA],
            search_id: 0,
        };
        world.log(
            "world",
            None,
            format!("{population} inhabitants arrived on the island."),
        );
        world.society.initialize(&mut world.agents, seed, 0);
        world
    }

    pub fn map(&self) -> Map<'_> {
        Map {
            seed: self.seed,
            width: WIDTH,
            meters_per_cell: self.meters_per_cell,
            land_cells: self.land_cells,
            tiles: &self.tiles,
        }
    }

    pub fn snapshot(&self) -> Snapshot<'_> {
        let population = self
            .agents
            .iter()
            .filter(|agent| agent.activity != Activity::Dead)
            .count();
        Snapshot {
            seed: self.seed,
            tick: self.tick,
            conditions: self.conditions(),
            population,
            society: self.society.view(self.tick, &self.agents, population),
            culture: self.culture.view(&self.agents),
            agents: &self.agents,
            events: &self.events,
            food: &self.food,
        }
    }

    /// Shows an agent something unusual for some ticks. Returns each tick twice: with the
    /// unusual thing, and in a copy of the world without it.
    pub fn show_oddity(&mut self, id: usize, oddity: Oddity, ticks: u64) -> serde_json::Value {
        let from = self.agents[id].position;
        // The way the agent would not have gone, so a reaction is easy to see.
        let mut next = self.clone();
        next.advance(1);
        let expected =
            (next.agents[id].position != from).then(|| direction(from, next.agents[id].position));
        let way = [2, 1, 3, 0]
            .into_iter()
            .map(|turn| (expected.unwrap_or(0) + turn) % 4)
            .find(|&way| self.step_from(from, way).is_some())
            .unwrap_or(0);
        let mut ground = vec![from];
        for _ in 0..STEER_SIGHT {
            let more: Vec<_> = ground.iter().flat_map(|&i| neighbors(i)).collect();
            ground.extend(more.into_iter().filter(|&i| self.tiles[i].walkable()));
            ground.sort_unstable();
            ground.dedup();
        }
        let before = self.food.clone();
        let mut plain = self.clone();
        let lay_food = |world: &mut Self| {
            for &i in ground.iter().filter(|&&i| i != from) {
                world.food[i] = 20.0;
            }
        };
        match oddity {
            Oddity::Feast => lay_food(self),
            Oddity::Lure => self.lure = Some((id, way, self.tick + ticks)),
            Oddity::Giant => {}
            // Both worlds get the food, but it only disappears in one.
            Oddity::Vanish => {
                lay_food(self);
                lay_food(&mut plain);
            }
        }
        let mut frames = Vec::new();
        for step in 0..ticks {
            if oddity == Oddity::Vanish && step == VANISH_AFTER {
                for &i in &ground {
                    self.food[i] = before[i].min(self.food[i]);
                }
            }
            self.advance(1);
            plain.advance(1);
            frames.push(serde_json::json!({ "with": self.live(id), "without": plain.live(id) }));
        }
        self.lure = None;
        serde_json::json!({ "from": from, "way": way, "frames": frames })
    }

    fn surprised(&self, id: usize) -> bool {
        let limit = self.brain.as_ref().and_then(|b| b.foresight.as_ref());
        let last = self.brain_states.get(id).and_then(|s| s.surprises.back());
        limit
            .zip(last)
            .is_some_and(|(f, s)| s.tick == self.tick && s.amount > f.limit)
    }

    /// Everything the live brain page shows, with the brain of one agent.
    pub fn live(&self, id: usize) -> serde_json::Value {
        let agents: Vec<_> = self
            .agents
            .iter()
            .map(|a| {
                serde_json::json!({
                    "id": a.id, "name": a.name, "position": a.position, "activity": a.activity,
                    "hunger": a.hunger, "thirst": a.thirst, "fatigue": a.fatigue,
                    "health": a.health, "meals": a.meals, "drinks": a.drinks,
                    "died_at": a.life.died_at, "surprised": self.surprised(a.id),
                })
            })
            .collect();
        let food: Vec<_> = (0..AREA).filter(|&i| self.food[i] >= 1.0).collect();
        let brain = self.brain.as_ref().zip(self.brain_states.get(id));
        let brain = brain.map(|(brain, state)| {
            let scores = (!state.units.is_empty()).then(|| brain.scores(&state.units));
            serde_json::json!({
                "agent": id, "units": state.units, "scores": scores,
                "senses": state.senses.map(|s| s.to_vec()),
                "surprises": state.surprises,
                "action": state.last_choice,
                "reactions": state.reactions,
                "surprise_limit": brain.foresight.as_ref().map(|f| f.limit),
            })
        });
        serde_json::json!({
            "seed": self.seed, "tick": self.tick, "conditions": self.conditions(),
            "reaction": self.reaction, "survival": self.survival_score(), "agents": agents, "food": food, "brain": brain,
        })
    }

    pub fn society(&self) -> &Society {
        &self.society
    }

    pub fn restore_terrain(&mut self) -> Result<(), &'static str> {
        if self.food.len() != AREA
            || self.agents.len() < 20
            || self
                .agents
                .iter()
                .enumerate()
                .any(|(id, a)| a.id != id || a.position >= AREA || !a.mind.valid())
        {
            return Err("Invalid checkpoint dimensions");
        }
        if self.society.founders == 0 && self.agents.len() <= 50 {
            self.society
                .initialize(&mut self.agents, self.seed, self.tick);
        }
        let count = self.agents.len();
        self.culture.started_at.get_or_insert(self.tick);
        if self.agents.iter().any(|a| !a.workshop.valid(a.id, count)) {
            return Err("Invalid checkpoint workshop");
        }
        if !self.society.valid(count)
            || self.agents.iter().any(|a| {
                a.life
                    .parents
                    .is_some_and(|p| p.iter().any(|&id| id >= a.id))
                    || [a.life.household, a.life.natal_family]
                        .into_iter()
                        .flatten()
                        .any(|id| id >= self.society.families.len())
                    || a.life.born_at > self.tick
            })
        {
            return Err("Invalid checkpoint families");
        }
        for a in &mut self.agents {
            if a.genome.is_none() {
                let p = a.mind.personality;
                a.genome = Some(Genome {
                    pairs: [
                        [p.curiosity; 2],
                        [p.caution; 2],
                        [p.patience; 2],
                        [0.5; 2],
                        [0.5; 2],
                    ],
                    mutations: 0,
                });
            }
        }
        self.tiles = terrain::generate(self.seed);
        if let Some(share) = self.experiment {
            if !(share > 0.0 && share <= 1.0) {
                return Err("Invalid checkpoint food share");
            }
            concentrate_food(&mut self.tiles, self.seed, share);
        }
        self.food_sites = self
            .tiles
            .iter()
            .enumerate()
            .filter_map(|(i, tile)| (tile.food_capacity > 0.0).then_some(i))
            .collect();
        self.visit_marks = vec![0; AREA];
        Ok(())
    }

    pub fn say(&mut self, id: usize, word: &str) -> bool {
        if self.experiment.is_some() {
            return false;
        }
        let Some(a) = self.agents.get_mut(id) else {
            return false;
        };
        if a.activity == Activity::Dead
            || word.is_empty()
            || word.len() > 16
            || !word.bytes().all(|b| b.is_ascii_lowercase())
        {
            return false;
        }
        let s = &mut a.speech;
        s.reply = match (0..3).find(|&i| s.words[i] == word && s.evidence[i] >= 2) {
            Some(0) => format!(
                "{word} - {}.",
                if a.hunger > 0.5 {
                    "I need food"
                } else {
                    "I have eaten enough"
                }
            ),
            Some(1) => format!(
                "{word} - {}.",
                if a.thirst > 0.5 {
                    "I need water"
                } else {
                    "I am not thirsty"
                }
            ),
            Some(_) => format!("{word} - I know {} designs.", a.workshop.recipes.len()),
            None => format!("{word} - No recognition."),
        };
        true
    }
    pub fn season_index(&self) -> usize {
        self.conditions().season_index
    }

    fn conditions(&self) -> Conditions {
        let elapsed = self.tick + START_TICK;
        let day = elapsed / TICKS_PER_DAY;
        let minute = elapsed % TICKS_PER_DAY * MINUTES_PER_TICK;
        let season = (day / DAYS_PER_SEASON % 4) as usize;
        let sun_hours = [12.0, 15.0, 11.0, 8.0][season];
        let hour = minute as f32 / 60.0;
        let sunrise = 12.0 - sun_hours * 0.5;
        let daylight = if (sunrise..sunrise + sun_hours).contains(&hour) {
            ((hour - sunrise) / sun_hours * std::f32::consts::PI).sin()
        } else {
            0.0
        };
        let cloud_cooling = match self.weather {
            Weather::Clear => 0.0,
            Weather::Overcast => 2.0,
            Weather::Rain => 4.0,
            Weather::Storm => 6.0,
        };
        Conditions {
            day: day + 1,
            minute,
            season: ["Spring", "Summer", "Autumn", "Winter"][season],
            daylight,
            temperature_c: [10.0, 19.0, 8.0, 1.0][season] + daylight * 9.0 - cloud_cooling,
            weather: self.weather,
            season_index: season,
        }
    }

    fn log(&mut self, kind: &'static str, agent_id: Option<usize>, message: String) {
        self.events.push_front(Event {
            tick: self.tick,
            kind: kind.into(),
            agent_id,
            message,
        });
        self.events.truncate(EVENT_LIMIT);
    }

    pub fn advance(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.tick += 1;
            self.step();
        }
    }

    fn step(&mut self) {
        if self.tick.is_multiple_of(36) {
            let conditions = self.conditions();
            let roll = self.rng.unit();
            let wet = match conditions.season {
                "Summer" => 0.22,
                "Autumn" => 0.45,
                _ => 0.34,
            };
            let persistence = if matches!(self.weather, Weather::Rain | Weather::Storm) {
                0.18
            } else {
                0.0
            };
            let weather = match roll {
                n if n < 0.045 + persistence * 0.2 => Weather::Storm,
                n if n < wet + persistence => Weather::Rain,
                n if n < wet + persistence + 0.25 => Weather::Overcast,
                _ => Weather::Clear,
            };
            if weather != self.weather {
                self.weather = weather;
                self.log(
                    "weather",
                    None,
                    format!(
                        "Weather changed to {}.",
                        format!("{weather:?}").to_lowercase()
                    ),
                );
            }
        }
        let conditions = self.conditions();
        if (self.tick + START_TICK).is_multiple_of(TICKS_PER_DAY * DAYS_PER_SEASON) {
            self.log("world", None, format!("{} began.", conditions.season));
        }
        let seasonal_growth = match conditions.season {
            "Winter" => 0.18,
            "Autumn" => 0.65,
            _ => 1.0,
        };
        let rainfall = if matches!(conditions.weather, Weather::Rain | Weather::Storm) {
            1.35
        } else {
            1.0
        };
        for &index in &self.food_sites {
            let capacity = self.tiles[index].food_capacity;
            self.food[index] =
                (self.food[index] + capacity * 0.002 * seasonal_growth * rainfall).min(capacity);
        }
        let count = self.agents.len();
        let offset = (self.tick % count as u64) as usize;
        for i in 0..count {
            self.update_agent((i + offset) % count, &conditions);
        }
        if self.experiment.is_none() && self.tick.is_multiple_of(6) {
            self.society
                .step(self.tick, self.seed, &mut self.agents, &mut self.culture);
        }
    }

    fn update_agent(&mut self, id: usize, conditions: &Conditions) {
        let agent = &mut self.agents[id];
        if agent.activity == Activity::Dead {
            return;
        }
        let age = agent.life.age(self.tick);
        if self.experiment.is_none() && age >= agent.life.lifespan {
            self.end_life(id, true);
            return;
        }
        if agent.life.parents.is_some()
            && self.tick - agent.life.born_at == ADULT_AGE * TICKS_PER_AGE_YEAR
        {
            self.society.came_of_age(self.tick, agent);
        }
        agent.mind.frustration *= 0.992;
        let resting = agent.activity == Activity::Resting;
        let genes = agent.genome.as_ref().unwrap();
        let metabolism =
            (1.15 - 0.30 * genes.value(3)) * agent.pace * if age < 8 { 0.74 } else { 1.0 };
        agent.hunger = (agent.hunger + 0.0063 * metabolism).min(1.0);
        agent.thirst = (agent.thirst
            + (0.0084 + conditions.temperature_c.max(0.0) * 0.00015) * metabolism)
            .min(1.0);
        let fatigue_change = if resting && agent.fatigue > 0.03 {
            -0.018 * (1.0 + agent.workshop.use_tool(Task::Rest))
        } else if resting {
            -0.018
        } else {
            0.0068 * agent.pace * (1.15 - 0.30 * genes.value(4))
        };
        agent.fatigue = (agent.fatigue + fatigue_change).clamp(0.0, 1.0);
        let mut deprivation =
            (agent.hunger - 0.84).max(0.0) * 0.057 + (agent.thirst - 0.82).max(0.0) * 0.11;
        if self.experiment.is_some() {
            // Without a cost for exhaustion, never resting would be a free advantage.
            deprivation += (agent.fatigue - 0.90).max(0.0) * 0.06;
        }
        agent.health = (agent.health - deprivation + if deprivation == 0.0 { 0.004 } else { 0.0 })
            .clamp(0.0, 1.0);
        if agent.health == 0.0 {
            self.end_life(id, false);
            return;
        }
        let position = agent.position;
        let decision = agent.mind.decision;
        let arrived = decision.destination == Some(position);
        let observed = |resource, success| Observation {
            tick: self.tick,
            position,
            resource,
            biome: self.tiles[position].biome,
            season: conditions.season_index,
            success,
            from_recall: arrived
                && matches!(
                    (decision.intent, resource),
                    (Intent::RecallFood, Resource::Food) | (Intent::RecallWater, Resource::Water)
                ),
        };
        if decision.destination == Some(position)
            && matches!(decision.intent, Intent::RecallFood | Intent::NearbyFood)
            && self.food[position] < 1.0
        {
            agent.mind.observe(observed(Resource::Food, false));
            agent.mind.decide(self.tick, Intent::LookForFood, None);
        }
        if self.tiles[position].spring && agent.thirst > 0.37 {
            agent.thirst = 0.04;
            agent.drinks += 1;
            if age >= ADULT_AGE && !agent.life.water_portion {
                agent.life.water_portion = true;
                agent.life.water_bonus = 0.50 * agent.workshop.use_tool(Task::Water);
            }
            agent.activity = Activity::Drinking;
            agent.mind.observe(observed(Resource::Water, true));
            agent.mind.decide(self.tick, Intent::Drink, None);
            let message = format!("{} drank at a freshwater spring.", agent.name);
            self.log("water", Some(id), message);
            return;
        }
        if self.food[position] >= 1.0 && agent.hunger > 0.42 {
            self.food[position] -= 1.0;
            if age >= ADULT_AGE && !agent.life.food_portion && self.food[position] >= 2.0 {
                self.food[position] -= 1.0;
                agent.life.food_portion = true;
            }
            agent.hunger =
                (agent.hunger - 0.55 * (1.0 + agent.workshop.use_tool(Task::Food))).max(0.04);
            agent.meals += 1;
            agent.activity = Activity::Eating;
            agent.mind.observe(observed(Resource::Food, true));
            agent.mind.decide(self.tick, Intent::Eat, None);
            let message = format!("{} foraged for food.", agent.name);
            self.log("food", Some(id), message);
            return;
        }
        if agent.life.water_portion && agent.thirst > 0.72 {
            agent.life.water_portion = false;
            agent.thirst =
                (agent.thirst - 0.50 - std::mem::take(&mut agent.life.water_bonus)).max(0.04);
            agent.drinks += 1;
            agent.activity = Activity::Drinking;
            agent.mind.decide(self.tick, Intent::Drink, None);
            return;
        }
        if agent.life.food_portion && agent.hunger > 0.73 {
            agent.life.food_portion = false;
            agent.hunger = (agent.hunger - 0.48).max(0.04);
            agent.meals += 1;
            agent.activity = Activity::Eating;
            agent.mind.decide(self.tick, Intent::Eat, None);
            return;
        }
        let choice = self.choose(id, conditions);
        let agent = &mut self.agents[id];
        let urgent = agent.thirst > 0.74 || agent.hunger > 0.78;
        let rest_threshold = (if conditions.daylight < 0.10 {
            0.43
        } else {
            0.76
        }) - if !(5..63).contains(&age) { 0.08 } else { 0.0 };
        let rest = match choice {
            Some(choice) => choice == Choice::Rest,
            None => {
                !urgent && (agent.fatigue > rest_threshold || (resting && agent.fatigue > 0.14))
            }
        };
        if rest {
            agent.activity = Activity::Resting;
            if !resting && agent.fatigue > 0.60 {
                agent
                    .mind
                    .remember(self.tick, position, EpisodeKind::Rested, false, None);
            }
            agent.mind.decide(self.tick, Intent::Rest, None);
            return;
        }

        if let Some(Choice::Move(way)) = choice {
            agent.activity = Activity::Exploring;
            agent.mind.decide(self.tick, Intent::ExploreNew, None);
            // Walking into the sea or the edge of the map leaves the agent where it was.
            if let Some(next) = self.step_from(position, way) {
                let agent = &mut self.agents[id];
                agent.previous = Some(position);
                agent.position = next;
                agent.distance_m += self.meters_per_cell;
                self.brain_states[id].moved = Some(way);
            }
            return;
        }

        let caution = agent.mind.personality.caution;
        let water_threshold = 0.60 - 0.14 * caution;
        let food_threshold = 0.64 - 0.14 * caution;
        let need = if let Some(choice) = choice {
            match choice {
                Choice::Food => Some(Resource::Food),
                Choice::Water => Some(Resource::Water),
                Choice::Rest | Choice::Explore | Choice::Move(_) => None,
            }
        } else if agent.thirst > water_threshold
            && (agent.thirst + 0.09 >= agent.hunger || agent.hunger <= food_threshold)
        {
            Some(Resource::Water)
        } else if agent.hunger > food_threshold {
            Some(Resource::Food)
        } else {
            None
        };
        if self.experiment.is_none()
            && need.is_none()
            && age >= 8
            && agent.health > 0.62
            && agent.fatigue < 0.60
            && conditions.daylight > 0.16
        {
            let mut random = Rng::new(
                self.seed
                    ^ (self.tick as u32).rotate_left(9)
                    ^ ((self.tick >> 32) as u32)
                    ^ (id as u32).wrapping_mul(0x9e3779b9),
            );
            if let Some(work) = agent.workshop.work(
                self.tick,
                agent.mind.curiosity(),
                &self.tiles[position],
                &mut random,
            ) {
                let crafting = matches!(work, Work::Crafted(_));
                agent.activity = if crafting {
                    Activity::Crafting
                } else {
                    Activity::Experimenting
                };
                agent.mind.decide(
                    self.tick,
                    if crafting {
                        Intent::Craft
                    } else {
                        Intent::Experiment
                    },
                    Some(position),
                );
                self.culture.record_work(self.tick, agent, work);
                return;
            }
        }
        let previous = agent.previous;
        let (mut activity, search) = match need {
            Some(Resource::Water) => (Activity::SeekingWater, Intent::LookForWater),
            Some(Resource::Food) => (Activity::SeekingFood, Intent::LookForFood),
            None => (Activity::Exploring, Intent::ExploreNew),
        };

        let goal = need.and_then(|resource| {
            self.resource_route(id, position, resource, conditions.season_index)
        });
        let (route, intent) = match goal {
            Some((route, intent)) => (Some(route), intent),
            None if need.is_none()
                && let Some((destination, intent)) =
                    self.family_destination(id, age, conditions) =>
            {
                if destination == position {
                    let agent = &mut self.agents[id];
                    agent.activity = Activity::Resting;
                    agent.mind.decide(self.tick, Intent::Rest, None);
                    return;
                }
                activity = if intent == Intent::GoHome {
                    Activity::ReturningHome
                } else {
                    Activity::FollowingFamily
                };
                let route = self.route(position, 34, |_, i| i == destination);
                (route, intent)
            }
            None => {
                let route = self.explore(id, position);
                let intent = match (need, route) {
                    (None, Some(route)) if !self.agents[id].mind.unfamiliar(route.destination) => {
                        Intent::ExploreFamiliar
                    }
                    _ => search,
                };
                (route, intent)
            }
        };
        let next = route.map(|route| route.next).or_else(|| {
            neighbors(position)
                .filter(|&i| self.tiles[i].walkable())
                .min_by_key(|&i| Some(i) == previous)
        });
        let agent = &mut self.agents[id];
        agent.activity = activity;
        agent
            .mind
            .decide(self.tick, intent, route.map(|route| route.destination));
        if let Some(next) = next {
            agent.previous = Some(position);
            agent.position = next;
            agent.distance_m += self.meters_per_cell;
            agent.mind.enter(next);
        }
    }

    fn end_life(&mut self, id: usize, old_age: bool) {
        let agent = &mut self.agents[id];
        let age = agent.life.age(self.tick);
        agent.life.died_at = Some(self.tick);
        agent.activity = Activity::Dead;
        agent.health = 0.0;
        agent.mind.decide(self.tick, Intent::Dead, None);
        let message = if old_age {
            format!("{} died of old age at {age}.", agent.name)
        } else {
            format!("{} died after prolonged deprivation.", agent.name)
        };
        self.society.death(self.tick, agent, message.clone());
        self.log("death", Some(id), message);
    }

    fn family_destination(
        &self,
        id: usize,
        age: u64,
        conditions: &Conditions,
    ) -> Option<(usize, Intent)> {
        let agent = &self.agents[id];
        let from = agent.position;
        if age < 10
            && let Some(parents) = agent.life.parents
        {
            let parent = parents
                .into_iter()
                .map(|id| &self.agents[id])
                .filter(|parent| {
                    parent.activity != Activity::Dead && distance(from, parent.position) <= 15
                })
                .min_by_key(|parent| distance(from, parent.position));
            if let Some(parent) = parent {
                let destination = if distance(from, parent.position) <= 1 {
                    from
                } else {
                    parent.position
                };
                return Some((destination, Intent::FollowParent));
            }
        }
        let dusk = conditions.daylight < 0.24 && conditions.minute >= 16 * 60;
        let household = agent
            .life
            .household
            .or(agent.life.natal_family.filter(|_| age < ADULT_AGE));
        let home = self
            .society
            .families
            .get(household?)
            .map(|family| family.home)?;
        (dusk && distance(from, home) <= 27).then_some((home, Intent::GoHome))
    }

    fn resource_route(
        &mut self,
        id: usize,
        from: usize,
        resource: Resource,
        season: usize,
    ) -> Option<(Route, Intent)> {
        let (nearby, recall) = match resource {
            Resource::Food => (Intent::NearbyFood, Intent::RecallFood),
            Resource::Water => (Intent::NearbyWater, Intent::RecallWater),
        };
        let local = match resource {
            Resource::Food => self.route(from, 6, |world, i| world.food[i] >= 1.0),
            Resource::Water => self.route(from, 9, |world, i| world.tiles[i].spring),
        };
        let mut best = local.map(|route| (route, nearby));
        let mut best_score = local.map_or(f32::NEG_INFINITY, |route| 10.0 - route.length as f32);
        let mind = &self.agents[id].mind;
        let prior_decision = mind.decision;
        let candidates =
            mind.recalled_places(from, resource, self.tick, season, |i| self.tiles[i].biome);
        for (destination, score) in candidates {
            let continuity = if prior_decision.intent == recall
                && prior_decision.destination == Some(destination)
            {
                1.4
            } else {
                0.0
            };
            if score + continuity <= best_score {
                continue;
            }
            if let Some(route) = self.route(from, 36, |_, i| i == destination) {
                let score =
                    score + continuity - (route.length - distance(from, destination)) as f32;
                if score > best_score {
                    best_score = score;
                    best = Some((route, recall));
                }
            }
        }
        best
    }

    fn explore(&mut self, id: usize, from: usize) -> Option<Route> {
        let target = self.agents[id].target;
        if from != target
            && let Some(route) = self.route(from, 9, |_, i| i == target)
        {
            return Some(route);
        }
        let (x, y) = terrain::xy(from);
        let mut options = Vec::new();
        for row in y.saturating_sub(7)..=(y + 7).min(WIDTH - 1) {
            for col in x.saturating_sub(7)..=(x + 7).min(WIDTH - 1) {
                let i = row * WIDTH + col;
                if self.tiles[i].walkable() && (4..=7).contains(&distance(i, from)) {
                    let score = self.agents[id].mind.exploration_score(i) + self.rng.unit() * 0.62;
                    options.push((i, score));
                }
            }
        }
        options.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (target, _) in options {
            if let Some(route) = self.route(from, 9, |_, i| i == target) {
                self.agents[id].target = target;
                return Some(route);
            }
        }
        None
    }

    fn route(
        &mut self,
        from: usize,
        radius: usize,
        matches: impl Fn(&Self, usize) -> bool,
    ) -> Option<Route> {
        self.search_id = self.search_id.wrapping_add(1);
        if self.search_id == 0 {
            self.visit_marks.fill(0);
            self.search_id = 1;
        }
        let mut queue = VecDeque::new();
        self.visit_marks[from] = self.search_id;
        queue.push_back((from, from, 0));
        while let Some((index, first, depth)) = queue.pop_front() {
            if depth > 0 && matches(self, index) {
                return Some(Route {
                    next: first,
                    destination: index,
                    length: depth,
                });
            }
            if depth == radius {
                continue;
            }
            for next in neighbors(index) {
                if self.tiles[next].walkable() && self.visit_marks[next] != self.search_id {
                    self.visit_marks[next] = self.search_id;
                    queue.push_back((next, if depth == 0 { next } else { first }, depth + 1));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brain_replaces_the_rules_and_exhaustion_has_a_cost() {
        // With blank output weights a brain always picks its first choice, food.
        let blank = Arc::new(Brain::random(10, 0.3, 0.9, 1, View::Full));
        let act = |mut world: World, brain: Option<Arc<Brain>>, fatigue: f32| {
            world.set_brain(brain);
            let agent = &mut world.agents[0];
            (agent.hunger, agent.thirst, agent.fatigue) = (0.1, 0.1, fatigue);
            let conditions = world.conditions();
            world.update_agent(0, &conditions);
            (world.agents[0].activity, world.agents[0].health)
        };
        let test = || World::new_experiment(7, 20, 1.0);
        assert_eq!(act(test(), None, 0.8).0, Activity::Resting);
        assert_eq!(act(test(), Some(blank), 0.8).0, Activity::SeekingFood);
        assert!(act(test(), None, 1.0).1 < 1.0);
        assert_eq!(act(World::new(7, 20), None, 1.0).1, 1.0);
    }

    #[test]
    fn a_steering_brain_moves_itself_and_gets_no_remembered_places() {
        let mut world = World::new_experiment(7, 20, 0.006);
        // With blank output weights a brain always picks its first choice, a step to +x.
        world.set_brain(Some(Arc::new(Brain::random(10, 0.3, 0.9, 1, View::Steer))));
        let conditions = world.conditions();
        let clear = |world: &World, i: usize| {
            world.tiles[i].walkable() && !world.tiles[i].spring && world.food[i] < 1.0
        };
        let from = (0..world.tiles.len() - 1)
            .find(|&i| clear(&world, i) && clear(&world, i + 1) && i % terrain::WIDTH < 60)
            .unwrap();
        world.agents[0].position = from;
        let before = world.surroundings(0, &conditions);
        assert_eq!(before[23..], [0.0; 4]);
        for (resource, position) in [(Resource::Food, from + 1), (Resource::Water, from + 1)] {
            world.agents[0].mind.observe(Observation {
                tick: 0,
                position,
                resource,
                biome: world.tiles[position].biome,
                season: conditions.season_index,
                success: true,
                from_recall: false,
            });
        }
        assert_eq!(world.surroundings(0, &conditions), before);

        world.update_agent(0, &conditions);
        assert_eq!(world.agents[0].position, from + 1);
        assert_eq!(
            world.surroundings(0, &conditions)[23..],
            [1.0, 0.0, 0.0, 0.0]
        );

        // The sea blocks a step, and the brain can sense that.
        let shore = (0..world.tiles.len())
            .find(|&i| clear(&world, i) && world.step_from(i, 0).is_none())
            .unwrap();
        world.agents[0].position = shore;
        assert_eq!(world.surroundings(0, &conditions)[19], 1.0);
        world.update_agent(0, &conditions);
        assert_eq!(world.agents[0].position, shore);
        assert_eq!(world.surroundings(0, &conditions)[23..], [0.0; 4]);

        // Visible food is sensed in the direction it lies.
        world.agents[0].position = from;
        world.food[from + 1] = 5.0;
        let food = &world.surroundings(0, &conditions)[11..15];
        assert!((food[0] - 0.75).abs() < 1e-6 && food[1..] == [0.0; 3]);
    }

    #[test]
    fn unusual_things_reach_the_brain_only_through_its_senses() {
        let brain = Brain::random(30, 0.3, 0.9, 1, View::Steer);
        let brain = Arc::new(crate::train::untrained(&brain, 1));
        let first = |oddity| {
            let mut world = World::new_experiment(7, 20, 0.006);
            world.set_brain(Some(brain.clone()));
            world.advance(3);
            let shown = world.show_oddity(0, oddity, 4);
            assert_eq!(world.tick, 7);
            assert!(world.lure.is_none());
            shown["frames"].clone()
        };
        // Nothing senses the giant, so nothing at all changes.
        for frame in first(Oddity::Giant).as_array().unwrap() {
            assert_eq!(frame["with"], frame["without"]);
        }
        for oddity in [Oddity::Feast, Oddity::Lure] {
            let frame = &first(oddity)[0];
            assert_ne!(
                frame["with"]["brain"]["units"],
                frame["without"]["brain"]["units"]
            );
            assert_eq!(frame["with"]["tick"], frame["without"]["tick"]);
        }
    }

    #[test]
    fn reactions_follow_surprise_and_fade_when_it_repeats() {
        let brain = Brain::random(30, 0.3, 0.9, 1, View::Steer);
        let mut brain = crate::train::untrained(&brain, 1);
        let mut world = World::new_experiment(7, 20, 0.006);
        world.set_brain(Some(Arc::new(brain.clone())));
        world.diary = Some(Diary::default());
        world.advance(200);
        let diary = world.diary.take().unwrap();
        brain.foresight = Some(crate::foresight::Foresight::learn(&diary, &diary));
        let limit = brain.foresight.as_ref().unwrap().limit;
        let react = |reaction, sense, amount, times: u64| {
            let mut world = World::new_experiment(7, 20, 0.006);
            world.set_brain(Some(Arc::new(brain.clone())));
            world.reaction = reaction;
            let mut actions = Vec::new();
            for tick in 0..times {
                world.tick = tick;
                world.brain_states[0].surprises.push_back(Surprise {
                    tick,
                    amount: amount * limit,
                    sense,
                    expected: 0.0,
                    sensed: 0.7,
                });
                actions.push(world.react(0, &brain));
            }
            (actions, world.brain_states[0].reactions)
        };
        // Sense 12 is food towards +y, sense 19 is blocked ground.
        let one = |reaction, sense, amount| react(reaction, sense, amount, 1).0[0];
        assert_eq!(one(Reaction::Approach, 12, 2.0), Some(Choice::Move(1)));
        assert_eq!(one(Reaction::Avoid, 12, 2.0), Some(Choice::Move(3)));
        assert_eq!(one(Reaction::Freeze, 19, 2.0), Some(Choice::Rest));
        assert_eq!(one(Reaction::Approach, 19, 2.0), None);
        assert_eq!(one(Reaction::Approach, 12, 0.9), None);
        assert_eq!(one(Reaction::None, 12, 9.0), None);
        // The same surprise again and again soon stops causing a reaction.
        let (actions, reactions) = react(Reaction::Freeze, 12, 2.0, 12);
        assert_eq!(reactions, 2);
        assert_eq!(actions[11], None);
    }

    #[test]
    fn surprise_only_watches() {
        let brain = Brain::random(30, 0.3, 0.9, 1, View::Steer);
        let brain = crate::train::untrained(&brain, 1);
        let live = |brain: &Brain, diary: bool| {
            let mut world = World::new_experiment(7, 20, 0.006);
            world.set_brain(Some(Arc::new(brain.clone())));
            world.diary = diary.then(Diary::default);
            world.advance(300);
            world
        };
        let first = live(&brain, true);
        let diary = first.diary.as_ref().unwrap();
        assert!(diary.actions.len() > 200);
        let mut watching = brain;
        watching.foresight = Some(crate::foresight::Foresight::learn(diary, diary));
        assert!(watching.valid());
        let second = live(&watching, false);
        assert!(second.brain_states.iter().any(|s| !s.surprises.is_empty()));
        assert!(serde_json::to_vec(&first).unwrap() == serde_json::to_vec(&second).unwrap());
    }

    #[test]
    fn experiment_isolates_survival_and_repeats_exactly() {
        let run = || {
            let mut world = World::new_experiment(7, 20, 0.05);
            world.advance(2016);
            world
        };
        let mut world = run();
        assert!(serde_json::to_vec(&world).unwrap() == serde_json::to_vec(&run()).unwrap());
        assert_eq!(world.agents.len(), 20);
        assert!(world.society.families.is_empty());
        assert!(world.agents.iter().all(|a| {
            a.workshop.recipes.is_empty()
                && a.life.gifts_given == 0
                && a.life.lessons_given == 0
                && a.speech.words.iter().all(String::is_empty)
        }));
        assert!((0.0..=1.0).contains(&world.survival_score()));
        assert!(!world.say(0, "ka"));

        // A saved experiment keeps its food sites and its future.
        let mut loaded: World =
            serde_json::from_slice(&serde_json::to_vec(&world).unwrap()).unwrap();
        loaded.restore_terrain().unwrap();
        assert_eq!(loaded.food_sites, world.food_sites);
        world.advance(300);
        loaded.advance(300);
        assert!(serde_json::to_vec(&world).unwrap() == serde_json::to_vec(&loaded).unwrap());
    }

    #[test]
    fn survival_score_counts_only_ticks_lived_and_old_age_is_off() {
        let mut world = World::new_experiment(7, 20, 1.0);
        for agent in &mut world.agents {
            agent.life.starting_age = agent.life.lifespan;
        }
        world.tick = 100;
        assert_eq!(world.survival_score(), 1.0);
        world.advance(1);
        assert!(world.agents.iter().all(|a| a.activity != Activity::Dead));
        world.tick = 100;
        for agent in &mut world.agents[..10] {
            agent.life.died_at = Some(50);
        }
        assert_eq!(world.survival_score(), 0.75);
    }

    #[test]
    fn fewer_food_sites_are_a_subset_and_keep_total_food() {
        let sites = |share| World::new_experiment(3, 20, share).food_sites;
        let (few, many, all) = (sites(0.1), sites(0.5), sites(1.0));
        assert!(few.iter().all(|i| many.contains(i)));
        assert_eq!(all, World::new(3, 20).food_sites);
        let share = many.len() as f32 / all.len() as f32;
        assert!((0.4..0.6).contains(&share), "{share}");
        let total = |world: World| world.food.iter().sum::<f32>();
        let ratio = total(World::new_experiment(3, 20, 0.5)) / total(World::new(3, 20));
        assert!((0.8..1.2).contains(&ratio), "{ratio}");
    }

    #[test]
    fn households_raise_children_and_pass_on_resources_and_knowledge() {
        let mut world = World::new(42, 20);
        assert!(
            world
                .agents
                .iter()
                .all(|a| a.speech.words.iter().all(String::is_empty))
        );
        let spring = world.tiles.iter().position(|tile| tile.spring).unwrap();
        let founder_ages = world.agents[..2]
            .iter()
            .map(|agent| agent.life.age(0))
            .collect::<Vec<_>>();
        for agent in &mut world.agents[2..] {
            agent.activity = Activity::Dead;
        }
        for agent in &mut world.agents[..2] {
            agent.position = spring;
        }
        world.agents[0].mind.observe(Observation {
            tick: 0,
            position: spring,
            resource: Resource::Water,
            biome: world.tiles[spring].biome,
            season: 0,
            success: true,
            from_recall: false,
        });
        for tick in (6..=48).step_by(6) {
            world
                .society
                .step(tick, world.seed, &mut world.agents, &mut world.culture);
        }
        assert_eq!(world.society.families.len(), 1);
        assert_eq!(world.agents[1].mind.places[0].learned_from, Some(0));

        let word = world.agents[0].speech.words[1].clone();
        assert!(!word.is_empty());
        assert!(world.say(1, &word));
        assert!(!world.agents[1].speech.reply.contains("No recognition"));
        world.tick = world.society.families[0].next_birth;
        world.society.step(
            world.tick,
            world.seed,
            &mut world.agents,
            &mut world.culture,
        );
        let child_id = 20;
        assert!(
            world.agents[child_id]
                .speech
                .words
                .iter()
                .all(String::is_empty)
        );
        assert!(world.agents[child_id].genome.is_some());
        assert_eq!(world.agents[child_id].life.parents, Some([0, 1]));
        assert_eq!(world.agents[child_id].life.generation, 1);
        assert_eq!(world.agents[child_id].life.age(world.tick), 0);
        assert_eq!(
            world.agents[child_id]
                .life
                .age(world.tick + TICKS_PER_AGE_YEAR),
            1
        );
        world.agents[0].life.water_portion = true;
        world.agents[child_id].thirst = 0.65;
        world.society.step(
            world.tick + 6,
            world.seed,
            &mut world.agents,
            &mut world.culture,
        );
        assert!(world.agents[child_id].mind.places.is_empty());
        world.society.step(
            world.tick + 12,
            world.seed,
            &mut world.agents,
            &mut world.culture,
        );
        let child = &world.agents[child_id];
        assert_eq!(child.life.gifts_received, 1);
        assert!(child.thirst < 0.20);
        assert_eq!(child.mind.places[0].position, spring);
        assert!(child.mind.places[0].learned_from.is_some());
        assert_eq!(child.mind.places[0].successes, 0);
        assert!(world.snapshot().society.family_lessons > 0);

        world.agents[0].life.lifespan = founder_ages[0] + 3;
        world.tick = 3 * TICKS_PER_AGE_YEAR;
        world.advance(1);
        assert_eq!(world.agents[0].activity, Activity::Dead);
        assert_eq!(world.agents[0].life.died_at, Some(world.tick));
        assert_eq!(
            world.agents[0].life.age(world.tick + TICKS_PER_AGE_YEAR),
            founder_ages[0] + 3
        );
    }
}
