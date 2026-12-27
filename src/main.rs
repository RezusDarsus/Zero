mod cognition;
mod controller;
mod culture;
mod evolution;
mod foresight;
mod save;
mod sim;
mod society;
mod terrain;
mod train;

use controller::{Brain, View};
use save::SaveFile;
use serde::Serialize;
use sim::{Oddity, Reaction, World};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, error::Error, io};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

// A process runs a single fresh headless trial. The viewer keeps its defaults.
#[derive(Clone, Copy, PartialEq)]
enum Learning {
    NoRecall,
    Individual,
    Decay,
    Peers,
    Full,
}

static TRIAL: std::sync::OnceLock<Learning> = std::sync::OnceLock::new();

fn learning() -> Learning {
    TRIAL.get().copied().unwrap_or(Learning::Full)
}

struct Options {
    seed: u32,
    agents: usize,
    port: u16,
    ticks: Option<u64>,
    save: Option<PathBuf>,
    import_phase_one: Option<PathBuf>,
    experiment: Option<f32>,
    train: Option<PathBuf>,
    generations: usize,
    radius: f32,
    units: usize,
    reaction: Reaction,
    view: View,
    brain: Option<PathBuf>,
}

fn options() -> Result<Option<Options>, String> {
    let mut options = Options {
        seed: 2026,
        agents: 32,
        port: 8765,
        ticks: None,
        save: None,
        import_phase_one: None,
        experiment: None,
        train: None,
        generations: 50,
        radius: 0.9,
        units: 219,
        reaction: Reaction::None,
        view: View::Full,
        brain: None,
    };
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let arg = arg.to_str().ok_or("Invalid option encoding")?;
        if arg == "--help" || arg == "-h" {
            println!(
                "Project Genesis\n\nUsage: project-genesis [--seed N] [--agents 20..50] [--port N] [--ticks N] [--save FILE] [--import-phase1 FILE] [--experiment FOOD] [--brain FILE] [--train FILE] [--generations N] [--reaction none|freeze|approach|avoid] [--units N] [--radius R] [--view full|present|glimpses|steer]\n\n--experiment starts a survival test with no births, old age, sharing, teaching or tools. FOOD is the share of food sites kept, above 0 and up to 1. Total food stays about the same.\n--train trains a small brain on survival tests, compares it with untrained brains and the rules, and writes it to a new FILE. --units sets its size, --seed its wiring and --radius the wiring strength, where 0 switches it off. --view limits its senses: present hides remembered places, and glimpses also shows each other sense only now and then. steer gives it only its surroundings and its last step, and it chooses every step itself. It learns from a hand-written teacher, and --generations sets the teaching rounds.\n--brain runs an experiment with a trained brain. --reaction sets what a surprised inhabitant does. Without --ticks it needs a steer brain, opens a live page of the island and the brain, and saves nothing.\nUse --ticks for a headless JSON summary. Headless runs save only when --save is set."
            );
            return Ok(None);
        }
        let value = args
            .next()
            .ok_or_else(|| format!("Missing value for {arg}"))?;
        if arg == "--save" {
            options.save = Some(value.into());
            continue;
        }
        if arg == "--train" {
            options.train = Some(value.into());
            continue;
        }
        if arg == "--brain" {
            options.brain = Some(value.into());
            continue;
        }
        if arg == "--import-phase1" {
            options.import_phase_one = Some(value.into());
            continue;
        }
        let value = value.to_str().ok_or("Invalid numeric option encoding")?;
        let invalid = |_| format!("Invalid value for {arg}: {value}");
        match arg {
            "--seed" => options.seed = value.parse().map_err(invalid)?,
            "--agents" => options.agents = value.parse().map_err(invalid)?,
            "--port" => options.port = value.parse().map_err(invalid)?,
            "--experiment" => {
                options.experiment = Some(
                    value
                        .parse()
                        .ok()
                        .filter(|share| *share > 0.0 && *share <= 1.0)
                        .ok_or("--experiment must be above 0 and up to 1")?,
                )
            }
            "--radius" => {
                options.radius = value
                    .parse()
                    .ok()
                    .filter(|radius| (0.0..=2.0).contains(radius))
                    .ok_or("--radius must be between 0 and 2")?
            }
            "--reaction" => {
                options.reaction = value
                    .parse()
                    .map_err(|()| "--reaction must be none, freeze, approach or avoid")?
            }
            "--units" => {
                options.units = value
                    .parse()
                    .ok()
                    .filter(|units| (10..=2000).contains(units))
                    .ok_or("--units must be between 10 and 2000")?
            }
            "--view" => {
                options.view = match value {
                    "full" => View::Full,
                    "present" => View::Present,
                    "glimpses" => View::Glimpses,
                    "steer" => View::Steer,
                    _ => return Err("--view must be full, present, glimpses or steer".into()),
                }
            }
            "--generations" => options.generations = value.parse().map_err(invalid)?,
            "--ticks" => options.ticks = Some(value.parse().map_err(invalid)?),
            _ => return Err(format!("Unknown option: {arg}")),
        }
    }
    if !(20..=50).contains(&options.agents) {
        return Err("--agents must be between 20 and 50".into());
    }
    if options.brain.is_some() && (options.experiment.is_none() || options.save.is_some()) {
        return Err("--brain requires --experiment, without --save".into());
    }
    if options.port == 0 {
        return Err("--port must be greater than zero".into());
    }
    Ok(Some(options))
}

