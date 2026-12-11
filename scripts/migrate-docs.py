#!/usr/bin/env python3
"""Move the documents into the structure of the documentation standard. Run once on `develop`,
and once on any branch that was open on that day, before it merges `develop`.

It works in three steps, each of which is committed alone so that the first is pure renames:

    python3 scripts/migrate-docs.py move          # git mv / git rm, then mend links and paths
    python3 scripts/migrate-docs.py front-matter  # the block of fields at the top of each page
    python3 scripts/migrate-docs.py identifiers   # T041-18 becomes Task 041-18, and the rest
    python3 scripts/migrate-docs.py unlink        # a link whose target is gone keeps its words

Every step is deterministic and can be run again: a second run changes nothing. `--dry-run`
prints what would change.

What it never edits: database migrations (their bytes are checksummed), `vendor/`, the contracts
of a feature and its evidence, the reference pages that a test generates, the headings of a page
(code and tests cite their anchors), text inside code, and the pages listed in PROTECTED.
"""

import argparse
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True).stdout.strip())
FEATURE = r"\d{3}-[a-z0-9-]+"

# --- step 1: the map -----------------------------------------------------------------------

FILE_MOVES = {
    "docs/constitution.md": "docs/architecture/principles.md",
    "docs/event-schema-evolution.md": "docs/architecture/event-schema-evolution.md",
    "docs/glossary.md": "docs/reference/glossary.md",
    "docs/sdk-compatibility.md": "docs/reference/sdk-compatibility.md",
    "docs/test-strategy.md": "docs/contributing/testing.md",
    "docs/roadmap.md": "docs/project/roadmap.md",
    "docs/owner-decisions.md": "docs/project/owner-decisions.md",
    "docs/traceability.md": "docs/project/traceability.md",
    "docs/roadmap-assessment-2026-11-11.md": "docs/verification/2026-11-11-parity-with-temporal-and-windmill.md",
    "docs/engineering/ai-engineering.md": "docs/contributing/agents.md",
    "docs/engineering/architecture-principles.md": "docs/contributing/architecture-checks.md",
    "docs/engineering/dependency-overrides.md": "docs/contributing/dependency-overrides.md",
    "docs/engineering/sql-privilege-audit.md": "docs/contributing/sql-privilege-audit.md",
    "docs/validation/human-acceptance.md": "docs/contributing/human-acceptance.md",
    "docs/validation/human-acceptance-results.template.md": "docs/contributing/templates/human-acceptance-results.md",
}
# The platform's wire contracts leave the folder of feature 001: code builds from them.
CONTRACTS_OLD = "specs/001-platform-foundation/contracts"
CONTRACTS_NEW = "contracts"
# Removed: the record of reviews, the process documents this change replaces, stale indexes.
DELETE_PATTERNS = [
    r"docs/designs/[^/]+\.reviews/.*",
    r"docs/designs/(README|TEMPLATE)\.md",
    r"docs/designs/constitution-4\.0\.0-egm\.md",
    rf"specs/{FEATURE}/reviews/.*",
    rf"specs/{FEATURE}/checklists/.*",
    r"specs/(README|AGENTS|CLAUDE)\.md",
    r"docs/governance/.*",
    r"docs/engineering/(README|sdd-workflow)\.md",
    r"docs/validation/README\.md",
    r"docs/adr/TEMPLATE\.md",
]
# Where a deleted page's readers should now look, for paths written out in text.
REPLACED_BY = {
    "docs/engineering/sdd-workflow.md": "docs/contributing/specification-standard.md",
    "docs/designs/README.md": "docs/specs/README.md",
    "docs/designs/TEMPLATE.md": "docs/contributing/templates/design.md",
    "specs/README.md": "docs/specs/README.md",
    "docs/adr/TEMPLATE.md": "docs/contributing/templates/decision.md",
    "docs/governance/identifier-scheme.md": "docs/contributing/specification-standard.md",
    "docs/engineering/README.md": "docs/contributing/README.md",
}
NEVER_TOUCH = re.compile(
    r"^(vendor/|crates/infra-postgres/migrations/|\.git/|Cargo\.lock$|.*\.(png|jpg|gz|ico|woff2?|lock)$"
    r"|scripts/migrate-docs\.py$|scripts/check-docs\.py$|scripts/tests/test_check_docs\.py$"
    r"|docs/contributing/(documentation|specification)-standard\.md$"
    r"|docs/contributing/templates/(spec|design|plan)\.md$|\.claude/skills/)"
)
# One line must keep the old path: it archives a commit released before the move.
KEEP_LINE = re.compile(r"git archive")


