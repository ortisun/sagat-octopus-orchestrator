#!/usr/bin/env python3
"""Report where the documents depart from the documentation standard.

The standard is ``docs/contributing/documentation-standard.md``; the rules for a feature's
folder are in ``docs/contributing/specification-standard.md``. This tool reads every page under
``docs/`` and prints one line for each thing that does not follow them.

Two kinds of finding:

* an **error** is something a reader hits: a link that leads nowhere, a page its folder's index
  does not list, a folder with no index;
* a **note** is a matter of form: a missing field of the front matter, a title that differs
  from the first heading, a summary that is too long, a record whose name does not start with
  its day, a specification over its budget, an identifier built from a letter and a number.

It reports and refuses nothing: it ends with 0 whatever it found. With ``--strict`` it ends
with 1 when it found an error (notes never fail a run). ``--write`` first writes the two
generated pages again: ``docs/specs/README.md`` (the features and their state) and
``docs/project/timeline.md`` (every record under its day).

    python3 scripts/check-docs.py [--strict] [--write] [--root DIR] [path ...]

A ``path`` limits the report to the pages under it (``docs/guide/workers``); every page is
still read, because an index and a link are judged against the whole.
"""

import argparse
import os
import re
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path

LIVING = ("concept", "guide", "tutorial", "reference", "runbook", "plan", "standard")
RECORDS = ("brief", "specification", "design", "decision", "record")
KINDS = (*LIVING, *RECORDS, "index", "template")
STATUSES = {
    "specification": ("draft", "approved", "building", "built", "withdrawn"),
    "decision": ("proposed", "accepted", "superseded", "withdrawn"),
}
NUMBERED = ("specification", "design", "decision")
NO_SUMMARY = ("record", "decision")
FOLDER_OF = {
    "decision": "adr",
    "brief": "project/briefs",
    "record": "verification",
}
SUMMARY_LENGTH = 200
# The budgets of the specification standard, for the documents written under it.
BUDGET_FROM = "2026-12-11"
WORD_BUDGET = {"specification": 1500, "design": 5000}
STEP_BUDGET = 30
SPECS = "specs"
SPECS_INDEX = "specs/README.md"
TIMELINE = "project/timeline.md"
GENERATED = (SPECS_INDEX, TIMELINE)
# Files under docs/ that are not pages: contracts and the evidence a feature keeps beside them.
NOT_PAGES = re.compile(r"^specs/[^/]+/(contracts|evidence|assets|design|examples)/")
# Reference pages that the `contract_developer_experience` test writes from the code, byte for byte.
WRITTEN_BY_A_TEST = ("reference/api.md", "reference/cli.md", "reference/workflow-document.md")
_FEATURE_FOLDER = re.compile(r"specs/\d{3}-[a-z0-9-]+")

_DAY = re.compile(r"\d{4}-\d{2}-\d{2}")
_FENCE = re.compile(r"^(```|~~~).*?^\1[^\n]*$", re.M | re.S)
_CODE = re.compile(r"`[^`\n]*`")
_QUOTED = re.compile(r"\"[^\"\n]*\"|“[^”\n]*”")
_LINK = re.compile(r"\]\(([^)\s]+)\)")
_DEFINITION = re.compile(r"^\[[^\]]+\]:\s+(\S+)", re.M)
_MARKS = re.compile(r"\[([^\]]+)\]\([^)]*\)")
_STEP = re.compile(r"^\s*\d+\.\s+\[[ xX]\]", re.M)
# An identifier built from a letter and a number: T041-18, FR-022-035, D1810, OD-2026-11-05-1,
# ADR-0097, US02. Names the world uses (HTTP/2, S3, UTF-8, RFC 8785, ISO 8601) do not match.
_LETTER_NUMBER = re.compile(
    r"(?<![\w/.-])("
    r"(?:FR|SC|NFR|ADR|OD|CHK|CUJ)-\d[\d-]*"
    r"|T\d{3}-\d+[a-z]?"
    r"|[DGO]\d{3}-\d+"
    r"|[DGO]\d{3,4}"
    r"|US\d{2}"
    r")(?![\w-])"
)


@dataclass(frozen=True, slots=True)
class Page:
    """One page: its path under ``docs/``, the fields of its front matter and its text."""

    path: str
    fields: dict[str, str]
    body: str

    @property
    def kind(self) -> str:
        return self.fields.get("type", "")


@dataclass(frozen=True, slots=True)
class Finding:
    path: str
    message: str
    error: bool = False


