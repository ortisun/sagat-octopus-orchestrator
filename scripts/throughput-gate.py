#!/usr/bin/env python3
"""Calibrate and compare paired release measurements for Requirement 052-030."""
import argparse
import json
import math
import random
import re
import statistics
import sys
from pathlib import Path

RESAMPLES = 10_000
SEED = 52


def read_pairs(root, count):
    """Read adjacent A B then B A runs, always returning (base, candidate)."""
    pairs, commits = [], {}
    if len(list(root.glob("*.json"))) != 2 * count:
        raise ValueError(f"expected exactly {2 * count} measurements")
    for i in range(count):
        rates = {}
        for j, side in enumerate("BA" if i % 2 else "AB"):
            path = root / f"{2 * i + j + 1:02}-{side}.json"
            data = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(data, dict) or "error" in data:
                raise ValueError(f"{path.name}: timeout or measurement failure")
            expected = dict(mode="gate", runs=1000, transitions=3000, workers=16, replicas=1)
            if any(type(data.get(k)) is not type(v) or data[k] != v for k, v in expected.items()):
                raise ValueError(f"{path.name}: invalid gate configuration")
            profile = data.get("environment")
            if not isinstance(profile, str) or "Build profile of the test process and the services: release" not in profile:
                raise ValueError(f"{path.name}: release profile required")
            commit = data.get("commit")
            if (not isinstance(commit, str) or not re.fullmatch("[0-9a-f]{40}", commit)
                    or commits.setdefault(side, commit) != commit):
                raise ValueError(f"{path.name}: inconsistent build identity")
            rate, elapsed = data.get("transitions_per_second"), data.get("elapsed_us")
            if (type(rate) not in (int, float) or not math.isfinite(rate) or rate <= 0
                    or type(elapsed) is not int or elapsed <= 0
                    or abs(3_000_000_000 / rate - elapsed) > 1):
                raise ValueError(f"{path.name}: invalid throughput or elapsed time")
            rates[side] = rate
        pairs.append((rates["A"], rates["B"]))
    if commits["A"] == commits["B"]:
        raise ValueError("two distinct builds required")
    return pairs


def regression(pairs, threshold):
    differences = [a - b for a, b in pairs]
    signs = {6: 6, 10: 9}[len(pairs)]
    return sum(d > 0 for d in differences) >= signs and statistics.median(differences) > threshold


def pilot(pairs):
    if len(pairs) != 30:
        raise ValueError("pilot requires 30 pairs")
    sd = statistics.stdev(a - b for a, b in pairs)
    rng = random.Random(SEED)
    report = dict(sd=sd, pairs=None, seed=SEED, resamples=RESAMPLES)
    for name, size, factor in [("six", 6, 1.425), ("ten", 10, 0.995)]:
        threshold = factor * sd
        false_positives = detected = 0
        for _ in range(RESAMPLES):
            sample = rng.choices(pairs, k=size)
            false_positives += regression(sample, threshold)
            detected += regression([(a, 0.85 * b) for a, b in sample], threshold)
        power = detected / RESAMPLES
        report[name] = dict(threshold=threshold, power=power, false_positive_rate=false_positives / RESAMPLES)
        if report["pairs"] is None and power >= 0.8:
            report["pairs"] = size
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("pilot").add_argument("directory", type=Path)
    compare = commands.add_parser("compare")
    compare.add_argument("directory", type=Path)
    compare.add_argument("--pilot", type=Path, required=True)
    args = parser.parse_args()
    try:
        calibration = pilot(read_pairs(args.directory if args.command == "pilot" else args.pilot, 30))
        if args.command == "pilot":
            print(json.dumps(calibration, indent=2, allow_nan=False))
            return 0
        count = calibration["pairs"]
        if count is None:
            raise ValueError("a 15% loss is undetectable on this runner")
        threshold = calibration["six" if count == 6 else "ten"]["threshold"]
        pairs = read_pairs(args.directory, count)
        slower = regression(pairs, threshold)
        print(json.dumps(dict(regression=slower, threshold=threshold, pairs=pairs,
                              median_loss=statistics.median(a - b for a, b in pairs)), allow_nan=False))
        return int(slower)
    except (OSError, ValueError, OverflowError) as error:
        print(f"throughput measurement refused: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