fn send(request: Request, status: u16, mime: &str, body: impl Into<Vec<u8>>) -> io::Result<()> {
    let response = Response::from_data(body)
        .with_status_code(StatusCode(status))
        .with_header(Header::from_bytes("Content-Type", mime).unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap())
        .with_header(Header::from_bytes("X-Content-Type-Options", "nosniff").unwrap());
    request.respond(response)
}

fn json(request: Request, value: impl Serialize) -> io::Result<()> {
    send(
        request,
        200,
        "application/json",
        serde_json::to_vec(&value)?,
    )
}

fn serve(request: Request, world: &mut World, save: &SaveFile) -> io::Result<()> {
    let path = request.url().to_owned();
    let error =
        |request, code, message: &str| send(request, code, "text/plain; charset=utf-8", message);
    if request.method() == &Method::Get {
        let script: Option<&[u8]> = match path.as_str() {
            "/landscape.js" => Some(include_bytes!("../web/landscape.js")),
            "/people.js" => Some(include_bytes!("../web/people.js")),
            "/island3d.js" => Some(include_bytes!("../web/island3d.js")),
            "/vendor/three.module.min.js" => {
                Some(include_bytes!("../web/vendor/three.module.min.js"))
            }
            "/vendor/three.core.min.js" => Some(include_bytes!("../web/vendor/three.core.min.js")),
            "/vendor/OrbitControls.js" => Some(include_bytes!("../web/vendor/OrbitControls.js")),
            _ => None,
        };
        if let Some(script) = script {
            return send(request, 200, "text/javascript; charset=utf-8", script);
        }
    }
    match (request.method(), path.as_str()) {
        (&Method::Get, "/") => send(
            request,
            200,
            "text/html; charset=utf-8",
            include_bytes!("../web/index.html").as_slice(),
        ),
        (&Method::Get, "/style.css") => send(
            request,
            200,
            "text/css; charset=utf-8",
            include_bytes!("../web/style.css").as_slice(),
        ),
        (&Method::Get, "/app.js") => send(
            request,
            200,
            "text/javascript; charset=utf-8",
            include_bytes!("../web/app.js").as_slice(),
        ),
        (&Method::Get, "/api/map") => json(request, world.map()),
        (&Method::Get, "/api/state") => json(request, world.snapshot()),
        (&Method::Get, _) if path.starts_with("/api/craft/") => {
            let state = world.snapshot();
            let id = path
                .strip_prefix("/api/craft/")
                .and_then(|part| part.parse::<usize>().ok());
            let Some(agent) = id.and_then(|id| state.agents.get(id)) else {
                return error(request, 404, "Inhabitant not found");
            };
            json(
                request,
                serde_json::json!({
                    "seed": state.seed, "tick": state.tick, "agent_id": agent.id, "workshop": agent.workshop
                }),
            )
        }
        (&Method::Get, _) if path.starts_with("/api/society/") => {
            let state = world.snapshot();
            let id = path
                .strip_prefix("/api/society/")
                .and_then(|part| part.parse::<usize>().ok());
            let Some(agent) = id.and_then(|id| state.agents.get(id)) else {
                return error(request, 404, "Inhabitant not found");
            };
            let society = world.society();
            json(
                request,
                serde_json::json!({
                    "seed": state.seed, "tick": state.tick, "agent_id": agent.id,
                    "household": agent.life.household.and_then(|id| society.families.get(id)),
                    "natal_family": agent.life.natal_family.and_then(|id| society.families.get(id)),
                    "relationships": society.relationships(agent.id),
                }),
            )
        }
        (&Method::Get, _) if path.starts_with("/api/memory/") => {
            let state = world.snapshot();
            let agent = path
                .strip_prefix("/api/memory/")
                .and_then(|part| part.parse::<usize>().ok())
                .and_then(|id| state.agents.get(id));
            let Some(agent) = agent else {
                return error(request, 404, "Inhabitant not found");
            };
            let mind = &agent.mind;
            let season = world.season_index();
            json(
                request,
                serde_json::json!({
                    "seed": state.seed, "tick": state.tick, "agent_id": agent.id,
                    "episodes": mind.episodes, "places": mind.places,
                    "food_outlook": {
                        "forest": mind.food_expectation(terrain::Biome::Forest, season),
                        "meadow": mind.food_expectation(terrain::Biome::Meadow, season)
                    }
                }),
            )
        }
        (&Method::Post, _) => {
            if !request.headers().iter().any(|header| {
                header.field.equiv("X-Genesis-Control") && header.value.as_str() == "1"
            }) {
                return error(request, 403, "Control header required");
            }
            if let Some((id, word)) = path
                .strip_prefix("/api/say/")
                .and_then(|p| p.split_once('/'))
            {
                let mut next = world.clone();
                if id.parse().ok().is_some_and(|id| next.say(id, word)) {
                    return commit(request, world, save, next);
                }
                return error(request, 400, "Invalid contact");
            }
            if let Some(ticks) = path
                .strip_prefix("/api/step/")
                .and_then(|part| part.parse::<u64>().ok())
                .filter(|n| (1..=144).contains(n))
            {
                let mut next = world.clone();
                next.advance(ticks);
                return commit(request, world, save, next);
            }
            if let Some(seed) = path
                .strip_prefix("/api/reset/")
                .and_then(|part| part.parse::<u32>().ok())
            {
                let next = world.restart(seed);
                return commit(request, world, save, next);
            }
            error(request, 400, "Invalid simulation command")
        }
        _ => error(request, 404, "Page not found"),
    }
}

