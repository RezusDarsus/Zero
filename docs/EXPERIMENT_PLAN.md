# Experiment plan: does human brain wiring help simulated agents survive?

Version 7, 26 December 2026. Status: draft. Values marked **[pilot]** are set during the pilot and then frozen.

**Changed from version 6:** added the progress summary and must-do list below, and the first test of surprise changing behaviour (section 11).

## Progress and must-do list

**No human wiring has been tested yet.** Every network so far uses random wiring. The scans are downloaded and checked, but not connected to the agents.

### Done

| Part | Result |
|---|---|
| Island | Survival experiment mode with scarce places for food. Results repeat exactly |
| Brain data | Wiring of 70 people downloaded and checked, 69 usable at 219 regions |
| Trainable network | Learns to survive: 47% against 3-4% untrained, when it only picks goals |
| Memory tests | No clear benefit from wiring. The body still remembered places, so the tests could not work |
| Steering network | Chooses every step: about 25% against 3% untrained |
| Wiring against no wiring | +1.1 points over 8 pairs (95% range -0.4 to +2.7). Not proven |
| Unusual things and surprise | Networks predict their next senses, and large mistakes are shown as surprise |
| Reactions to surprise | Hand-written. Moving away lowers survival, the others show no clear effect |
| Live page | Shows one island, the network's activity, its choices and its surprise |

### Must do for the paper, in this order

- [ ] **1. Finish the size test:** 219 against 1,000 units, 4 pairs each.
- [ ] **2. Make memory matter:** shorten trips, check with the hand-written walkers, then train 8 new pairs. **Continue only if wiring clearly helps.**
- [ ] **3. Search the literature fully** before claiming that anything is new.
- [ ] **4. Match region names** to the Lausanne atlas and decide which regions receive which senses.
- [ ] **5. Build the human, rewired and shuffled networks**, with tests for connection counts and strengths.
- [ ] **6. Find a supervisor or researcher** to review the plan before it is frozen.
- [ ] **7. Pilot with 9 people.** Fix the training method, budget and smallest difference that matters.
- [ ] **8. Freeze and register the plan**, for example on OSF.
- [ ] **9. Run the main study once** with the other 60 people, on unused worlds.
- [ ] **10. Write the paper**, publish code and results, and make a one-page summary for applications.

### Useful, but not needed for the paper

- Let the network learn how to react to surprise, instead of using our rules.
- Set the surprise limit better (section 11).
- Teaching between agents, rituals and open-ended invention (section 11).
- Real human neurons from H01 (section 9).

## 1. Question

Do agents with a small network laid out like a human brain survive better than agents with a matched, scrambled network, when both get the same training?

**Hypothesis (H1).** Average survival in unseen worlds differs between the two. The test is two-sided because earlier results on related ideas disagree (section 3).

**What the study can show.** Whether human large-scale brain layout is a useful starting structure for this task.

**What it cannot show.** Anything about consciousness, thoughts or personality. The network is a small, human-inspired model. It is not a copy of a brain.

## 2. The small human brain

### Data

