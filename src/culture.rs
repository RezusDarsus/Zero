use crate::sim::{Activity, Agent};
use crate::terrain::{Biome, Rng, Tile};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const TRIALS_PER_DESIGN: u8 = 3;
const MIN_GAIN: f32 = 0.09;
const TOOL_LIFE: u8 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Food,
    Water,
    Rest,
}

impl Task {
    const ALL: [Self; 3] = [Self::Food, Self::Water, Self::Rest];

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Material {
    Wood,
    Stone,
    Fiber,
    Clay,
}

impl Material {
    const ALL: [Self; 4] = [Self::Wood, Self::Stone, Self::Fiber, Self::Clay];

    fn available(self, tile: &Tile) -> bool {
        match self {
            Self::Wood => tile.timber,
            Self::Stone => tile.stone,
            Self::Fiber => matches!(tile.biome, Biome::Meadow | Biome::Forest),
            Self::Clay => tile.biome == Biome::Beach,
        }
    }

    fn properties(self) -> [f32; 3] {
        match self {
            Self::Wood => [0.76, 0.55, 0.38],
            Self::Stone => [1.0, 0.17, 0.05],
            Self::Fiber => [0.22, 0.13, 0.96],
            Self::Clay => [0.50, 0.88, 0.23],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Form {
    Surface,
    Cup,
    Mesh,
    Mat,
}

impl Form {
    const ALL: [Self; 4] = [Self::Surface, Self::Cup, Self::Mesh, Self::Mat];

    fn fit(self) -> [f32; 3] {
        match self {
            Self::Surface => [1.0, 0.14, 0.14],
            Self::Cup => [0.45, 1.0, 0.05],
            Self::Mesh => [0.56, 0.05, 0.69],
            Self::Mat => [0.26, 0.04, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Design {
    pub task: Task,
    pub material: Material,
    pub form: Form,
}

impl Design {
    fn gain(self) -> f32 {
        let i = self.task.index();
        self.material.properties()[i] * self.form.fit()[i] * 0.50 - 0.11
    }

    fn variant_of(self, known: Self) -> bool {
        self.task == known.task && ((self.material == known.material) ^ (self.form == known.form))
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Recipe {
    pub design: Design,
    pub measured_gain: f32,
    pub learned_at: u64,
    pub learned_from: Option<usize>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Trial {
    pub design: Design,
    pub samples: u8,
    pub mean_gain: f32,
    pub last_gain: f32,
    pub last_tick: u64,
    pub based_on: Option<Design>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Tool {
    pub design: Design,
    pub uses_left: u8,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Workshop {
    pub recipes: Vec<Recipe>,
    pub trials: Vec<Trial>,
    pub tools: [Option<Tool>; 3],
    pub tools_made: u64,
    pub tool_uses: u64,
    next_work: u64,
}

pub enum Work {
    Tested(Trial),
    Validated {
        trial: Trial,
        refines: Option<Design>,
    },
    Crafted(Design),
}

impl Workshop {
    pub fn use_tool(&mut self, task: Task) -> f32 {
        let slot = &mut self.tools[task.index()];
        let Some(tool) = slot else {
            return 0.0;
        };
        let gain = tool.design.gain();
        tool.uses_left -= 1;
        if tool.uses_left == 0 {
            *slot = None;
        }
        self.tool_uses += 1;
        gain
    }

    fn craft(&mut self, design: Design) {
        self.tools[design.task.index()] = Some(Tool {
            design,
            uses_left: TOOL_LIFE,
        });
        self.tools_made += 1;
    }

    fn can_equip(&self, design: Design, gain: f32) -> bool {
        self.tools[design.task.index()].is_none_or(|tool| {
            tool.uses_left <= 3
                || self
                    .recipes
                    .iter()
                    .find(|r| r.design == tool.design)
                    .is_some_and(|r| gain > r.measured_gain + 0.05)
        })
    }

    pub fn work(&mut self, tick: u64, curiosity: f32, tile: &Tile, rng: &mut Rng) -> Option<Work> {
        if tick < self.next_work {
            return None;
        }
        let available = self
            .recipes
            .iter()
            .filter(|recipe| {
                recipe.design.material.available(tile)
                    && self.can_equip(recipe.design, recipe.measured_gain)
            })
            .max_by(|a, b| a.measured_gain.total_cmp(&b.measured_gain))
            .copied();
        self.next_work = tick + 7 + u64::from(rng.next() % 12) + ((1.0 - curiosity) * 12.0) as u64;
        if let Some(recipe) = available
            && rng.unit() > 0.22 + curiosity * 0.30
        {
            self.craft(recipe.design);
            return Some(Work::Crafted(recipe.design));
        }

        let mut candidates = Vec::new();
        for material in Material::ALL.into_iter().filter(|m| m.available(tile)) {
            for task in Task::ALL {
                for form in Form::ALL {
                    let design = Design {
                        task,
                        material,
                        form,
                    };
                    if self.recipes.iter().any(|recipe| recipe.design == design) {
                        continue;
                    }
                    let prior = self.trials.iter().position(|trial| trial.design == design);
                    if prior.is_some_and(|i| self.trials[i].samples >= TRIALS_PER_DESIGN) {
                        continue;
                    }
                    let based_on = self
                        .recipes
                        .iter()
                        .filter(|recipe| design.variant_of(recipe.design))
                        .max_by(|a, b| a.measured_gain.total_cmp(&b.measured_gain))
                        .copied();
                    let follow_up =
                        prior.map_or(0.0, |i| 0.24 + self.trials[i].mean_gain.clamp(-0.16, 0.36));
                    let refinement = if based_on.is_some() { 0.16 } else { 0.0 };
                    candidates.push((rng.unit() + follow_up + refinement, design, prior, based_on));
                }
            }
        }
        let Some((_, design, prior, base)) =
            candidates.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))
        else {
            let recipe = available?;
            self.craft(recipe.design);
            return Some(Work::Crafted(recipe.design));
        };
        // Compare a prototype with the ordinary method. The two measurements have independent noise.
        let measured_gain = design.gain() + 0.11 * (rng.unit() - rng.unit());
        let index = prior.unwrap_or_else(|| {
            self.trials.push(Trial {
                design,
                samples: 0,
                mean_gain: 0.0,
                last_gain: 0.0,
                last_tick: tick,
                based_on: base.map(|recipe| recipe.design),
            });
            self.trials.len() - 1
        });
        let trial = &mut self.trials[index];
        trial.samples += 1;
        trial.mean_gain += (measured_gain - trial.mean_gain) / f32::from(trial.samples);
        trial.last_gain = measured_gain;
        trial.last_tick = tick;
        let trial = *trial;
        if trial.samples < TRIALS_PER_DESIGN || trial.mean_gain < MIN_GAIN {
            return Some(Work::Tested(trial));
        }
        let refines = self
            .recipes
            .iter()
            .find(|recipe| Some(recipe.design) == trial.based_on)
            .filter(|recipe| trial.mean_gain > recipe.measured_gain + 0.05)
            .map(|recipe| recipe.design);
        if self.can_equip(design, trial.mean_gain) {
            self.craft(design);
        }
        self.recipes.push(Recipe {
            design,
            measured_gain: trial.mean_gain,
            learned_at: tick,
            learned_from: None,
        });
        Some(Work::Validated { trial, refines })
    }

    pub fn learn_from(&mut self, teacher: &Self, id: usize, tick: u64) -> Option<Design> {
        let recipe = teacher
            .recipes
            .iter()
            .filter(|recipe| {
                self.recipes
                    .iter()
                    .all(|known| known.design != recipe.design)
            })
            .max_by(|a, b| a.measured_gain.total_cmp(&b.measured_gain))?;
        self.recipes.push(Recipe {
            learned_at: tick,
            learned_from: Some(id),
            ..*recipe
        });
        Some(recipe.design)
    }

    pub fn valid(&self, id: usize, count: usize) -> bool {
        self.tools
            .iter()
            .flatten()
            .all(|tool| (1..=TOOL_LIFE).contains(&tool.uses_left))
            && self.recipes.iter().all(|recipe| {
                recipe
                    .learned_from
                    .is_none_or(|teacher| teacher < count && teacher != id)
            })
            && self
                .trials
                .iter()
                .all(|trial| (1..=TRIALS_PER_DESIGN).contains(&trial.samples))
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Discovery {
    pub design: Design,
    pub inventor: usize,
    pub position: usize,
    pub tick: u64,
    pub generation: u32,
    pub highest_generation: u32,
    pub measured_gain: f32,
    pub refines: Option<Design>,
    pub independent_validations: u64,
    pub lessons: u64,
    pub intergenerational_lessons: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct CultureEvent {
    pub tick: u64,
    pub kind: String,
    pub actor: usize,
    pub learner: Option<usize>,
    pub design: Design,
    pub position: usize,
    pub measured_gain: Option<f32>,
    pub generation: u32,
    pub learner_generation: Option<u32>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Culture {
    pub started_at: Option<u64>,
    pub discoveries: Vec<Discovery>,
    pub events: VecDeque<CultureEvent>,
    pub teaching: VecDeque<CultureEvent>,
    pub inheritance: VecDeque<CultureEvent>,
    pub trials: u64,
    pub rejected: u64,
    pub lessons: u64,
    pub intergenerational_lessons: u64,
}

#[derive(Serialize)]
pub struct CultureView<'a> {
    pub started_at: u64,
    pub trials: u64,
    pub rejected: u64,
    pub lessons: u64,
    pub intergenerational_lessons: u64,
    pub tools_made: u64,
    pub tool_uses: u64,
    pub designs: Vec<DiscoveryView<'a>>,
    pub events: &'a VecDeque<CultureEvent>,
    pub teaching: &'a VecDeque<CultureEvent>,
    pub inheritance: &'a VecDeque<CultureEvent>,
}

#[derive(Serialize)]
pub struct DiscoveryView<'a> {
    #[serde(flatten)]
    pub discovery: &'a Discovery,
    pub living_holders: usize,
    pub equipped: usize,
}

impl Culture {
    pub fn view(&self, agents: &[Agent]) -> CultureView<'_> {
        CultureView {
            started_at: self.started_at.unwrap_or(0),
            trials: self.trials,
            rejected: self.rejected,
            lessons: self.lessons,
            intergenerational_lessons: self.intergenerational_lessons,
            tools_made: agents.iter().map(|a| a.workshop.tools_made).sum(),
            tool_uses: agents.iter().map(|a| a.workshop.tool_uses).sum(),
            designs: self
                .discoveries
                .iter()
                .map(|discovery| {
                    let living = agents
                        .iter()
                        .filter(|agent| agent.activity != Activity::Dead);
                    let living_holders = living
                        .clone()
                        .filter(|agent| {
                            agent
                                .workshop
                                .recipes
                                .iter()
                                .any(|r| r.design == discovery.design)
                        })
                        .count();
                    let equipped = living
                        .filter(|agent| {
                            agent
                                .workshop
                                .tools
                                .iter()
                                .flatten()
                                .any(|t| t.design == discovery.design)
                        })
                        .count();
                    DiscoveryView {
                        discovery,
                        living_holders,
                        equipped,
                    }
                })
                .collect(),
            events: &self.events,
            teaching: &self.teaching,
            inheritance: &self.inheritance,
        }
    }

    pub fn record_work(&mut self, tick: u64, agent: &Agent, work: Work) {
        let (kind, design, measured_gain) = match work {
            Work::Crafted(design) => ("crafted", design, None),
            Work::Tested(trial) => {
                self.trials += 1;
                if trial.samples == TRIALS_PER_DESIGN {
                    self.rejected += 1;
                    ("rejected", trial.design, Some(trial.mean_gain))
                } else {
                    ("trial", trial.design, Some(trial.last_gain))
                }
            }
            Work::Validated { trial, refines } => {
                self.trials += 1;
                let kind = if let Some(existing) = self
                    .discoveries
                    .iter_mut()
                    .find(|d| d.design == trial.design)
                {
                    existing.independent_validations += 1;
                    existing.highest_generation =
                        existing.highest_generation.max(agent.life.generation);
                    "replicated"
                } else {
                    self.discoveries.push(Discovery {
                        design: trial.design,
                        inventor: agent.id,
                        position: agent.position,
                        tick,
                        generation: agent.life.generation,
                        highest_generation: agent.life.generation,
                        measured_gain: trial.mean_gain,
                        refines,
                        independent_validations: 1,
                        lessons: 0,
                        intergenerational_lessons: 0,
                    });
                    if refines.is_some() {
                        "refined"
                    } else {
                        "invented"
                    }
                };
                (kind, trial.design, Some(trial.mean_gain))
            }
        };
        self.record(CultureEvent {
            tick,
            kind: kind.into(),
            actor: agent.id,
            learner: None,
            design,
            position: agent.position,
            measured_gain,
            generation: agent.life.generation,
            learner_generation: None,
        });
    }

    pub fn teach(&mut self, tick: u64, teacher: &Agent, learner: &mut Agent) -> bool {
        if learner.life.age(tick) < 3 {
            return false;
        }
        let Some(design) = learner
            .workshop
            .learn_from(&teacher.workshop, teacher.id, tick)
        else {
            return false;
        };
        let younger = learner.life.generation > teacher.life.generation;
        self.lessons += 1;
        self.intergenerational_lessons += u64::from(younger);
        if let Some(discovery) = self.discoveries.iter_mut().find(|d| d.design == design) {
            discovery.lessons += 1;
            discovery.intergenerational_lessons += u64::from(younger);
            discovery.highest_generation =
                discovery.highest_generation.max(learner.life.generation);
        }
        let lesson = CultureEvent {
            tick,
            kind: "taught".into(),
            actor: teacher.id,
            learner: Some(learner.id),
            design,
            position: learner.position,
            measured_gain: None,
            generation: teacher.life.generation,
            learner_generation: Some(learner.life.generation),
        };
        if younger {
            self.inheritance.push_front(lesson.clone());
            self.inheritance.truncate(120);
        }
        self.teaching.push_front(lesson);
        self.teaching.truncate(120);
        true
    }

    fn record(&mut self, event: CultureEvent) {
        self.events.push_front(event);
        self.events.truncate(150);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::society::Life;

    #[test]
    fn repeated_trials_validate_working_tools_and_set_aside_poor_designs() {
        let mut workshop = Workshop::default();
        let tile = Tile {
            biome: Biome::Meadow,
            elevation: 0.3,
            spring: false,
            food_capacity: 0.0,
            timber: true,
            stone: true,
        };
        let mut rng = Rng::new(42);
        let mut verified = 0;
        let mut rejected = 0;
        for tick in (0..4800).step_by(24) {
            match workshop.work(tick, 0.70, &tile, &mut rng) {
                Some(Work::Validated { trial, .. }) => {
                    assert_eq!(trial.samples, 3);
                    assert!(trial.mean_gain >= MIN_GAIN);
                    verified += 1;
                }
                Some(Work::Tested(trial)) if trial.samples == 3 => {
                    assert!(trial.mean_gain < MIN_GAIN);
                    rejected += 1;
                }
                _ => {}
            }
        }
        assert!(verified >= 3 && rejected > 0);
        let tool = workshop.tools[Task::Food.index()].unwrap();
        assert!(workshop.use_tool(Task::Food) > 0.0);
        assert_eq!(
            workshop.tools[Task::Food.index()].unwrap().uses_left,
            tool.uses_left - 1
        );
    }

    #[test]
    fn a_taught_design_can_reach_the_next_generation_after_its_inventor_dies() {
        let design = Design {
            task: Task::Water,
            material: Material::Clay,
            form: Form::Cup,
        };
        let mut inventor = Agent::newborn(42, 0, 10, 0, Life::founder(42, 0));
        inventor.workshop.recipes.push(Recipe {
            design,
            measured_gain: 0.32,
            learned_from: None,
            learned_at: 0,
        });
        inventor.workshop.craft(design);
        let mut culture = Culture::default();
        culture.record_work(
            0,
            &inventor,
            Work::Validated {
                trial: Trial {
                    design,
                    samples: 3,
                    mean_gain: 0.32,
                    last_gain: 0.33,
                    last_tick: 0,
                    based_on: None,
                },
                refines: None,
            },
        );
        let mut student = Agent::newborn(
            42,
            1,
            10,
            0,
            Life {
                generation: 1,
                starting_age: 4,
                ..Life::default()
            },
        );
        assert!(culture.teach(10, &inventor, &mut student));
        assert_eq!(student.workshop.recipes[0].learned_from, Some(0));
        assert!(student.workshop.tools.iter().all(Option::is_none));
        inventor.activity = Activity::Dead;
        let mut grandchild = Agent::newborn(
            42,
            2,
            10,
            100,
            Life {
                generation: 2,
                starting_age: 4,
                ..Life::default()
            },
        );
        assert!(culture.teach(100, &student, &mut grandchild));
        assert_eq!(grandchild.workshop.recipes[0].learned_from, Some(1));
        assert!(!culture.teach(106, &student, &mut grandchild));
        assert_eq!(culture.discoveries[0].highest_generation, 2);
        assert_eq!(
            culture.view(&[inventor, student, grandchild]).designs[0].living_holders,
            2
        );
        assert_eq!(culture.inheritance.len(), 2);
    }
}