// The live brain page. The world stays in memory only.
fn serve_live(request: Request, world: &mut World, brain: &Arc<Brain>) -> io::Result<()> {
    let path = request.url().to_owned();
    let error =
        |request, code, message: &str| send(request, code, "text/plain; charset=utf-8", message);
    let live = |world: &World, id: &str| {
        id.parse::<usize>()
            .ok()
            .filter(|&id| id < world.snapshot().agents.len())
            .map(|id| world.live(id))
    };
    if request.method() == &Method::Get {
        if let Some(id) = path.strip_prefix("/api/live/") {
            return match live(world, id) {
                Some(state) => json(request, state),
                None => error(request, 404, "Inhabitant not found"),
            };
        }
        let html = "text/html; charset=utf-8";
        let script = "text/javascript; charset=utf-8";
        return match path.as_str() {
            "/" => send(
                request,
                200,
                html,
                include_bytes!("../web/brain.html").as_slice(),
            ),
            "/brain.js" => send(
                request,
                200,
                script,
                include_bytes!("../web/brain.js").as_slice(),
            ),
            "/style.css" => send(
                request,
                200,
                "text/css; charset=utf-8",
                include_bytes!("../web/style.css").as_slice(),
            ),
            "/api/map" => json(request, world.map()),
            "/api/links" => json(request, brain.strongest_links(400)),
            _ => error(request, 404, "Page not found"),
        };
    }
    let allowed = request
        .headers()
        .iter()
        .any(|header| header.field.equiv("X-Genesis-Control") && header.value.as_str() == "1");
    if request.method() != &Method::Post || !allowed {
        return error(request, 403, "Control header required");
    }
    if let Some((ticks, id)) = path
        .strip_prefix("/api/live-step/")
        .and_then(|part| part.split_once('/'))
        && let Some(ticks) = ticks.parse().ok().filter(|n| (1..=144).contains(n))
        && live(world, id).is_some()
    {
        world.advance(ticks);
        return json(request, live(world, id));
    }
    if let Some((name, id)) = path
        .strip_prefix("/api/live-reaction/")
        .and_then(|part| part.split_once('/'))
        && let Ok(reaction) = name.parse()
        && live(world, id).is_some()
    {
        world.reaction = reaction;
        return json(request, live(world, id));
    }
    if let Some((kind, id)) = path
        .strip_prefix("/api/live-odd/")
        .and_then(|part| part.split_once('/'))
        && live(world, id).is_some()
    {
        let oddity = match kind {
            "feast" => Oddity::Feast,
            "lure" => Oddity::Lure,
            "giant" => Oddity::Giant,
            "vanish" => Oddity::Vanish,
            _ => return error(request, 400, "Unknown event"),
        };
        let shown = world.show_oddity(id.parse().expect("checked above"), oddity, 12);
        return json(request, shown);
    }
    if let Some(seed) = path
        .strip_prefix("/api/live-reset/")
        .and_then(|part| part.parse().ok())
    {
        let reaction = world.reaction;
        *world = world.restart(seed);
        world.reaction = reaction;
        world.set_brain(Some(brain.clone()));
        return json(request, world.live(0));
    }
    error(request, 400, "Invalid simulation command")
}