def git(*args: str, check: bool = True) -> str:
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if check and done.returncode:
        sys.exit(f"git {' '.join(args[:3])}...: {done.stderr.strip()}")
    return done.stdout


def tracked() -> list[str]:
    return git("ls-files").splitlines()


def new_path(old: str) -> str | None:
    """Where a tracked file goes: its new path, the same path, or None when it is removed."""
    if any(re.fullmatch(pattern, old) for pattern in DELETE_PATTERNS):
        return None
    if old in FILE_MOVES:
        return FILE_MOVES[old]
    if old.startswith(CONTRACTS_OLD + "/"):
        return CONTRACTS_NEW + old[len(CONTRACTS_OLD):]
    found = re.fullmatch(rf"specs/({FEATURE})/(.+)", old)
    if found:
        feature, rest = found.groups()
        rest = {"plan.md": "design.md", "tasks.md": "plan.md"}.get(rest, rest)
        return f"docs/specs/{feature}/{rest}"
    found = re.fullmatch(rf"docs/designs/({FEATURE})\.md", old)
    if found:
        return f"docs/specs/{found.group(1)}/design.md"
    return old


def path_map(files: list[str]) -> dict[str, str | None]:
    mapped = {old: new_path(old) for old in files}
    targets = Counter(new for new in mapped.values() if new)
    clashes = [new for new, count in targets.items() if count > 1]
    if clashes:
        sys.exit(f"two files would land on: {clashes[:5]}")
    return mapped


# --- step 1: links and paths ------------------------------------------------------------------

_FENCE = re.compile(r"^(```|~~~).*?^\1[^\n]*$", re.M | re.S)
_INLINE_LINK = re.compile(r"(\]\()([^)\s]+)(\))")
_REFERENCE_LINK = re.compile(r"^(\[[^\]]+\]:\s+)(\S+)()", re.M)


def outside_fences(text: str, change) -> str:
    """Apply `change` to the parts of a Markdown text that are not fenced code."""
    out, last = [], 0
    for fence in _FENCE.finditer(text):
        out += [change(text[last:fence.start()]), fence.group(0)]
        last = fence.end()
    out.append(change(text[last:]))
    return "".join(out)


def mapped_target(old_target: str, mapped: dict[str, str | None], folders: dict[str, str]) -> str | None | bool:
    """The new path of what a link pointed at. False when the old path was not a tracked file or
    folder (the link is left alone), None when the target was removed."""
    if old_target in mapped:
        return mapped[old_target]
    if old_target in folders:
        return folders[old_target]
    return False


def folder_map(mapped: dict[str, str | None]) -> dict[str, str]:
    """Old folder to new folder, for the folders whose files all moved together."""
    seen: dict[str, set[str]] = {}
    for old, new in mapped.items():
        if not new:
            continue
        old_parts, new_parts = old.split("/"), new.split("/")
        # Walk up while the trailing components agree.
        while len(old_parts) > 1 and len(new_parts) > 1 and old_parts[-1] == new_parts[-1]:
            old_parts.pop()
            new_parts.pop()
            seen.setdefault("/".join(old_parts), set()).add("/".join(new_parts))
        if old.rsplit("/", 1)[0] not in seen:
            seen.setdefault(old.rsplit("/", 1)[0], set()).add(new.rsplit("/", 1)[0])
    return {old: next(iter(new)) for old, new in seen.items() if len(new) == 1}