| | |
|---|---|
| Source | [Structural and functional connectome from 70 young healthy adults](https://zenodo.org/records/2872624) |
| File | `Individual_Connectomes.mat`, 701 MB, license CC-BY 4.0 |
| What it measures | Physical connections between brain regions, estimated with diffusion MRI |
| Confirmed contents | One wiring network for each of 70 people, at 68, 114, 219, 448 and 1,000 regions. Download checksum verified |

**What the check found**

- **Cortex only.** The dataset description mentions deeper areas, but the file leaves them out. There is **no hippocampus, hypothalamus, amygdala or thalamus**.
- **No region names in the file.** Names must come from the matching Lausanne atlas, and their order must be verified before senses are connected to regions.
- **At 219 regions:** 9–13% of possible connections exist. Networks from two people correlate at 0.54 on average, so people differ. One person has an unconnected region.
- **At 1,000 regions:** 58 of 70 people have at least one unconnected region, so this size is less reliable.
- **Self-connections** are present and must be removed.
- **Activity networks** contain missing values at every size. This study doesn't use them.

**Exclusion rule, set before any agent results:** exclude a person whose network is not fully connected at 219 regions. This removes 1 person and leaves 69.

### Size

**Main brain: 219 units, one per region.** Timings on this computer, measured at the closest sizes (Ryzen 5 7535HS, 6 cores), for 20 agents over 4,032 ticks on one core:

| Units per agent | Brain time per run | Use |
|---:|---:|---|
| 68 (timed at 83) | 0.09 s | Size check |
| **219 (timed at 234)** | **0.33 s** | **Main study** |
| 448 (timed at 463) | 1.1 s | Size check |
| 1,000 (timed at 1,015) | 4.5 s | Small check, 5 people with connected networks |
| 2,340 (10 per region) | 27 s | Not planned |

The island itself adds about 0.3 s per run.

**Why not 10 units per region?** MRI doesn't show wiring inside a region. Extra units would be our invention, cost about 80 times more, and add no human information.

### How it works

`state = tanh(input weights × senses + brain wiring × previous state)`

- The brain wiring stays **fixed**. Only the output weights are trained, so differences come from the wiring.
- **Senses:** hunger, thirst, fatigue, health, daylight, temperature, distance to visible food and water, and the best remembered food and water scores.
- **Choices:** seek food, seek water, rest, or explore.
- **Input placement:** each sense connects to a fixed set of regions, for example visible food to the visual cortex. Hunger, thirst and place memory have no matching deep area in this data, so their cortical regions are a design choice that must be justified. The placement is identical in every group.
- **Unchanged for every group:** pathfinding, memory, and automatic eating and drinking on arrival.

**Known limits.** Diffusion MRI can't show the direction of a connection, or whether it excites or inhibits. It also misses some connections and invents others.

## 3. Closest existing work

| Study | What it did | What this study adds |
|---|---|---|
| [Suárez et al. 2021](https://www.biorxiv.org/content/10.1101/2020.11.10.350876v1.full) | Human wiring, 1,015 regions, 66 people. Beat rewired networks on a memory test at one operating point | Agents that must survive |
| [Wang et al. 2024](https://www.frontiersin.org/journals/neuroscience/articles/10.3389/fnins.2024.1325062/full) | Mouse wiring for simulated movement. Some gains over random were small and not significant | Human wiring and stronger controls |
| [d'Andrea et al. 2022](https://arxiv.org/abs/2211.00161) | 45 networks from 8 species on signal prediction. Results depended on the signal | A survival task |
| [Park 2026](https://arxiv.org/abs/2609.39248) | Fruit fly wiring in foraging agents. No advantage over randomized wiring on its main measure | A human layout |

A short search found no study combining human wiring, survival needs and strong scrambled controls. **Do a full literature search before claiming to be first.** Parts of these papers were read only as summaries.

## 4. Groups

| Group | Brain wiring | Purpose |
|---|---|---|
| **A. Human** | One person's wiring | Main group |
| **B. Rewired** | A's wiring scrambled, keeping each region's number of connections and approximately its total strength | **Main comparison** |
| **C. Shuffled** | A's connections in random positions | Is the arrangement important at all? |
| **D. No recurrence** | No wiring between units | Is a brain network needed at all? |
| **E. Current rules** | Existing Genesis code | Reference only, not trained |

A–C use the same size, spectral radius, inputs and training budget. B can remove both the detailed pattern and the brain's preference for short connections. If A beats B, add a control that preserves connection length before explaining why.

## 5. Worlds

A separate experiment mode leaves the normal island unchanged.

- 20 adults per world, all from the same group.
- Births, old age, gifts, teaching, tool-making and the "Speak" box are **off**.
- Each run lasts 4,032 ticks (28 island days).
- Food grows in only **0.6% of the normal places**, but those places hold more, so total food stays about the same. Finding and remembering food is the challenge.

**Run one test world**

```powershell
cargo run --release -- --experiment 0.006 --seed 2001 --agents 20 --ticks 4032
```

**Calibration.** Group E's average survival score over 40 worlds (seeds 2001–2040) was 47%, with a range of 4–90%. Worlds differ a lot, so every group must be tested on the same worlds.

**Exhaustion has a cost.** In this mode only, tiredness above 90% reduces health. Without this, never resting would be a free advantage.

**Why food is concentrated instead of removed.** Measured before the exhaustion cost was added, over 12 worlds with food in 1% of places:

| Food design | No memory | Current rules | Knows every place |
|---|---:|---:|---:|
| Less food in total | 14% | 23% | 24% |
| Same total, fewer places | 27% | 59% | 98% |

When total food is cut, even perfect knowledge doesn't help, so no brain could stand out. The chosen design leaves room to improve. This shows that *knowledge* matters. Step 4 shows that the network's *choices* matter.

- Training, tuning and test worlds use separate seeds. Seeds 1001–1012 and 2001–2040 are already used for calibration, 5001–5020 for validation, and 100,000 upwards for training. Test seeds stay unused until the final run.

## 6. Training and computing budget

**To be revised.** Steering networks learn much faster from a teacher (section 8.1), so the final method and budget must be chosen again before step 8. The earlier plan was: train output weights with one evolution strategy, using identical settings for A–D. Starting budget: 50 generations × 32 candidates × 2 worlds = 3,200 runs per training **[pilot]**.

**People:** 9 for the pilot and the other 60 for the main study, chosen at random before any agent results exist.

| Part | Trainings | Core-hours |
|---|---:|---:|
| A and B: 60 people × 3 each | 360 | 205 |
| C: 60 people × 1 | 60 | 34 |
| D: shared by everyone | 20 | up to 11 |
| Size check, 68 units: 20 people × A and B | 40 | 14 |
| Size check, 448 units: 20 people × A and B | 40 | 49 |
| Size check, 1,000 units: 5 people × A and B | 10 | 43 |
| **Total** | **530** | **about 360** |

That is roughly **2.5 days** with all 6 cores fully used, excluding testing, failures and the pilot. These figures add separate timings of the island and a Python network. The pilot must measure the finished Rust version.

## 7. Measurements and analysis

**Primary outcome: survival score.** Total ticks lived by all agents divided by the maximum possible, averaged over 20 unseen worlds.

**Secondary outcomes:** survival in changed worlds such as a longer winter, learning speed, travel per meal, and empty food visits per meal.

- **Unit of analysis: the person (n = 60).** Average agents, worlds and trainings first. Counting them separately would exaggerate the evidence.
- **Main test:** two-sided paired t-test of A minus B at 0.05, with the difference, a 95% confidence interval and all 60 values plotted.
- **Sensitivity:** 60 people give 80% power for an effect of about 0.37 standard deviations of the paired differences.
- **"No difference":** a non-significant result is not proof. Choose the smallest difference that matters **[pilot]** and run an equivalence test.
- **Secondary tests:** Holm correction across the four outcomes.
- **Robustness:** shuffled input placement, a second spectral radius, and the size checks.

| Result | Conclusion |
|---|---|
| A better than B | Human layout helped in this task, beyond connection counts and strengths |
| A equivalent to B, both better than C | Connection counts and strengths may explain the benefit |
| A equivalent to B and C | No meaningful benefit found in this task |
| A worse than B | Human layout was a disadvantage here |
| Interval too wide | Inconclusive. Report it that way |

## 8. Steps and gates

| Step | Work | Gate |
|---|---|---|
| **1. Protect: done** | Git started. Scans moved to `data/mri/` | Passed. Brain Lab rebuilt identically |
| **2. Brain data: done** | File is in `data/connectomes/`, outside Git | Passed, with the limits in section 2 |
| **3. Harder world: done** | `--experiment` mode added | Passed. Group E scores 47%, results repeat exactly, and normal mode is unchanged |
| **4. Controller: done** | `src/controller.rs` and `src/train.rs` added | Passed. Trained 47%, untrained 3–4% (section 8.1) |
| **5. Make wiring matter: not passed yet** | The network now chooses every step, but wiring gives no clear benefit yet. Next: shorter trips, so the needed memory fits the network (section 8.1) | Trained networks with random wiring clearly beat the same networks without wiring |
| **6. Networks** | Build groups A–C | Tests confirm connection counts, strengths and spectral radius |
| **7. Pilot** | Run 9 people. Set every **[pilot]** value | Cost is affordable and scores avoid 0% and 100% |
| **8. Freeze** | Register the plan publicly, for example on OSF, and tag the code | Dated before the main run |
| **9. Main study** | Run once | All runs finish, or failures are reported |
| **10. Write** | 4–8 page paper with code and results | A supervisor or researcher has reviewed it |

If computing costs too much, reduce generations equally for every group before step 8. Don't reduce the number of people.

If step 5 fails, don't use brain data. If wiring has no effect at all, human and scrambled wiring will score the same whatever the truth is.

### 8.1 First results with random wiring

Three networks of 219 units, each trained for 50 generations and scored on the same 20 validation worlds:

| Network | Seed 1 | Seed 2 | Seed 3 | Average |
|---|---:|---:|---:|---:|
| Trained, with wiring | 46% | 46% | 48% | **47.0%** |
| Trained, without wiring | 48% | 47% | 46% | **46.8%** |
| Untrained, 10 per seed | 3% | 4% | 3% | 4% |
| Current rules | | | | 42% |

The difference between wiring and no wiring is 0.2 percentage points, with a standard error of 0.9 points across worlds.

**Two memory tests**

Both limit what the network senses. Each average covers three trainings of 50 generations, scored on the same 20 validation worlds.

| What the network senses | With wiring | Without wiring | Difference | Standard error |
|---|---:|---:|---:|---:|
| Present only: remembered places hidden | 48.0% | 48.6% | -0.6 points | 1.5 points |
| Glimpses: also, each other sense shown 1 step in 8 | 9.5% | 7.4% | +2.0 points | 3.2 points |

The standard error is across trainings. Three trainings per group can only show large effects.

- **Present only:** wiring gave no visible benefit, and hiding remembered places did not lower survival.
- **Glimpses:** inconclusive. The networks barely learned (5-15%, untrained 3%), so this version is too hard for 50 generations.

**Why the tests could not work.** The network only names a goal. When it chooses Food or Water, `resource_route` in `src/sim.rs` looks up the agent's remembered places and picks the route. If it finds none, the body explores on its own. Hiding remembered places from the senses did not take them away from the body, so these tests did not require the network to remember where things are.

**Steering test**

With `--view steer` the network chooses one of four directions or rest at every step. It senses its body, food and water within 3 steps, blocked ground and its own last step. Neither the network nor the body uses the agent's remembered places.

*Is memory worth having here?* Hand-written walkers with the same sight, on 20 calibration worlds:

| Walker | Survival |
|---|---:|
| No memory | 28% |
| Remembers a place for 15 steps | 39% |
| Remembers a place for good | 60% |

*Training.* Survival-only training reached 15-17% in 11-15 minutes. Steering networks therefore learn to copy a hand-written walker that remembers places. The teacher acts only in the first of 12 rounds and never in tests. A layer of 64 units was added between the network and its choices, because the output has to combine signals. The recurrent wiring stays fixed. The paper must state that networks learn from a teacher.

*Result.* Eight pairs, each pair with the same seed, scored on the 20 validation worlds:

| | With wiring | Without wiring | Difference |
|---|---:|---:|---:|
| Average survival | 25.2% | 24.1% | +1.1 points (95% range -0.4 to +2.7) |

**Gate not passed.** The range includes zero. Untrained networks score 3%.

**Likely reason.** In one trained pair, the network matched the teacher every time food or water was visible, but only 77% of the time (74% without wiring) when it had to return to a place out of sight. Half of those places were last seen more than 42 steps earlier. In a separate check, random wiring kept a clear record of the path for only about 10-15 steps.

**Next test**

1. Make trips shorter, for example with food and water closer together, until most returns need about 10-20 steps of memory.
2. Check with the hand-written walkers that a short memory is clearly better than none.
3. Repeat the eight pairs with new seeds.

Choose the task on this basis only, before any human wiring is tested, so the task is not picked to favour human brains. Settings were tuned on the validation worlds, so the final test needs unused worlds. Group E has a place memory that the networks do not have, and this must be stated.

**Repeat a run**

```powershell
cargo run --release -- --train brain.json --seed 1
cargo run --release -- --train no-wiring.json --seed 1 --radius 0
cargo run --release -- --train present.json --seed 1 --view present
cargo run --release -- --train glimpses.json --seed 1 --view glimpses
cargo run --release -- --train steer.json --seed 1 --view steer --generations 12
cargo run --release -- --train steer-no-wiring.json --seed 1 --view steer --generations 12 --radius 0
```

One survival training took 4–6 minutes, and one steering training under 2 minutes, on 5 of 12 processor threads.

## 9. Second study: real human neurons

This is where the extra SSD is useful. The [H01 dataset](https://pmc.ncbi.nlm.nih.gov/articles/PMC11718559/) maps about one cubic millimetre of real human cortex, with about 57,000 cells and 150 million synapses.

- **Size:** a [community project](https://huggingface.co/NathanRoll/h01-cortex-snn/blob/main/README.md) says it used about 32 GB of raw synapse files to build a network of 16,087 neurons. This is unofficial and must be checked against the official release.
- **Advantage:** real neuron-to-neuron wiring with direction.
- **Limits:** it is one small piece from one person. It has no hippocampus, hypothalamus or other regions, and many connections are cut at the edges.
- **Possible use:** test whether local human wiring helps **inside** a region, using samples of a few hundred neurons.

Start it only after the main study's pilot works. A result from one person's tissue cannot be generalized to all humans.

## 10. Publication and admission

- **Working title:** *Does human brain wiring provide a useful prior for foraging agents? A controlled comparison with matched rewired networks*
- **Order:** preprint, then a workshop or conference such as [ALIFE](https://alife.org/conferences/), then possibly a journal.
- **For applications:** public code, the registered plan, the preprint and a one-page summary.
- **Honesty:** state how AI tools were used. You should be able to explain every method here without help.
- **Find a supervisor before step 8.**

## 11. Later studies

**Surprise (first version built).** After training, each steering brain also learns to predict its next senses from its activity and its choice. Surprise is the size of the mistake. By default it only observes. First check with one brain and random wiring, on 60 agents in 3 worlds, during the first day:

| Shown to the agent | Agents above the limit | Same agents without it | Median surprise, 1 = limit |
|---|---:|---:|---:|
| Food everywhere | 100% | 10% | 3.4 |
| Food signal about 7 times too strong | 100% | 10% | 10.3 |
| Object that no sense detects | 10% | 10% | 0.2 |
| All surrounding food disappears | 100% | 85% | 3.2 (1.2 without) |

The limit was set so that 1% of moments in the check lives exceed it. In five new worlds, 3.2% did during the first two days, so it needs better calibration before use in a study. In the last row, the food was itself unusual, which explains the 85%. These numbers do not show that agents feel anything.

**Reactions to surprise (first version built).** With `--reaction`, surprise above the limit takes over the next two steps. The reactions are hand-written, not learned, and agents get used to repeated surprises. One steering brain, in 40 calibration worlds:

| Reaction | Survival | Difference from none (95% range across worlds) |
|---|---:|---:|
| None | 29.8% | |
| Stop and rest | 28.6% | -1.2 points (-4.9 to +2.5) |
| Move towards it | 28.6% | -1.2 points (-2.7 to +0.3) |
| Move away from it | 22.5% | -7.3 points (-10.1 to -4.5) |

Moving away is clearly worse for this brain, probably because surprises here are often food or water coming into view. Repeat this with more brains before drawing a general conclusion.

- **Does brain structure matter less when agents can teach each other?** This would use the island's families and teaching.
- **Can false beliefs become shared rituals?** This needs events the agents can't explain and a way to learn mistaken causes.
- **Can invention continue without a limit?** Today's 48 fixed tool designs stop progress early.