fn commit(request: Request, world: &mut World, save: &SaveFile, next: World) -> io::Result<()> {
    if let Err(error) = save.write(&next) {
        eprintln!("Checkpoint write failed: {error}");
        return send(
            request,
            507,
            "text/plain; charset=utf-8",
            "Could not save the simulation state",
        );
    }
    *world = next;
    json(request, world.snapshot())
}

// The average density of the 70 human networks at each size in the experiment plan. Real
// networks keep about 22 links per region, so larger ones are sparser.
fn network_density(units: usize) -> f32 {
    match units {
        68 => 0.268,
        114 => 0.191,
        219 => 0.11,
        448 => 0.053,
        1000 => 0.0216,
        _ => (22.0 / (units - 1) as f32).min(1.0),
    }
}

fn train_brain(path: &Path, options: &Options) -> Result<(), Box<dyn Error + Send + Sync>> {
    let density = network_density(options.units);
    const UNTRAINED: u32 = 10;
    let file = std::fs::File::create_new(path)?;
    let food = options.experiment.unwrap_or(0.006);
    let start = Brain::random(
        options.units,
        density,
        options.radius,
        options.seed,
        options.view,
    );
    let trained = if options.view == View::Steer {
        let taught = train::teach(&start, options.generations, options.seed, food);
        train::learn_foresight(&taught, food)
    } else {
        train::train(&start, options.generations, options.seed, food)
    };
    serde_json::to_writer(io::BufWriter::new(file), &trained)?;

    let mut brains = vec![None, Some(Arc::new(trained))];
    brains.extend((0..UNTRAINED).map(|i| {
        let seed = options.seed.wrapping_mul(1000) + i;
        Some(Arc::new(train::untrained(&start, seed)))
    }));
    let worlds: Vec<_> = train::VALIDATION_SEEDS.collect();
    let scores = train::score_all(&brains, &worlds, food);
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "seed": options.seed,
            "generations": options.generations,
            "units": options.units,
            "radius": options.radius,
            "view": options.view,
            "food_share": food,
            "validation_worlds": worlds,
            "rules": train::mean(&scores[0]),
            "trained": train::mean(&scores[1]),
            "untrained": scores[2..].iter().map(|s| train::mean(s)).collect::<Vec<_>>(),
            "rules_by_world": scores[0],
            "trained_by_world": scores[1],
        }))?
    );
    Ok(())
}