def mend_links(text: str, old_file: str, new_file: str, mapped, folders, stats: Counter) -> str:
    old_dir, new_dir = os.path.dirname(old_file), os.path.dirname(new_file)

    def one(match: re.Match) -> str:
        target = match.group(2)
        if re.match(r"[a-z][a-z0-9+.-]*:", target) or target.startswith(("#", "<")):
            return match.group(0)
        path, sharp, anchor = target.partition("#")
        if not path:
            return match.group(0)
        old_target = os.path.normpath(os.path.join(old_dir, path))
        new_target = mapped_target(old_target, mapped, folders)
        if new_target is False or new_target is None:
            # Not ours to move, or removed: `unlink` deals with dead links afterwards.
            if new_target is None or old_file != new_file:
                # Keep pointing at the same place from the new location.
                relative = os.path.relpath(old_target, new_dir or ".")
                if relative != path.rstrip("/"):
                    stats["links re-based"] += 1
                    return f"{match.group(1)}{relative}{'/' if path.endswith('/') else ''}{sharp}{anchor}{match.group(3)}"
            return match.group(0)
        relative = os.path.relpath(new_target, new_dir or ".")
        if path.endswith("/"):
            relative += "/"
        if relative == path:
            return match.group(0)
        stats["links mended"] += 1
        return f"{match.group(1)}{relative}{sharp}{anchor}{match.group(3)}"

    def change(part: str) -> str:
        return _REFERENCE_LINK.sub(one, _INLINE_LINK.sub(one, part))

    return outside_fences(text, change)


def mention_rules() -> list[tuple[re.Pattern, str]]:
    """Paths written out from the root of the repository, in prose, code and configuration."""
    rules: list[tuple[re.Pattern, str]] = [
        (re.compile(re.escape(CONTRACTS_OLD)), CONTRACTS_NEW),
        (re.compile(rf"(?<!docs/)specs/({FEATURE})/plan\.md"), r"docs/specs/\1/design.md"),
        (re.compile(rf"(?<!docs/)specs/({FEATURE})/tasks\.md"), r"docs/specs/\1/plan.md"),
        (re.compile(rf"(?<!docs/)specs/({FEATURE})(?![\w-])"), r"docs/specs/\1"),
        (re.compile(rf"docs/designs/({FEATURE})\.md"), r"docs/specs/\1/design.md"),
        (re.compile(r"docs/designs/NNN-slug\.md"), "docs/specs/<number>-<name>/design.md"),
        (re.compile(r"(?<!docs/)specs/NNN-slug"), "docs/specs/<number>-<name>"),
        (re.compile(r"(?<!docs/)specs/<feature>"), "docs/specs/<feature>"),
    ]
    for old, new in {**FILE_MOVES, **REPLACED_BY}.items():
        rules.append((re.compile(re.escape(old) + r"(?![\w-])"), new))
    return rules


def mend_mentions(text: str, markdown: bool, rules, stats: Counter) -> str:
    def change(part: str) -> str:
        for pattern, new in rules:
            part, count = pattern.subn(new, part)
            stats["paths rewritten"] += count
        return part

    lines = []
    for line in text.split("\n"):
        if KEEP_LINE.search(line):
            lines.append(line)
        elif markdown:
            # Link targets were mended relative to the page; leave them out of this pass.
            pieces = re.split(r"(\]\([^)\s]+\))", line)
            lines.append("".join(piece if piece.startswith("](") else change(piece) for piece in pieces))
        else:
            lines.append(change(line))
    return "\n".join(lines)


def is_text(path: Path) -> bool:
    try:
        path.read_text(encoding="utf-8")
        return True
    except (UnicodeDecodeError, OSError):
        return False


