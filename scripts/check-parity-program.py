"""Check ownership of the comparison rows and optionally index self-hosted evidence."""
import argparse
import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

TASKS = Path(__file__).resolve().parents[1] / "tasks"
MATRIX = TASKS / "reviews/2026-12-27-competitive-parity/matriz.html"
WORK = TASKS / "todo.md"
PRODUCT = {"T": "Temporal", "W": "Windmill", "D": "DBOS"}
OPEN = {"Parcial", "Planejado", "Desligado", "Sem equivalente"}
PACKAGE = re.compile(r"- \*\*(\d{2}\.\d+)\*\* .+ · `([TWD]\d{2}(?: [TWD]\d{2})*)`")


class Matrix(HTMLParser):
    def __init__(self):
        super().__init__()
        self.cases = {}

    def handle_starttag(self, tag, attrs):
        if tag != "tr":
            return
        row = dict(attrs)
        if not ({"id", "data-state", "data-group", "data-product"} & row.keys()):
            return
        case = row.get("id") or ""
        if not re.fullmatch(r"[TWD]\d{2}", case) or PRODUCT[case[0]] != row.get("data-product"):
            raise ValueError(f"invalid case or product: {case}")
        if case in self.cases:
            raise ValueError(f"duplicate case: {case}")
        group = row.get("data-group") or ""
        if row.get("data-state") == "Disponível" and group == "Preservar e testar":
            self.cases[case] = "00"
        elif row.get("data-state") in OPEN and re.fullmatch(r"(0[1-9]|1[0-5]) · .+", group):
            self.cases[case] = group[:2]
        else:
            raise ValueError(f"{case}: incompatible status and group")


def catalogue(html):
    parser = Matrix()
    parser.feed(html)
    parser.close()
    if not parser.cases:
        raise ValueError("empty comparison")
    return parser.cases


def assign(cases, work):
    assignments = {}
    packages = set()
    for line in work.splitlines():
        if not line.startswith("- **"):
            continue
        match = PACKAGE.fullmatch(line)
        if not match:
            raise ValueError(f"invalid package: {line}")
        package, identifiers = match.groups()
        if package in packages:
            raise ValueError(f"duplicate package: {package}")
        packages.add(package)
        for case in identifiers.split():
            if case in assignments or cases.get(case) != package[:2]:
                raise ValueError(f"{package}: duplicate, unknown or misplaced case {case}")
            assignments[case] = package
    missing = cases.keys() - assignments.keys()
    if missing:
        raise ValueError(f"unassigned: {' '.join(sorted(missing))}")
    return assignments


def evidence(cases, candidate, records):
    if not isinstance(records, list):
        raise ValueError("expected a JSON array of records")
    seen = set()
    for number, record in enumerate(records, 1):
        if not isinstance(record, dict):
            raise ValueError(f"invalid record {number}")
        for field in ("case", "edition", "reference", "spec", "command", "recovery", "report"):
            value = record.get(field)
            if not isinstance(value, str) or not value.strip():
                raise ValueError(f"record {number}: missing {field}")
        case = record["case"]
        if case not in cases or case in seen:
            raise ValueError(f"duplicate or unknown evidence: {case}")
        if (record.get("candidate") != candidate or record.get("self_hosted") is not True
                or record.get("result") != "pass"):
            raise ValueError(f"{case}: expected a self-hosted pass on {candidate}")
        seen.add(case)
    return seen


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", help="full commit hash of the candidate")
    parser.add_argument("--evidence", type=Path, help="JSON array of candidate results")
    args = parser.parse_args()
    if (args.candidate is None) != (args.evidence is None):
        parser.error("supply both --candidate and --evidence")
    if args.candidate is not None and not re.fullmatch(r"[0-9a-f]{40}", args.candidate):
        parser.error("expected a full commit hash")
    try:
        cases = catalogue(MATRIX.read_text(encoding="utf-8"))
        work = assign(cases, WORK.read_text(encoding="utf-8"))
        if set(cases.values()) != {f"{i:02}" for i in range(16)} or len(cases) != 225:
            raise ValueError("expected the 225 cases of the December comparison and all groups")
        regressions = sum(group == "00" for group in cases.values())
        print(f"plan: {len(work)} cases, {len(work) - regressions} gaps, "
              f"{regressions} regression checks, {len(set(work.values()))} packages")
        if args.evidence is None:
            return 0
        seen = evidence(cases, args.candidate, json.loads(args.evidence.read_text(encoding="utf-8")))
        print(f"candidate evidence records: {len(seen)}/{len(work)}")
        missing = sorted(cases.keys() - seen)
        if missing:
            print("missing records: " + " ".join(missing), file=sys.stderr)
            return 1
        return 0
    except (OSError, ValueError) as error:
        print(f"parity program: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