fn run() -> Result<(), Box<dyn Error + Send + Sync>> {
    let Some(options) = options()? else {
        return Ok(());
    };
    let condition = env::var("ZERO_LEARNING").ok();
    if let Some(name) = condition.as_deref() {
        if options.ticks.is_none() || options.save.is_some() || options.train.is_some()
            || options.import_phase_one.is_some() || options.experiment.is_some() || options.brain.is_some()
        {
            return Err("ZERO_LEARNING requires a fresh headless world with --ticks".into());
        }
        let mode = match name {
            "no-recall" => Learning::NoRecall,
            "individual" => Learning::Individual,
            "decay" => Learning::Decay,
            "peers" => Learning::Peers,
            "full" => Learning::Full,
            _ => return Err("Unknown ZERO_LEARNING condition".into()),
        };
        let _ = TRIAL.set(mode);
    }
    if let Some(path) = &options.train {
        return train_brain(path, &options);
    }
    let save_path = options.save.or_else(|| {
        (options.ticks.is_none() && options.brain.is_none())
            .then(|| PathBuf::from(format!(".genesis/world-{}.json", options.port)))
    });
    let save = save_path.map(SaveFile::open).transpose()?;
    let loaded = save.as_ref().map(SaveFile::load).transpose()?.flatten();
    if options.experiment.is_some() && (loaded.is_some() || options.import_phase_one.is_some()) {
        return Err("--experiment requires a new checkpoint file".into());
    }
    let mut world = match (loaded, options.import_phase_one) {
        (Some(_), Some(_)) => return Err("Phase 1 import requires a new checkpoint file".into()),
        (Some(world), None) => world,
        (None, Some(path)) => {
            let file = std::io::BufReader::new(std::fs::File::open(path)?);
            World::import_phase_one(serde_json::from_reader(file)?)?
        }
        (None, None) => match options.experiment {
            Some(share) => World::new_experiment(options.seed, options.agents, share),
            None => World::new(options.seed, options.agents),
        },
    };
    let brain = match &options.brain {
        Some(path) => {
            let brain: Brain =
                serde_json::from_reader(io::BufReader::new(std::fs::File::open(path)?))?;
            if !brain.valid() {
                return Err("Invalid brain file".into());
            }
            Some(Arc::new(brain))
        }
        None => None,
    };
    if brain.is_some() {
        world.set_brain(brain.clone());
        world.reaction = options.reaction;
    }
    if let Some(ticks) = options.ticks {
        let initial_population = world.society().founders;
        world.advance(ticks);
        if let Some(save) = &save {
            save.write(&world)?;
        }
        let state = world.snapshot();
        let mut summary = serde_json::json!({
            "seed": state.seed,
            "tick": state.tick,
            "conditions": state.conditions,
            "initial_population": initial_population,
            "population": state.population,
            "society": {
                "births": state.society.births, "deaths": state.society.deaths,
                "children": state.society.children, "households": state.society.households,
                "generations": state.society.generations, "gifts": state.society.gifts,
                "lessons": state.society.lessons, "family_lessons": state.society.family_lessons
            },
            "culture": {
                "trials": state.culture.trials, "rejected": state.culture.rejected,
                "discoveries": state.culture.designs.len(), "lessons": state.culture.lessons,
                "intergenerational_lessons": state.culture.intergenerational_lessons,
                "tools_made": state.culture.tools_made, "tool_uses": state.culture.tool_uses,
                "refinements": state.culture.designs.iter().filter(|d| d.discovery.refines.is_some()).count(),
            },
            "meals": state.agents.iter().map(|a| u64::from(a.meals)).sum::<u64>(),
            "drinks": state.agents.iter().map(|a| u64::from(a.drinks)).sum::<u64>(),
            "distance_m": state.agents.iter().map(|a| a.distance_m).sum::<f32>(),
            "land_cells": world.map().land_cells,
            "meters_per_cell": world.map().meters_per_cell,
            "recall_trips": state.agents.iter().map(|a| u64::from(a.mind.recall_trips)).sum::<u64>(),
            "successful_returns": state.agents.iter().map(|a| u64::from(a.mind.successful_returns)).sum::<u64>(),
            "empty_patches": state.agents.iter().map(|a| u64::from(a.mind.empty_patches)).sum::<u64>()
        });
        if let Some(share) = world.experiment() {
            summary["experiment"] = serde_json::json!({
                "food_share": share,
                "survival_score": world.survival_score(),
            });
        }
        if let Some(name) = condition {
            summary["condition"] = name.into();
            summary["living_founders"] = state.agents.iter()
                .filter(|a| a.life.generation == 0 && a.activity != sim::Activity::Dead)
                .count().into();
        }
        println!("{}", serde_json::to_string_pretty(&summary)?);
        return Ok(());
    }
    if let Some(brain) = brain {
        if brain.view() != View::Steer {
            return Err("The live page needs a brain trained with --view steer".into());
        }
        let server = Server::http(("127.0.0.1", options.port))?;
        println!(
            "The live brain is ready at http://127.0.0.1:{}",
            options.port
        );
        for request in server.incoming_requests() {
            if let Err(error) = serve_live(request, &mut world, &brain) {
                eprintln!("Request failed: {error}");
            }
        }
        return Ok(());
    }
    let server = Server::http(("127.0.0.1", options.port))?;
    let save = save.expect("browser runs have a save file");
    save.write(&world)?;
    println!(
        "Project Genesis is ready at http://127.0.0.1:{}",
        options.port
    );
    for request in server.incoming_requests() {
        if let Err(error) = serve(request, &mut world, &save) {
            eprintln!("Request failed: {error}");
        }
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
