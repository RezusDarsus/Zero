# Zero — Learning and Knowledge Transfer in Artificial-Life Simulations

**How do remembered resource locations and teaching affect survival across generations?** Zero runs a seeded Rust simulation on an island with 1 km² of dry land. The project uses the Genesis executable and checkpoint names internally.

## A controlled comparison

I ran five conditions on the same ten initial world seeds (11–20), with 30 founders per run and 4,320 ticks per world (30 island days). Each cell shows the mean and sample standard deviation across seeds. Population includes descendants. Meals per kilometre divides all meals by total travel and serves as a rough measure of foraging efficiency.

| Condition | Founder survival | Final population | Meals/km |
| --- | ---: | ---: | ---: |
| No spatial recall | 99.0 ± 3.2% | 66.4 ± 3.9 | 1.032 ± 0.031 |
| Individual recall | 100.0 ± 0.0% | 65.7 ± 2.0 | 1.032 ± 0.031 |
| One-day memory limit | 100.0 ± 0.0% | 65.2 ± 3.4 | 1.032 ± 0.034 |
| Same-generation lessons | 100.0 ± 0.0% | 66.4 ± 2.7 | 1.032 ± 0.031 |
| All generations | 100.0 ± 0.0% | 66.1 ± 3.1 | 1.029 ± 0.034 |

**Survival was close to its ceiling.** Three of 300 founders died without spatial recall. All 300 survived in each other condition. Allowing lessons between generations increased teaching activity, but the mean final population was 66.1 compared with 66.4 for same-generation teaching. This short pilot cannot establish a long-term benefit.

The first three conditions disable both resource and craft lessons. The first removes remembered destinations while retaining perception and resource learning. The second uses normal recall. The third excludes locations last seen at least 144 ticks ago. The final two restore normal recall and allow lessons within one generation or across all generations. Sharing, births and individual invention remain enabled throughout. These runs use normal worlds because the separate `--experiment` mode disables births. Matching seeds controls starting conditions. Different decisions can change subsequent random draws.

[Inspect all 50 runs](docs/learning.csv) · [Read the runner](docs/learning.py)

```sh
cargo build --release --locked
python docs/learning.py
```

The runner sets `ZERO_LEARNING` per process and rewrites the CSV. Leave it unset for the standard viewer. A longer follow-up should track descendants by cohort and vary food scarcity.

## Run it

The viewer opens in **3D**. Select **2.5D** for an orthographic view that keeps distant objects at the same scale as nearby ones. In either view, use the arrows under **Inhabitants** to browse portraits. Choose a portrait to move the camera to that person and follow them. **Reset view** returns to the whole island.

Bodies in 3D and 2.5D use the island's metres per cell. At island scale, colored dots mark people who would be too small to distinguish. Choose a portrait for a close-up. The camera reveals grass, flowers and pebbles at ground level.

The world seed and inhabitant ID determine each person's appearance. Children grow and older inhabitants develop gray hair. These visual traits are independent of the simulation's genetic traits. Trees, rocks, snow and shoreline details are visual scenery. Use the Resources layer for current availability.

Drag to orbit, scroll or pinch to zoom, and select an inhabitant or use the picker to inspect them. **Follow** keeps the camera with the selected inhabitant. **Map** opens the overhead view and is available when WebGL 2 is unavailable. Terrain uses the island's existing elevation values with exaggerated relief for readability. All three views use the same simulation state and keep the family and discovery panels.

The browser loads its 3D assets from the local server. The vendored Three.js and OrbitControls files are from version `0.180.0` and retain the upstream MIT license in `web/vendor/three.LICENSE`.

With a working Rust toolchain and linker, run the following from this folder.

```powershell
cargo run --release
```