def step_move(dry: bool) -> None:
    files = tracked()
    if not any(name.startswith("specs/") for name in files):
        print("nothing to move: specs/ is already under docs/")
        return
    mapped = path_map(files)
    folders = folder_map(mapped)
    moves = {old: new for old, new in mapped.items() if new and new != old}
    removed = [old for old, new in mapped.items() if new is None]
    print(f"{len(moves)} files move, {len(removed)} are removed, {len(files) - len(moves) - len(removed)} stay")
    if dry:
        for old, new in list(moves.items())[:40]:
            print(f"  {old} -> {new}")
        return
    for start in range(0, len(removed), 200):
        git("rm", "-q", "--", *removed[start:start + 200])
    for old, new in moves.items():
        (ROOT / new).parent.mkdir(parents=True, exist_ok=True)
        git("mv", "-k", "--", old, new)
    stats: Counter = Counter()
    rules = mention_rules()
    for old, new in mapped.items():
        if new is None or NEVER_TOUCH.match(new) or re.match(rf"docs/specs/{FEATURE}/evidence/", new):
            continue
        file = ROOT / new
        if not file.is_file() or not is_text(file):
            continue
        before = file.read_text(encoding="utf-8")
        after = before
        if new.endswith(".md"):
            after = mend_links(after, old, new, mapped, folders, stats)
        after = mend_mentions(after, new.endswith(".md"), rules, stats)
        if after != before:
            file.write_text(after, encoding="utf-8")
            stats["files edited"] += 1
    for name, count in sorted(stats.items()):
        print(f"{count:>7} {name}")


# --- step 2: front matter --------------------------------------------------------------------

GENERATED_REFERENCE = {"docs/reference/api.md", "docs/reference/cli.md", "docs/reference/workflow-document.md"}
NOT_PAGES = re.compile(rf"^docs/specs/{FEATURE}/(contracts|evidence|assets|design|examples)/")
SUMMARY_KINDS = ("concept", "guide", "tutorial", "reference", "runbook", "plan", "standard", "index", "template")
_EGM_HEADER = re.compile(r"\A(# [^\n]+\n)\n((?:\*   \*\*[^\n]+\n(?:    [^\n]+\n)*)+)\n-{20,}\n", re.M)
_TASK = re.compile(r"^\s*[-*] \[([ xX])\] ", re.M)
_STEP = re.compile(r"^\s*\d+\.\s+\[([ xX])\] ", re.M)


def pages() -> list[str]:
    return [
        name for name in tracked()
        if name.startswith("docs/") and name.endswith(".md") and not NOT_PAGES.match(name)
        and name not in GENERATED_REFERENCE
    ]


def first_dates() -> dict[str, str]:
    """The day each path first entered the history, following renames back to the first name."""
    log = git("log", "--format=@%as", "--name-status", "--diff-filter=AR", "-M", "--reverse")
    first: dict[str, str] = {}
    day = ""
    for line in log.splitlines():
        if line.startswith("@"):
            day = line[1:]
        elif line.startswith("A\t"):
            first.setdefault(line[2:], day)
        elif line.startswith("R"):
            _, old, new = line.split("\t")
            first.setdefault(new, first.get(old, day))
    # A page moved by this script is as old as the page it was.
    for old, day in list(first.items()):
        new = new_path(old)
        if new and new != old and day < first.get(new, "9999"):
            first[new] = day
    return first


def kind_and_area(path: str) -> tuple[str, str]:
    parts = path.split("/")
    name = parts[-1]
    folder = parts[1] if len(parts) > 2 else "home"
    if folder == "specs":
        if name == "README.md":
            return "index", "specs"
        return {"spec.md": "specification", "design.md": "design", "plan.md": "plan"}.get(name, "record"), "specs"
    if name == "README.md":
        return "index", folder
    if folder == "adr":
        return "decision", "architecture"
    if path.startswith("docs/contributing/templates/"):
        return "template", "contributing"
    kind = {
        "runbooks": "runbook", "quickstarts": "tutorial", "guides": "guide", "reference": "reference",
        "releases": "reference", "architecture": "concept", "contributing": "guide",
        "verification": "record", "concepts": "concept",
    }.get(folder, "reference")
    if path == "docs/project/roadmap.md":
        kind = "plan"
    return kind, folder


def plain(text: str) -> str:
    text = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", text)
    return re.sub(r"\s+", " ", re.sub(r"[*`_]", "", text)).strip()


