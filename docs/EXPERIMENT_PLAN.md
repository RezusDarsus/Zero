# Experiment plan: does human brain wiring help simulated agents survive?

Version 2, 26 December 2026. Status: draft. Values marked **[pilot]** are set during the pilot and then frozen.

**Changed from version 1:** the main brain data is now the physical wiring of about 70 people instead of activity correlations from 28. The brain has 234 units instead of 100. The computing budget uses timings from this computer. A second study on real human neurons has been added.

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
| To confirm on opening | One network per person, and region counts of 83, 129, 234, 463 and 1,015 |

If the file has no individual networks, return to version 1's approach with the OpenNeuro scans.

### Size

**Main brain: 234 units, one per region.** Timings on this computer (Ryzen 5 7535HS, 6 cores), for 20 agents over 4,032 ticks on one core:

| Units per agent | Brain time per run | Use |
|---:|---:|---|
| 83 | 0.09 s | Size check |
| **234** | **0.33 s** | **Main study** |
| 463 | 1.1 s | Size check |
| 1,015 | 4.5 s | Small check, 5 people |
| 2,340 (10 per region) | 27 s | Not planned |

The island itself adds about 0.3 s per run.

**Why not 10 units per region?** MRI doesn't show wiring inside a region. Extra units would be our invention, cost about 80 times more, and add no human information.

### How it works

`state = tanh(input weights × senses + brain wiring × previous state)`

- The brain wiring stays **fixed**. Only the output weights are trained, so differences come from the wiring.
- **Senses:** hunger, thirst, fatigue, health, daylight, temperature, distance to visible food and water, and the best remembered food and water scores.
- **Choices:** seek food, seek water, rest, or explore.
- **Input placement:** each sense connects to a fixed set of regions, for example place memory to the hippocampus and visible food to the visual cortex. The placement is identical in every group.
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
- Food is reduced until group E reaches about 50% of the maximum survival score **[pilot]**. The present world is too easy: 14 baseline runs had 1 death in total.
- Training, tuning and test worlds use separate seeds. Test seeds stay unused until the final run.

## 6. Training and computing budget

Train output weights with one evolution strategy, using identical settings for A–D. Starting budget: 50 generations × 32 candidates × 2 worlds = 3,200 runs per training **[pilot]**.

**People:** 10 for the pilot and the other 60 for the main study, chosen at random before any agent results exist.

| Part | Trainings | Core-hours |
|---|---:|---:|
| A and B: 60 people × 3 each | 360 | 205 |
| C: 60 people × 1 | 60 | 34 |
| D: shared by everyone | 20 | up to 11 |
| Size check, 83 units: 20 people × A and B | 40 | 14 |
| Size check, 463 units: 20 people × A and B | 40 | 49 |
| Size check, 1,015 units: 5 people × A and B | 10 | 43 |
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
| **1. Protect** | Start Git. Move scans out of `target/`, where `cargo clean` would delete them, and update both Python scripts | Brain Lab rebuilds with the same numbers |
| **2. Brain data** | Download the 701 MB file and check its contents | Individual networks exist and look valid |
| **3. Harder world** | Add experiment mode and a food setting in `src/sim.rs` and `src/main.rs` | Group E scores 40–60%. Same seed gives the same result. Normal mode is unchanged |
| **4. Controller** | Add `src/controller.rs`, called from `update_agent` | A trained network clearly beats an untrained one |
| **5. Networks** | Build groups A–C | Tests confirm connection counts, strengths and spectral radius |
| **6. Pilot** | Run 10 people. Set every **[pilot]** value | Cost is affordable and scores avoid 0% and 100% |
| **7. Freeze** | Register the plan publicly, for example on OSF, and tag the code | Dated before the main run |
| **8. Main study** | Run once | All runs finish, or failures are reported |
| **9. Write** | 4–8 page paper with code and results | A supervisor or researcher has reviewed it |

If computing costs too much, reduce generations equally for every group before step 7. Don't reduce the number of people.

If step 4 fails, fix the task or training before using brain data.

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
- **Find a supervisor before step 7.**

## 11. Later studies

- **Does brain structure matter less when agents can teach each other?** This would use the island's families and teaching.
- **Can false beliefs become shared rituals?** This needs events the agents can't explain and a way to learn mistaken causes.
- **Can invention continue without a limit?** Today's 48 fixed tool designs stop progress early.