Open [the local viewer](http://127.0.0.1:8765). The world opens paused. **Run** starts continuous playback, **Step +10 min** advances one tick, and **Speed** changes how many ticks run per update. Choose an inhabitant on the map or from the list. **Needs** shows health, hunger, thirst, fatigue, and travel. **Mind & memory** shows the current decision, personality, exploration, learning outcomes, recent experiences, and remembered places. Select a memory or place to locate it on the map. Switch to **Resources** for food, timber, and stone.

Use **Society** in the inhabitant inspector for age, generation, family, trust, gifts, and lessons. Select a relative to follow their record. The **Homes** layer shows active households, and **Family milestones** in the field log shows partnerships, births, adulthood, and deaths. Use **144×** to advance one island day per playback update.

Open **Discoveries** to see validated tools, find their sites on the map, and trace refinements to earlier designs. The log shows successful and failed experiments, teaching, and lessons passed to younger generations. **Craft** in the inhabitant inspector shows that person’s prototypes, tools, designs, and teachers.

The viewer saves memories, households, relationships, experiments, tools, and the history of the world to `.genesis/world-8765.json` by default. The server resumes that save on launch. Phase 3 saves retain their existing society and start recording experiments at the upgrade tick. Phase 2 saves resume at their existing tick, with founder ages assigned and social records starting at the upgrade. `--port` selects a different default checkpoint and `--save FILE` selects an explicit file. The seed and population flags initialize a new file. **Restart world** replaces the current save and starts at day one with the selected seed and the original founder count.

To carry over a Phase 1 world, save the old server’s `/api/state` response to a JSON file and pass `--import-phase1 FILE` with a new checkpoint path. The import keeps the island clock, positions, needs, resource stocks, and field log. Personal memories begin at the import tick.

On Windows, if the default toolchain reports a missing `link.exe`, use the GNU Rust toolchain.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
cargo +stable-x86_64-pc-windows-gnu run --release
```

## Run an experiment

```powershell
cargo run --release -- --seed 42 --agents 50 --ticks 16128
```

`--ticks` runs without a browser and prints a JSON summary with population, consumption, distance traveled, final conditions, and learning, society, and culture outcomes. Add `--save FILE` to resume an existing checkpoint or save a new run. There are 144 ticks per day and 28 days per season, so this command advances one full seasonal cycle. A seed and population produce repeatable runs with the same build and tick inputs. Use `--help` to see all options. The browser server binds to localhost and saves after each advance.

## Agent State and Learning Visualisation

Train a steering brain, then open its page at http://127.0.0.1:8790. It shows the island and the senses, activity and choice of the inhabitant you select. You can show it unusual things and see how surprised it is, meaning how wrong its prediction of its next senses was. Nothing is saved.

```powershell
cargo run --release -- --train steer.json --view steer --generations 12
cargo run --release -- --experiment 0.006 --agents 20 --seed 2001 --port 8790 --brain steer.json
```

## Model

- The grid resolves the coast, forests, meadows, highlands, and freshwater springs. Cell size is calculated from the seed’s connected land area to give 1 km² of land.
- Daylight and temperature vary over the day and across seasons. Weather cools the island and rainfall increases food regrowth. Timber and stone are mapped deposits.
- Inhabitants move one adjacent land cell at a time. They weigh nearby resources against remembered sites using distance, past outcomes, and individual caution. They drink, eat, rest, and lose health under prolonged deprivation. Foraging consumes a shared stock and can force later arrivals to search elsewhere.
- Each inhabitant starts with seeded curiosity, caution, and patience traits. Visiting familiar ground raises the urge to explore. Caution affects when they seek supplies and how much they favor familiar sites. Patience affects how long they wait before trying an empty patch again.
- The most recent 32 personal experiences are retained per inhabitant. Spatial memory keeps each experienced spring or patch, including successes, misses, and its learned reliability. Empty patches reduce reliability and are temporarily avoided. Each inhabitant also updates a small online predictor of forage availability by biome and season. Its estimate influences which remembered food patches they revisit.
- Nearby encounters build trust. Healthy adults with sustained trust and no close family connection can form a household. Household partners establish a home and can have up to three children. The island supports up to 96 living inhabitants in this model.
- One modeled year of life takes two island days. Children stay near parents when they can, reach adulthood at 18, and may found new households. Inhabitants can die from deprivation or old age. Family records keep deceased relatives available in the inspector.
- Inhabitants can carry a spare meal or drink and share it with relatives or trusted neighbors who need it. They teach resource locations in person. Learned sites record the teacher and can guide future searches. A learner’s own visits update the site’s reliability.
- The viewer keeps a rolling activity log, a dedicated family milestone log, and a daily population history. Browser rendering and playback are separate from simulation logic.
- Inhabitants with time and energy can test combinations of four local materials, four forms, and three tasks. They compare a prototype with their usual method over three simulated trials. A design is kept when its mean measured gain reaches 9%. Trying a material or form variant of a known design can produce a recorded refinement when it improves by more than five percentage points.
- Working tools improve food preparation, carried water, or rest. Inhabitants make tools from recipes they know when the required material is locally available. Tools wear out. Trusted contacts and relatives can teach a recipe in person, and a learner can become a teacher. Each discovery keeps its original inventor, refinements, independent validations, and generational reach. A design remains in the historical record even if its last living holder dies.

Phase 4 uses a finite design space with individual experimentation and recipe transmission through local social interactions.