def front_matter(text: str) -> tuple[dict[str, str] | None, str]:
    """The fields of a page's front matter and the text after it. A page without the block
    gives ``None``. A value is taken as written, without the quotes around it."""
    if not text.startswith("---\n"):
        return None, text
    end = text.find("\n---\n", 4)
    if end < 0:
        return None, text
    fields: dict[str, str] = {}
    for line in text[4:end].splitlines():
        name, found, value = line.partition(":")
        if not found or not name.strip():
            continue
        value = value.strip()
        if len(value) > 1 and value[0] == value[-1] == '"':
            value = value[1:-1].replace('\\"', '"').replace("\\\\", "\\")
        fields[name.strip()] = value
    return fields, text[end + 5 :]


def read_pages(docs: Path) -> list[Page]:
    found: list[Page] = []
    for file in sorted(docs.rglob("*.md")):
        path = file.relative_to(docs).as_posix()
        if NOT_PAGES.match(path):
            continue
        fields, body = front_matter(file.read_text(encoding="utf-8"))
        found.append(Page(path, fields or {}, body))
    return found


def plain(text: str) -> str:
    """A heading or a title without its marks of emphasis, code and links."""
    return re.sub(r"\s+", " ", re.sub(r"[*`]", "", _MARKS.sub(r"\1", text))).strip()


def first_heading(body: str) -> str:
    for line in _FENCE.sub("", body).splitlines():
        if line.startswith("# "):
            return plain(line[2:])
    return ""


def prose(body: str) -> str:
    """The text of a page without what is not judged: code, quotations and link targets."""
    text = _CODE.sub("", _FENCE.sub("", body))
    text = re.sub(r"\]\([^)\s]+\)", "]", text)
    return _QUOTED.sub("", text)


def links_of(body: str) -> list[str]:
    """The targets of the links of a page that lead to a file: no address of the web, no
    anchor of the page itself, and nothing inside code."""
    text = _CODE.sub("", _FENCE.sub("", body))
    targets = [*_LINK.findall(text), *_DEFINITION.findall(text)]
    return [
        target.partition("#")[0]
        for target in targets
        if not re.match(r"[a-z][a-z0-9+.-]*:", target) and not target.startswith("#")
    ]


def _resolved(page: str, target: str) -> str:
    """Where a link of a page leads, as a path from ``docs/`` (it may start with ``..``)."""
    return os.path.normpath(os.path.join(os.path.dirname(page), target)).replace(os.sep, "/")


def primaries(pages: list[Page]) -> dict[str, Page]:
    """For each feature folder, the document that carries the feature's state: its
    specification, or its design when the feature was written before the two were separate."""
    found: dict[str, Page] = {}
    for name in ("design.md", "spec.md"):
        for page in pages:
            folder, _, file = page.path.rpartition("/")
            if file == name and _FEATURE_FOLDER.fullmatch(folder):
                found[folder] = page
    return found


def front_matter_notes(page: Page, primary: bool = False) -> list[str]:
    fields = page.fields
    if page.path in WRITTEN_BY_A_TEST:
        return []
    if not fields:
        return ["has no front matter"]
    found: list[str] = []
    kind = page.kind
    required = ["title", "type", "area", "date"]
    if kind not in NO_SUMMARY:
        required.append("summary")
    if kind in NUMBERED:
        required.append("number")
    if kind == "decision" or primary:
        required.append("status")
    found += [f"front matter has no `{name}`" for name in required if not fields.get(name)]
    if kind and kind not in KINDS:
        found.append(f"type `{kind}` is not a kind of page")
    statuses = STATUSES["decision" if kind == "decision" else "specification"]
    if fields.get("status") and (kind not in ("decision", "specification", "design") or fields["status"] not in statuses):
        found.append(f"status `{fields['status']}` is not one of a {kind or 'page'}")
    if fields.get("date") and not _DAY.fullmatch(fields["date"]):
        found.append(f"date `{fields['date']}` is not a day written as 2026-12-11")
    heading = first_heading(page.body)
    if fields.get("title") and plain(fields["title"]) != heading:
        found.append(f"title differs from the first heading (`{heading}`)")
    summary = fields.get("summary", "")
    if len(summary) > SUMMARY_LENGTH:
        found.append(f"summary has {len(summary)} characters, more than {SUMMARY_LENGTH}")
    if summary.startswith("This page"):
        found.append("summary begins with `This page`")
    return found


def place_notes(page: Page) -> list[str]:
    found: list[str] = []
    folder, _, name = page.path.rpartition("/")
    kind = page.kind
    wanted = FOLDER_OF.get(kind)
    if wanted and folder != wanted and not folder.startswith(f"{SPECS}/"):
        found.append(f"a {kind} belongs in `{wanted}/`")
    if kind in ("specification", "design") and not _FEATURE_FOLDER.fullmatch(folder):
        found.append(f"a {kind} belongs in `{SPECS}/<number>-<name>/`")
    if not folder and name != "README.md":
        found.append("a page does not live at the root of `docs/`: it belongs to a folder")
    if kind == "record" and not folder.startswith(f"{SPECS}/"):
        day = name[:10]
        if not _DAY.fullmatch(day) or name[10:11] != "-":
            found.append("the name of a record starts with its day, as `2026-12-11-...`")
        elif page.fields.get("date") and page.fields["date"] != day:
            found.append(f"the day of the name differs from `date` ({page.fields['date']})")
    return found