def first_sentence(body: str) -> str:
    """The first sentence of the first paragraph after the title, as a summary of 200 characters."""
    text = _FENCE.sub("", body)
    for block in re.split(r"\n\s*\n", text):
        block = block.strip()
        if not block or block[0] in "#|>-*<!" or re.match(r"\d+\.|Status\b", block) or block.startswith("**"):
            continue
        sentence = re.split(r"(?<=[.!?])\s", plain(block), maxsplit=1)[0]
        if len(sentence) > 200:
            sentence = sentence[:197].rsplit(" ", 1)[0] + "..."
        return sentence
    return ""


def status_of(path: str, text: str, kind: str) -> str:
    if kind == "decision":
        found = re.search(r"^\*{0,2}Status:?\*{0,2}:?\s*\*{0,2}([A-Za-z]+)", text, re.M)
        word = found.group(1).lower() if found else "proposed"
        return {"accepted": "accepted", "superseded": "superseded", "withdrawn": "withdrawn",
                "rejected": "withdrawn", "deprecated": "superseded"}.get(word, "proposed")
    folder = ROOT / os.path.dirname(path)
    counted = ""
    for name in ("plan.md", "design.md"):
        if (folder / name).is_file():
            counted = (folder / name).read_text(encoding="utf-8")
            if _TASK.search(counted) or _STEP.search(counted):
                break
    marks = _TASK.findall(counted) + _STEP.findall(counted)
    done = sum(mark != " " for mark in marks)
    feature = re.match(r"docs/specs/(\d{3})-", path)
    if marks and done == len(marks):
        return "built"
    # One tick is the owner's approval, which many plans list as their first task.
    if done > 1 or (feature and feature.group(1) in BEING_BUILT):
        return "building"
    head = text[:3000]
    if re.search(r"Status[*:\s]+[^\n]*\b(Approved|approved for implementation|Accepted)", head):
        return "approved"
    return "draft"


# The lines a generator put under the title of a specification: the front matter carries them now.
_GENERATED_LINES = re.compile(r"^\*\*(Feature Branch|Branch|Created|Input)\*\*:[^\n]*\n(?:\n)?", re.M)
_DECISION_TITLE = re.compile(r"ADR-(\d{4})\s*(?::|—|–|-)\s*(.+)")
_FEATURE_TITLE = re.compile(r"(?:Feature Specification|Implementation Plan|Tasks|Design)\s*:\s*(.+)")


def retitled(kind: str, path: str, title: str) -> str:
    """The first heading without the label of the tool that generated the page: a specification
    is named for its feature, and its design and plan say which of the three they are."""
    if kind == "decision":
        found = _DECISION_TITLE.fullmatch(title)
        return f"Architecture decision {found.group(1)}: {found.group(2)}" if found else title
    if kind in ("specification", "design", "plan") and re.match(rf"docs/specs/{FEATURE}/", path):
        found = _FEATURE_TITLE.fullmatch(title)
        if found:
            name = found.group(1)
            return {"specification": name, "design": f"Design: {name}", "plan": f"Plan: {name}"}[kind]
    return title


# Features whose documents still say Draft with no task ticked, though develop has commits that
# build them (`git log --grep` of their task numbers on 2026-12-11).
BEING_BUILT = ("038", "039", "042")
_WRITTEN_DATE = re.compile(r"(?:Date:?\*{0,2}:?\s*|Status[^\n]*?\()(\d{4}-\d{2}-\d{2})")


def page_date(path: str, text: str, kind: str, dates: dict[str, str]) -> str:
    """The day a page was first written: the date a decision states, else its first commit."""
    if kind == "decision":
        found = _WRITTEN_DATE.search(text[:1500])
        if found:
            return found.group(1)
    if path in dates:
        return dates[path]
    return git("log", "--format=%as", "--", path).strip().split("\n")[-1] or "2026-12-11"


