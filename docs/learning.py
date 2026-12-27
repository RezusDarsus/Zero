"""Run from the repository root after cargo build --release --locked."""
import csv
import json
import os
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

MODES = ("no-recall", "individual", "decay", "peers", "full")


def trial(pair):
    mode, seed = pair
    binary = "target/release/project-genesis" + (".exe" if os.name == "nt" else "")
    data = json.loads(subprocess.check_output(
        [binary, "--agents", "30", "--ticks", "4320", "--seed", str(seed)],
        env=dict(os.environ, ZERO_LEARNING=mode)))
    assert data["condition"] == mode and data["tick"] == 4320
    stats = data["society"]
    return dict(mode=mode, seed=seed, living_founders=data["living_founders"],
                population=data["population"], births=stats["births"], deaths=stats["deaths"],
                meals=data["meals"], distance_m=data["distance_m"],
                meals_per_km=round(1000 * data["meals"] / data["distance_m"], 4),
                lessons=stats["lessons"], craft_lessons=data["culture"]["lessons"],
                cross_generation_craft=data["culture"]["intergenerational_lessons"],
                recall_trips=data["recall_trips"])


if __name__ == "__main__":
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(trial, [(m, s) for m in MODES for s in range(11, 21)]))
    with Path(__file__).with_suffix(".csv").open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