def budget_notes(page: Page) -> list[str]:
    """The budgets of the specification standard, for documents first written under it."""
    if page.fields.get("date", "") < BUDGET_FROM:
        return []
    found: list[str] = []
    limit = WORD_BUDGET.get(page.kind)
    if limit:
        words = len(prose(page.body).split())
        if words > limit:
            found.append(f"has {words:,} words, more than the {limit:,} of a {page.kind}")
    if page.path.endswith("/plan.md") and page.path.startswith(f"{SPECS}/"):
        steps = len(_STEP.findall(page.body))
        if steps > STEP_BUDGET:
            found.append(f"has {steps} steps, more than {STEP_BUDGET}: split the feature")
    return found


def identifier_notes(page: Page) -> list[str]:
    seen = sorted(set(_LETTER_NUMBER.findall(prose(page.body))))
    if not seen:
        return []
    shown = ", ".join(seen[:5]) + (" ..." if len(seen) > 5 else "")
    return [f"identifiers built from a letter and a number, write the words in full: {shown}"]


def findings(root: Path) -> list[Finding]:
    """Everything that departs from the standard, in the order of the pages."""
    docs = root / "docs"
    pages = read_pages(docs)
    known = {page.path for page in pages}
    listed: dict[str, set[str]] = defaultdict(set)
    found: list[Finding] = []
    primary = {page.path for page in primaries(pages).values()}
    for page in pages:
        notes = front_matter_notes(page, page.path in primary) + place_notes(page) + budget_notes(page)
        notes += identifier_notes(page)
        found += [Finding(page.path, note) for note in notes]
        for target in links_of(page.body):
            resolved = _resolved(page.path, target)
            if page.path.endswith("README.md"):
                listed[page.path].add(resolved.rstrip("/"))
            if not (docs / resolved).exists():
                found.append(Finding(page.path, f"link to `{target}` leads nowhere", error=True))
    for page in pages:
        folder, _, name = page.path.rpartition("/")
        prefix = f"{folder}/" if folder else ""
        if _FEATURE_FOLDER.match(folder):
            # The index of the features lists the folder; its pages need no index of their own.
            continue
        if name == "README.md":
            if not folder:
                continue
            parent = folder.rpartition("/")[0]
            index = f"{parent}/README.md" if parent else "README.md"
            if not {page.path, folder} & listed[index]:
                found.append(Finding(page.path, f"`{index}` does not list this folder", error=True))
        elif f"{prefix}README.md" not in known:
            found.append(Finding(page.path, "its folder has no `README.md` to list it", error=True))
        elif page.path not in listed[f"{prefix}README.md"]:
            found.append(
                Finding(page.path, f"`{prefix}README.md` does not list this page", error=True)
            )
    for path, text in generated(pages).items():
        file = docs / path
        if not file.is_file() or file.read_text(encoding="utf-8") != text:
            found.append(
                Finding(path, "is out of date: run `python3 scripts/check-docs.py --write`", error=True)
            )
    return sorted(found, key=lambda finding: finding.path)


def specs_index_text(pages: list[Page]) -> str:
    """The index of the features: one row for each feature folder, from the front matter of its
    specification (or of its design, for a feature that has no separate specification)."""
    features = sorted(primaries(pages).items())
    by_folder: dict[str, list[str]] = defaultdict(list)
    for page in pages:
        folder, _, name = page.path.rpartition("/")
        if _FEATURE_FOLDER.fullmatch(folder):
            by_folder[folder].append(name)
    lines = [
        "---",
        'title: "The features and their specifications"',
        "type: index",
        "area: specs",
        f"date: {min((page.fields.get('date') or '9999' for _, page in features), default='1970-01-01')}",
        'summary: "Every feature with its number, its state and the release it is meant for, '
        'and links to its specification, its design and its plan."',
        "---",
        "",
        "# The features and their specifications",
        "",
        "One folder for each feature: `spec.md` says what the platform will do, `design.md` how",
        "it is built, and `plan.md` lists the steps. The rules are in",
        "[the specification standard](../contributing/specification-standard.md). To use a",
        "feature that is built, read [the guides](../guides/README.md), not this folder.",
        "",
        "This page is written by `python3 scripts/check-docs.py --write` from the front matter",
        "of each feature's specification. It is not edited by hand: a feature's state is the",
        "`status` field of its `spec.md`, or of its `design.md` when it has no `spec.md`.",
        "",
        "| Number | Feature | State | Release | Documents |",
        "|---|---|---|---|---|",
    ]
    for folder, page in features:
        name = folder.rpartition("/")[2]
        names = by_folder[folder]
        documents = [
            f"[{word}]({name}/{file})"
            for file, word in (("spec.md", "specification"), ("design.md", "design"), ("plan.md", "plan"))
            if file in names
        ]
        others = len([file for file in names if file not in ("spec.md", "design.md", "plan.md")])
        if others:
            documents.append(f"[{others} notes]({name}/)")
        title = re.sub(r"^(Feature Specification|Design|Implementation Plan): ", "", page.fields.get("title", name))
        lines.append(
            f"| {name[:3]} | {title} | {page.fields.get('status', '')} "
            f"| {page.fields.get('release', '')} | {', '.join(documents)} |"
        )
    lines.append("")
    return "\n".join(lines)