def quoted(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def step_front_matter(dry: bool) -> None:
    dates = first_dates()
    stats: Counter = Counter()
    for path in pages():
        file = ROOT / path
        text = file.read_text(encoding="utf-8")
        if text.startswith("---\n"):
            continue
        kind, area = kind_and_area(path)
        # An EGM header (author, hashes, reports) is the record of a review, not of the design.
        header = _EGM_HEADER.match(text)
        head_text = text
        if header and kind == "design":
            text = header.group(1) + text[header.end():]
            stats["review headers removed"] += 1
        heading = re.search(r"^# (.+)$", _FENCE.sub("", text), re.M)
        if heading:
            better = retitled(kind, path, heading.group(1).strip())
            if better != heading.group(1).strip():
                text = text.replace(heading.group(0), f"# {better}", 1)
                stats["first headings renamed"] += 1
            if kind in ("specification", "design", "plan") and area == "specs":
                top, rest = text[:text.find("\n## ")], text[text.find("\n## "):]
                if "\n## " in text and _GENERATED_LINES.search(top):
                    text = _GENERATED_LINES.sub("", top) + rest
                    stats["generated header lines removed"] += 1
            heading = re.search(r"^# (.+)$", _FENCE.sub("", text), re.M)
        title = plain(heading.group(1)) if heading else plain(os.path.basename(path)[:-3].replace("-", " "))
        fields = [("title", quoted(title)), ("type", kind), ("area", area)]
        feature = re.match(rf"docs/specs/(\d{{3}})-", path)
        if kind in ("specification", "design") and feature:
            fields.append(("number", feature.group(1)))
        if kind == "decision":
            number = re.search(r"ADR-(\d{4})", path)
            fields.append(("number", number.group(1) if number else "0"))
        primary = kind == "specification" or (
            kind == "design" and not (ROOT / os.path.dirname(path) / "spec.md").is_file()
        )
        if kind == "decision" or primary:
            fields.append(("status", status_of(path, head_text, kind)))
        fields.append(("date", page_date(path, head_text, kind, dates)))
        if feature and kind in ("specification", "design", "plan"):
            name = re.sub(r"^(Design|Plan): ", "", title)
            name = name if re.match(r"[A-Z]{2}|[A-Z][a-z]+[A-Z]", name) else name[0].lower() + name[1:]
            says = {"specification": "What feature {n} does, {name}: who it is for, the requirements and how success is measured.",
                    "design": "How feature {n} is built, {name}: the parts it changes, the decisions taken and what stays out.",
                    "plan": "The steps that build feature {n}, {name}, with the proof that closes each."}[kind]
            fields.append(("summary", quoted(says.format(n=feature.group(1), name=name))))
        elif kind in SUMMARY_KINDS:
            body = text[heading.end():] if heading else text
            fields.append(("summary", quoted(first_sentence(body) or title)))
        block = "---\n" + "\n".join(f"{name}: {value}" for name, value in fields) + "\n---\n\n"
        stats[f"pages given front matter ({kind})"] += 1
        if not dry:
            file.write_text(block + text.lstrip("\n"), encoding="utf-8")
    for name, count in sorted(stats.items()):
        print(f"{count:>7} {name}")


# --- step 3: identifiers -----------------------------------------------------------------------

# Pages that a test reads by content: their sentences stay as they are.
PROTECTED = re.compile(
    r"^docs/(quickstarts/|reference/(api|cli|workflow-document)\.md"
    r"|specs/012-developer-experience/|specs/018-schedules-bulk-operations/data-model\.md"
    r"|contributing/(documentation|specification)-standard\.md|contributing/templates/)"
)
_NOT_PROSE = re.compile(r"`[^`\n]*`|\]\([^)\s]+\)|<[^>\n]+>|https?://\S+")
_B = r"(?<![\w/.#-])"
_E = r"(?![\w-])"


def identifier_rules(feature: str | None) -> list[tuple[re.Pattern, object]]:
    rules: list[tuple[re.Pattern, object]] = [
        (re.compile(rf"{_B}OD-(\d{{4}}-\d{{2}}-\d{{2}}-\d+){_E}"), r"Owner decision \1"),
        (re.compile(rf"{_B}ADR-(\d{{4}}){_E}"), r"Architecture decision \1"),
        (re.compile(rf"{_B}NFR-(\d{{3}}-\d+){_E}"), r"Non-functional requirement \1"),
        (re.compile(rf"{_B}FR-(\d{{3}}-\d+){_E}"), r"Requirement \1"),
        (re.compile(rf"{_B}SC-(\d{{3}}-\d+){_E}"), r"Success criterion \1"),
        (re.compile(rf"{_B}T(\d{{3}}-\d+[a-z]?){_E}"), r"Task \1"),
        (re.compile(rf"{_B}T([A-Z]{{2,8}}-\d+){_E}"), r"Task \1"),
        (re.compile(rf"{_B}D(\d{{3}}-\d+){_E}"), r"Decision \1"),
        (re.compile(rf"{_B}G(\d{{3}}-\d+){_E}"), r"Gap \1"),
        (re.compile(rf"{_B}O(\d{{3}}-\d+){_E}"), r"Owner question \1"),
        (re.compile(rf"{_B}D(\d{{3,4}}){_E}"), r"Decision \1"),
        (re.compile(rf"{_B}G(\d{{3,4}}){_E}"), r"Gap \1"),
        (re.compile(rf"{_B}O(\d{{3,4}}){_E}"), r"Owner question \1"),
    ]
    if feature:
        rules += [
            (re.compile(rf"{_B}NFR-(\d{{3}}){_E}"), rf"Non-functional requirement {feature}-\1"),
            (re.compile(rf"{_B}FR-(\d{{3}}){_E}"), rf"Requirement {feature}-\1"),
            (re.compile(rf"{_B}SC-(\d{{3}}){_E}"), rf"Success criterion {feature}-\1"),
            (re.compile(rf"{_B}US-?(\d{{1,2}}){_E}"), lambda m: f"User story {feature}-{int(m.group(1)):02d}"),
        ]
    return rules


_DOUBLED = re.compile(
    r"\b(?:[Tt]asks?|[Rr]equirements?|[Dd]ecisions?|[Gg]aps?|ADRs?|[Uu]ser stor(?:y|ies)|[Oo]wner decisions?"
    r"|[Oo]wner questions?|[Ss]uccess criteri(?:on|a)) "
    r"(Task|Requirement|Decision|Gap|Architecture decision|User story|Owner decision|Owner question|Success criterion) "
)


# Code and tests cite the anchors of the runbooks, so their headings keep their words.
KEEP_HEADINGS = re.compile(r"^docs/(runbooks|quickstarts|reference)/")


def anchors(text: str) -> list[str]:
    """The anchor of each heading outside fenced code, in order, as GitHub writes them."""
    seen: Counter = Counter()
    found = []
    for line in _FENCE.sub("", text).split("\n"):
        heading = re.match(r"#{1,6}\s+(.+?)\s*#*$", line)
        if not heading:
            continue
        words = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", heading.group(1))
        slug = re.sub(r"[^\w\- ]", "", re.sub(r"[*`]", "", words).lower()).replace(" ", "-")
        found.append(slug if not seen[slug] else f"{slug}-{seen[slug]}")
        seen[slug] += 1
    return found


# "question Owner question 12" says the kind twice.
_SAID_TWICE = re.compile(
    r"\b(?:(?:[Oo]wner )?[Qq]uestions? (?=Owner question \d)|(?:[Oo]wner )?[Dd]ecisions? (?=Owner decision \d)"
    r"|(?:[Uu]ser )?[Ss]tor(?:y|ies) (?=User story \d))"
)


def sweep(text: str, feature: str | None, stats: Counter, headings: bool = False) -> str:
    rules = identifier_rules(feature)

    def prose(part: str) -> str:
        for pattern, new in rules:
            part, count = pattern.subn(new, part)
            stats["identifiers written in words"] += count
        part = _SAID_TWICE.sub("", part)
        return _DOUBLED.sub(lambda m: m.group(1) + " " if m.group(0).split(" ")[0].lower().rstrip("s")[:4]
                            == m.group(1).lower()[:4] or m.group(0).startswith("ADR") else m.group(0), part)

    def line(one: str) -> str:
        if one.startswith("#") and not headings:
            return one
        out, last = [], 0
        for skip in _NOT_PROSE.finditer(one):
            out += [prose(one[last:skip.start()]), skip.group(0)]
            last = skip.end()
        out.append(prose(one[last:]))
        return "".join(out)

    def change(part: str) -> str:
        return "\n".join(line(one) for one in part.split("\n"))

    if text.startswith("---\n"):
        end = text.find("\n---\n", 4) + 5
        return text[:end] + outside_fences(text[end:], change)
    return outside_fences(text, change)


def step_identifiers(dry: bool) -> None:
    stats: Counter = Counter()
    moved: dict[str, dict[str, str]] = {}
    for path in pages():
        if PROTECTED.match(path):
            continue
        feature = re.match(r"docs/specs/(\d{3})-", path)
        file = ROOT / path
        before = file.read_text(encoding="utf-8")
        after = sweep(before, feature.group(1) if feature else None, stats, not KEEP_HEADINGS.match(path))
        if after != before:
            stats["pages edited"] += 1
            old, new = anchors(before), anchors(after)
            if len(old) == len(new):
                moved[path] = {a: b for a, b in zip(old, new) if a != b}
            if not dry:
                file.write_text(after, encoding="utf-8")
    # A heading that changed its words changed its anchor: the links to it follow.
    for path in pages() if not dry else []:
        file = ROOT / path
        folder = os.path.dirname(path)

        def follow(match: re.Match) -> str:
            target, _, anchor = match.group(2).partition("#")
            if not anchor or re.match(r"[a-z][a-z0-9+.-]*:", target):
                return match.group(0)
            where = os.path.normpath(os.path.join(folder, target)) if target else path
            new = moved.get(where, {}).get(anchor)
            if not new:
                return match.group(0)
            stats["links to renamed headings mended"] += 1
            return f"{match.group(1)}{target}#{new}{match.group(3)}"

        before = file.read_text(encoding="utf-8")
        after = outside_fences(before, lambda part: _INLINE_LINK.sub(follow, part))
        if after != before:
            file.write_text(after, encoding="utf-8")
    for name, count in sorted(stats.items()):
        print(f"{count:>7} {name}")


# --- step 4: dead links ------------------------------------------------------------------------

_LINKED = re.compile(r"(?<!!)\[([^\]]+)\]\(([^)\s]+)\)")


def step_unlink(dry: bool) -> None:
    stats: Counter = Counter()
    for path in [name for name in tracked() if name.endswith(".md") and not NEVER_TOUCH.match(name)
                 and not NOT_PAGES.match(name)]:
        file = ROOT / path
        if not file.is_file():
            continue
        folder = os.path.dirname(path)

        def one(match: re.Match) -> str:
            target = match.group(2)
            if re.match(r"[a-z][a-z0-9+.-]*:", target) or target.startswith("#"):
                return match.group(0)
            where = os.path.normpath(os.path.join(folder, target.partition("#")[0]))
            if where.startswith("..") or (ROOT / where).exists():
                return match.group(0)
            stats["dead links unlinked"] += 1
            return match.group(1)

        before = file.read_text(encoding="utf-8")
        after = outside_fences(before, lambda part: _LINKED.sub(one, part))
        if after != before:
            stats["pages edited"] += 1
            if not dry:
                file.write_text(after, encoding="utf-8")
    for name, count in sorted(stats.items()):
        print(f"{count:>7} {name}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("step", choices=("move", "front-matter", "identifiers", "unlink"))
    parser.add_argument("--dry-run", action="store_true")
    options = parser.parse_args()
    {"move": step_move, "front-matter": step_front_matter, "identifiers": step_identifiers,
     "unlink": step_unlink}[options.step](options.dry_run)
    return 0


if __name__ == "__main__":
    sys.exit(main())
