#!/usr/bin/env python3
"""Plan, run, and assess the local hot-path dispatch campaign."""

import argparse
import json
import math
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path


MODES = ("baseline", "bound", "spread")
POLLERS = (2, 8)
REPETITIONS = 5
WINDOW_SECONDS = 180


def positive_integer(text):
    value = int(text)
    if value <= 0:
        raise argparse.ArgumentTypeError("use a positive integer")
    return value


def rates(text):
    try:
        values = [positive_integer(value.strip()) for value in text.split(",")]
    except (ValueError, argparse.ArgumentTypeError) as error:
        raise argparse.ArgumentTypeError("rates must be comma-separated positive integers") from error
    if values != sorted(set(values)) or len(values) < 2:
        raise argparse.ArgumentTypeError("rates must contain at least two increasing unique values")
    return values


def dump_new(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("x", encoding="utf-8") as stream:
        json.dump(value, stream, indent=2, allow_nan=False)
        stream.write("\n")


def planned_run(stage, rate, dispatch, pollers, repetition):
    identifier = f"{stage}-{dispatch}-{pollers}p-{rate}r-{repetition:02}"
    return {
        "id": identifier,
        "stage": stage,
        "rate": rate,
        "dispatch": dispatch,
        "pollers_per_replica": pollers,
        "repetition": repetition,
        "sample": f"samples/{identifier}.json",
        "report": f"reports/{identifier}.md",
        "log": f"logs/{identifier}.log",
    }


def make_manifest(offered_rates, target_rate=None):
    runs = [planned_run("ceiling", rate, "baseline", 8, 1) for rate in offered_rates]
    if target_rate is not None:
        runs.extend(matched_runs(target_rate))
    return {
        "schema": 1,
        "window_seconds": WINDOW_SECONDS,
        "rates": offered_rates,
        "target_rate": target_rate,
        "runs": runs,
        "limits": [
            "The fixture uses one tenant and one external activity per run.",
            "It does not measure script execution or cross-process wake latency.",
            "A local result does not qualify the free standard runner required by feature 052.",
        ],
    }


def matched_runs(target_rate):
    return [
        planned_run("matched", target_rate, dispatch, pollers, repetition)
        for pollers in POLLERS
        for dispatch in MODES
        for repetition in range(1, REPETITIONS + 1)
    ]


def plan(args):
    root = args.directory.resolve()
    if root.exists():
        raise ValueError(f"{root}: already exists")
    root.mkdir(parents=True)
    for child in ("samples", "reports", "logs", "failures"):
        (root / child).mkdir()
    dump_new(root / "manifest.json", make_manifest(args.rates))
    print(root / "manifest.json")


def read_manifest(root):
    data = json.loads((root / "manifest.json").read_text(encoding="utf-8"))
    if not isinstance(data, dict) or data.get("schema") != 1 or data.get("window_seconds") != WINDOW_SECONDS:
        raise ValueError("unsupported campaign manifest")
    offered = data.get("rates")
    target = data.get("target_rate")
    if (not isinstance(offered, list) or len(offered) < 2
            or any(type(rate) is not int or rate <= 0 for rate in offered)
            or offered != sorted(set(offered))
            or (target is not None and (type(target) is not int or target <= 0))):
        raise ValueError("invalid campaign rates")
    if data != make_manifest(offered, target):
        raise ValueError("the manifest does not match the planned runs")
    for folder in ("samples", "reports", "logs", "failures"):
        if (root / folder).is_symlink():
            raise ValueError("campaign folders must not be symbolic links")
    for item in data["runs"]:
        if any((root / item[field]).is_symlink() for field in ("sample", "report", "log")):
            raise ValueError("campaign outputs must not be symbolic links")
    return data


def replace_manifest(path, value):
    temporary = path.with_suffix(".json.new")
    if temporary.exists():
        raise ValueError(f"stale manifest update exists: {temporary}")
    with temporary.open("x", encoding="utf-8") as stream:
        json.dump(value, stream, indent=2, allow_nan=False)
        stream.write("\n")
    temporary.replace(path)


def runner_command(runner):
    return [sys.executable, str(runner)] if runner.suffix == ".py" else [str(runner)]


def run_campaign(args):
    root = args.directory.resolve()
    manifest = read_manifest(root)
    pending = []
    for item in manifest["runs"]:
        sample = root / item["sample"]
        failure = root / "failures" / f"{item['id']}.json"
        if not sample.exists() and not failure.exists():
            pending.append(item)
    selected = pending[: args.limit] if args.limit else pending
    for item in selected:
        sample = root / item["sample"]
        report = root / item["report"]
        log = root / item["log"]
        environment = os.environ.copy()
        environment.update(
            SAGAT_PERF_SCENARIOS="step_transitions_per_second",
            SAGAT_PERF_TRANSITION_MODE="open",
            SAGAT_PERF_TRANSITION_JSON=str(sample),
            SAGAT_PERF_START_RATE=str(item["rate"]),
            SAGAT_PERF_TRANSITION_SECONDS=str(WINDOW_SECONDS),
            SAGAT_PERF_POLLERS_PER_REPLICA=str(item["pollers_per_replica"]),
            SAGAT_PERF_DISPATCH=item["dispatch"],
            SAGAT_PERF_REPORT=str(report),
        )
        if report.exists():
            raise ValueError(f"incomplete run already has a report: {report}")
        with log.open("x", encoding="utf-8") as stream:
            completed = subprocess.run(
                runner_command(args.runner.resolve()),
                cwd=Path(__file__).resolve().parents[1],
                env=environment,
                stdout=stream,
                stderr=subprocess.STDOUT,
            )
        if completed.returncode != 0 or not sample.exists():
            failure = root / "failures" / f"{item['id']}.json"
            dump_new(
                failure,
                {
                    "run": item["id"],
                    "returncode": completed.returncode,
                    "sample_written": sample.exists(),
                    "log": item["log"],
                },
            )
            print(f"failed {item['id']}: {failure}", file=sys.stderr)
            return 1
        print(f"measured {item['id']}: {sample}")
    if not selected:
        print("campaign has no pending runs")
    return 0


def integer(data, name, minimum=0):
    value = data.get(name)
    if type(value) is not int or value < minimum:
        raise ValueError(f"{name}: invalid integer")
    return value


def finite(data, name, positive=False):
    value = data.get(name)
    if type(value) not in (int, float) or not math.isfinite(value) or (positive and value <= 0):
        raise ValueError(f"{name}: invalid number")
    return float(value)


def integer_list(data, name, length=None):
    value = data.get(name)
    if not isinstance(value, list) or any(type(item) is not int or item < 0 for item in value):
        raise ValueError(f"{name}: invalid integer list")
    if length is not None and len(value) != length:
        raise ValueError(f"{name}: expected {length} entries")
    return value


def validate_sample(data, expected=None):
    if not isinstance(data, dict) or "error" in data:
        raise ValueError("measurement failure")
    if data.get("mode") != "open":
        raise ValueError("open measurement required")
    commit = data.get("commit")
    if not isinstance(commit, str) or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("invalid commit identity")
    environment = data.get("environment")
    if (
        not isinstance(environment, str)
        or "Build profile of the test process and the services: release" not in environment
    ):
        raise ValueError("release profile and environment required")
    rate = integer(data, "arrival_rate", 1)
    seconds = integer(data, "window_seconds", 1)
    if seconds != WINDOW_SECONDS:
        raise ValueError("the sustained window must be 180 seconds")
    runs = integer(data, "runs", 1)
    if runs != rate * seconds:
        raise ValueError("runs do not cover the arrival window")
    if integer(data, "replicas", 1) != 2 or integer(data, "tenant_count", 1) != 1:
        raise ValueError("two replicas and one tenant required")
    workers = integer(data, "workers", 1)
    if workers not in (4, 16):
        raise ValueError("two or eight pollers per replica required")
    if integer(data, "transitions", 1) != runs or integer(data, "activities_per_run", 1) != 1:
        raise ValueError("one verified transition per run required")
    elapsed = integer(data, "elapsed_us", 1)
    integer(data, "wall_us", 1)
    throughput = finite(data, "transitions_per_second", positive=True)
    if abs(runs * 1_000_000 / throughput - elapsed) > 1:
        raise ValueError("throughput and elapsed time disagree")
    accepted = integer_list(data, "accepted_by_second", seconds)
    chains = integer_list(data, "chains_by_second", seconds)
    integer_list(data, "accepted_us", runs)
    lateness = integer_list(data, "arrival_lateness_us", runs)
    chain_end = integer_list(data, "chain_end_us", runs)
    integer_list(data, "logical_poll_us")
    integer_list(data, "complete_us")
    dispatch = data.get("dispatch")
    if not isinstance(dispatch, dict) or dispatch.get("mode") not in MODES:
        raise ValueError("invalid dispatch measurement")
    if integer(dispatch, "leased", 1) != runs:
        raise ValueError("dispatch leases do not cover the runs")
    statements = integer(dispatch, "statements", 1)
    integer(dispatch, "poll_statements", 1)
    for name in ("bounded", "refetched", "spread", "fetched", "probed", "opened"):
        integer(dispatch, name)
    for name in ("statements_per_lease", "probes_per_lease"):
        finite(dispatch, name, positive=True)
    if abs(statements / runs - dispatch["statements_per_lease"]) > 1 / runs:
        raise ValueError("statements per lease disagree with their counters")
    if abs(dispatch["probed"] / runs - dispatch["probes_per_lease"]) > 1 / runs:
        raise ValueError("probes per lease disagree with their counters")
    if expected:
        if rate != expected["rate"] or dispatch["mode"] != expected["dispatch"]:
            raise ValueError("sample does not match its manifest entry")
        if workers != expected["pollers_per_replica"] * 2:
            raise ValueError("sample has the wrong poller count")
    backlog = []
    accepted_total = completed_total = 0
    for offered, completed in zip(accepted, chains):
        accepted_total += offered
        completed_total += completed
        if completed_total > accepted_total:
            raise ValueError("completion precedes its accepted run")
        backlog.append(accepted_total - completed_total)
    scheduled = accepted == [rate] * seconds
    drained_in_window = sum(chains) == runs
    return {
        "rate": rate,
        "pollers_per_replica": workers // 2,
        "dispatch": dispatch["mode"],
        "sustained": scheduled and drained_in_window,
        "generator_limited": not scheduled,
        "server_unsustained": scheduled and not drained_in_window,
        "arrivals_kept_schedule": scheduled,
        "completed_in_window": drained_in_window,
        "maximum_backlog": max(backlog, default=0),
        "maximum_arrival_lateness_us": max(lateness, default=0),
        "drain_us": max(0, max(chain_end, default=0) - seconds * 1_000_000),
        "transitions_per_second": throughput,
        "statements_per_lease": float(dispatch["statements_per_lease"]),
        "probes_per_lease": float(dispatch["probes_per_lease"]),
        "commit": commit,
        "environment": environment,
        "repetition": data.get("campaign_repetition"),
    }


def analyze_ceiling(samples):
    observations = [validate_sample(sample) for sample in samples]
    if len({row["commit"] for row in observations}) != 1:
        raise ValueError("ceiling samples must use one build")
    by_rate = {}
    for observation in observations:
        rate = observation["rate"]
        if rate in by_rate:
            raise ValueError("one ceiling observation per rate required")
        by_rate[rate] = observation
    ordered = [by_rate[rate] for rate in sorted(by_rate)]
    passing = [row["rate"] for row in ordered if row["sustained"]]
    highest = max(passing) if passing else None
    after_highest = [row for row in ordered if highest is not None and row["rate"] > highest]
    upper = after_highest[0] if after_highest else None
    no_generator_limit = not any(row["generator_limited"] for row in ordered)
    monotonic = not any(
        row["server_unsustained"]
        and any(later["sustained"] for later in ordered[index + 1 :])
        for index, row in enumerate(ordered)
    )
    bracketed = bool(
        upper is not None
        and upper["server_unsustained"]
        and no_generator_limit
        and monotonic
    )
    return {
        "commit": ordered[0]["commit"] if ordered else None,
        "observations": ordered,
        "highest_measured_sustained_rate": highest,
        "maximum_sustained_rate": highest if bracketed else None,
        "conservative_sustained_rate_estimate": highest if bracketed else None,
        "estimate_kind": "highest measured passing step with a server-limited upper bracket"
        if bracketed
        else "lower bound or inconclusive",
        "upper_bracket_rate": upper["rate"] if bracketed else None,
        "bracketed": bracketed,
        "generator_limited": not no_generator_limit,
        "monotonic": monotonic,
        "eighty_percent_rate": math.floor(highest * 0.8) if highest is not None else None,
    }


def summary(values):
    return {
        "minimum": min(values),
        "median": statistics.median(values),
        "maximum": max(values),
        "range": max(values) - min(values),
    }


def analyze_matched(samples, target_rate):
    observations = [validate_sample(sample) for sample in samples]
    if len({row["commit"] for row in observations}) != 1:
        raise ValueError("matched samples must use one build")
    groups = {}
    for row in observations:
        if row["rate"] != target_rate or not row["sustained"]:
            raise ValueError("matched runs must be sustained at the target rate")
        groups.setdefault((row["pollers_per_replica"], row["dispatch"]), []).append(row)
    configurations = []
    expected = {(pollers, mode) for pollers in POLLERS for mode in MODES}
    if set(groups) != expected:
        raise ValueError("matched campaign requires both poller counts and every dispatch mode")
    for key in sorted(groups):
        rows = groups[key]
        if len(rows) != REPETITIONS:
            raise ValueError("matched campaign requires five repetitions per configuration")
        repetitions = {row["repetition"] for row in rows}
        if repetitions != set(range(1, REPETITIONS + 1)):
            raise ValueError("matched campaign repetitions must be numbered one through five")
        configurations.append(
            {
                "pollers_per_replica": key[0],
                "dispatch": key[1],
                "transitions_per_second": summary([row["transitions_per_second"] for row in rows]),
                "statements_per_lease": summary([row["statements_per_lease"] for row in rows]),
                "probes_per_lease": summary([row["probes_per_lease"] for row in rows]),
                "maximum_backlog": summary([row["maximum_backlog"] for row in rows]),
                "maximum_arrival_lateness_us": summary(
                    [row["maximum_arrival_lateness_us"] for row in rows]
                ),
            }
        )
    indexed = {(row["pollers_per_replica"], row["dispatch"]): row for row in configurations}
    comparisons = []
    for pollers in POLLERS:
        base = indexed[(pollers, "baseline")]
        for mode in ("bound", "spread"):
            candidate = indexed[(pollers, mode)]
            throughput_noise = max(
                base["transitions_per_second"]["range"],
                candidate["transitions_per_second"]["range"],
            )
            throughput_loss = (
                base["transitions_per_second"]["median"]
                - candidate["transitions_per_second"]["median"]
            )
            statement_noise = max(
                base["statements_per_lease"]["range"],
                candidate["statements_per_lease"]["range"],
            )
            statement_gain = (
                base["statements_per_lease"]["median"]
                - candidate["statements_per_lease"]["median"]
            )
            probe_noise = max(
                base["probes_per_lease"]["range"],
                candidate["probes_per_lease"]["range"],
            )
            probe_gain = (
                base["probes_per_lease"]["median"]
                - candidate["probes_per_lease"]["median"]
            )
            if throughput_loss > throughput_noise:
                throughput_status = "lower"
            elif throughput_loss < -throughput_noise:
                throughput_status = "higher"
            elif throughput_loss == 0 and throughput_noise == 0:
                throughput_status = "unchanged"
            else:
                throughput_status = "inconclusive_within_range"
            no_fall = throughput_status in ("higher", "unchanged")
            criterion_005 = (
                candidate["probes_per_lease"]["maximum"] <= 4
                and statement_gain > statement_noise
                and probe_gain > probe_noise
                and no_fall
            )
            comparisons.append(
                {
                    "pollers_per_replica": pollers,
                    "candidate": mode,
                    "probe_cap_met": candidate["probes_per_lease"]["maximum"] <= 4,
                    "probes_reduced_beyond_range": probe_gain > probe_noise,
                    "statements_reduced_beyond_range": statement_gain > statement_noise,
                    "throughput_did_not_fall": no_fall,
                    "throughput_status": throughput_status,
                    "success_criterion_005": criterion_005,
                    "qualifies_for_retention": False,
                    "retention_pending": (
                        "Measure the candidate maximum sustained rate or ready-to-lease p99; "
                        "this 80% dispatch sample proves neither retention signal in Success criterion 052-008."
                    ),
                }
            )
    return {
        "commit": observations[0]["commit"] if observations else None,
        "configurations": configurations,
        "comparisons": comparisons,
    }


def load_samples(root, manifest, stage):
    loaded = []
    failures = []
    for item in manifest["runs"]:
        if item["stage"] != stage:
            continue
        path = root / item["sample"]
        failure = root / "failures" / f"{item['id']}.json"
        if failure.exists():
            failures.append(json.loads(failure.read_text(encoding="utf-8")))
            continue
        if not path.exists():
            raise ValueError(f"missing sample {item['id']}")
        data = json.loads(path.read_text(encoding="utf-8"))
        data["campaign_repetition"] = item["repetition"]
        validate_sample(data, item)
        loaded.append(data)
    if failures:
        raise ValueError(f"campaign has {len(failures)} failed run(s)")
    return loaded


def analyze(args):
    root = args.directory.resolve()
    manifest = read_manifest(root)
    ceiling = analyze_ceiling(load_samples(root, manifest, "ceiling"))
    if ceiling["eighty_percent_rate"] != manifest["target_rate"]:
        raise ValueError(
            "target rate is not 80% of the highest measured sustained baseline rate"
        )
    matched = analyze_matched(
        load_samples(root, manifest, "matched"), manifest["target_rate"]
    )
    if ceiling["commit"] != matched["commit"]:
        raise ValueError("ceiling and matched runs must use the same build")
    report = {
        "ceiling": ceiling,
        "matched": matched,
        "limits": manifest["limits"],
        "qualification": (
            "local_only" if ceiling["bracketed"] else "unbracketed_ceiling"
        ),
    }
    output = args.output.resolve() if args.output else root / "analysis.json"
    dump_new(output, report)
    print(output)


def match(args):
    root = args.directory.resolve()
    manifest = read_manifest(root)
    if manifest.get("target_rate") is not None or any(
        item["stage"] == "matched" for item in manifest["runs"]
    ):
        raise ValueError("matched runs are already planned")
    ceiling = analyze_ceiling(load_samples(root, manifest, "ceiling"))
    if not ceiling["bracketed"]:
        raise ValueError(
            "ceiling needs a higher server-limited sample; a generator miss is inconclusive"
        )
    target = ceiling["eighty_percent_rate"]
    if not target:
        raise ValueError("80 percent of the measured ceiling is not a positive integer rate")
    manifest["target_rate"] = target
    manifest["runs"].extend(matched_runs(target))
    replace_manifest(root / "manifest.json", manifest)
    print(f"matched target: {target} runs/s")


def parser():
    command = argparse.ArgumentParser(description=__doc__)
    subcommands = command.add_subparsers(dest="command", required=True)
    make = subcommands.add_parser("plan", help="create a fresh campaign directory")
    make.add_argument("directory", type=Path)
    make.add_argument("--rates", type=rates, required=True)
    matched = subcommands.add_parser(
        "match", help="derive the 80 percent target from a completed bracketed ceiling"
    )
    matched.add_argument("directory", type=Path)
    execute = subcommands.add_parser("run", help="run pending samples one fresh database at a time")
    execute.add_argument("directory", type=Path)
    execute.add_argument(
        "--runner",
        type=Path,
        default=Path("tests/performance/scalability-ha/run.sh"),
    )
    execute.add_argument("--limit", type=positive_integer)
    assess = subcommands.add_parser("analyze", help="validate complete samples and write an analysis")
    assess.add_argument("directory", type=Path)
    assess.add_argument("--output", type=Path)
    return command


def main():
    args = parser().parse_args()
    try:
        if args.command == "plan":
            plan(args)
            return 0
        if args.command == "run":
            return run_campaign(args)
        if args.command == "match":
            match(args)
            return 0
        analyze(args)
        return 0
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(f"hot-path campaign refused: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