_SAYS = {
    "brief": "Asked",
    "specification": "Specified",
    "design": "Designed",
    "decision": "Decided",
    "record": "Measured",
}


def timeline_text(pages: list[Page]) -> str:
    """The page that lists every brief, specification, decision and note under its day."""
    days: dict[str, list[Page]] = defaultdict(list)
    for page in pages:
        if page.kind in RECORDS and page.kind != "design" and _DAY.fullmatch(page.fields.get("date", "")):
            days[page.fields["date"]].append(page)
    lines = [
        "---",
        'title: "The timeline of the project"',
        "type: index",
        "area: project",
        f"date: {min(days) if days else '1970-01-01'}",
        'summary: "Every brief, specification, decision record and verification note under the '
        'day it is of, oldest first."',
        "---",
        "",
        "# The timeline of the project",
        "",
        "What was asked, specified, decided and measured, under the day each is of, oldest",
        "first. Read it to follow how the project came to be what it is, or to find what else",
        "happened around a decision. The platform as it is now is in",
        "[the guides](../guides/README.md); this page is the order in which it was made.",
        "",
        "This page is written by `python3 scripts/check-docs.py --write` from the front matter",
        "of the pages it lists. It is not edited by hand.",
        "",
    ]
    for day in sorted(days):
        lines += [f"## {day}", ""]
        ordered = sorted(days[day], key=lambda page: (RECORDS.index(page.kind), page.path))
        for page in ordered:
            target = os.path.relpath(page.path, os.path.dirname(TIMELINE)).replace(os.sep, "/")
            title = page.fields.get("title", page.path)
            status = page.fields.get("status", "")
            state = f" ({status})" if status in ("withdrawn", "superseded", "draft") else ""
            lines.append(f"*   **{_SAYS[page.kind]}.** [{title}]({target}){state}")
        lines.append("")
    return "\n".join(lines)


def generated(pages: list[Page]) -> dict[str, str]:
    """The pages this tool writes, by path, with the text each must have."""
    return {SPECS_INDEX: specs_index_text(pages), TIMELINE: timeline_text(pages)}


def write_generated(root: Path) -> None:
    docs = root / "docs"
    # Twice: the first pass can add a page (the timeline) that the second must already see.
    for _ in range(2):
        for path, text in generated(read_pages(docs)).items():
            file = docs / path
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_text(text, encoding="utf-8")


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Report where the documents depart from the documentation standard."
    )
    parser.add_argument("paths", nargs="*", help="report only the pages under these paths")
    parser.add_argument("--root", default=".", type=Path)
    parser.add_argument("--strict", action="store_true", help="end with 1 when an error is found")
    parser.add_argument("--write", action="store_true", help="write the generated pages first")
    options = parser.parse_args(arguments)
    root: Path = options.root
    if options.write:
        write_generated(root)
    pages = read_pages(root / "docs")
    found = findings(root)
    wanted = [path.removeprefix("docs/").rstrip("/") for path in options.paths]
    if wanted:
        found = [
            finding
            for finding in found
            if any(finding.path == path or finding.path.startswith(f"{path}/") for path in wanted)
        ]
    for finding in found:
        word = "error" if finding.error else "note"
        print(f"docs/{finding.path}: {word}: {finding.message}")
    errors = sum(finding.error for finding in found)
    by_kind: dict[str, int] = defaultdict(int)
    for page in pages:
        by_kind[page.kind or "no type"] += 1
    counted = ", ".join(f"{count} {kind}" for kind, count in sorted(by_kind.items()))
    print(f"{len(pages)} pages ({counted})")
    print(f"{errors} errors and {len(found) - errors} notes in {len({f.path for f in found})} pages")
    return 1 if errors and options.strict else 0


if __name__ == "__main__":
    sys.exit(main())
