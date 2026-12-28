---
name: adr
description: Write or supersede an architecture decision record under docs/adr/, with the alternatives that lost, the consequences and the check that enforces the rule. Use when a decision is hard to reverse, surprising without its context and the result of a real trade-off, or when a change departs from an accepted decision.
when_to_use: "record this decision; new architecture decision; write an ADR; depart from decision 00NN; supersede a decision"
---

# Record an architecture decision

A record is for a decision that is hard to reverse, surprising without its context, and a real
trade-off. A smaller choice is a row in the Decisions section of the feature's `design.md`, or a
rule in the nearest `AGENTS.md`.

1.  **Take the next number.** Numbers are shared by every branch:
    `ls docs/adr | tail -3`, then
    `git ls-tree -r --name-only $(git for-each-ref --format='%(refname)' refs/remotes/origin) -- docs/adr | sed -n 's/.*ADR-\([0-9]*\).*/\1/p' | sort -un | tail -1`.
    Never renumber a published record.
2.  **Copy** `docs/contributing/templates/decision.md` to
    `docs/adr/ADR-<number>-<the-decision-in-a-few-words>.md` and fill every section.
3.  **Write the decision as rules a reader can check**, with MUST and MUST NOT. "Options
    considered" needs at least two real alternatives and why each lost: its cost, its risk or
    the constraint it breaks.
4.  **Name what enforces it**: the test, the script or the CI step that fails when the rule is
    broken. Add that check in the same change when you can (`scripts/check-architecture.py`
    holds the layering rules). If only a reviewer can enforce it, say so and why.
5.  **Say who decided.** An agent drafts and proposes: `status: proposed`. A person accepts.
    Product and scope decisions are the owner's and also get a row in
    `docs/project/owner-decisions.md`.
6.  **To depart from an accepted record**, write a new one with the measurements, the failure
    tests, the operating cost and the compatibility with runs in flight. Set the old one to
    `status: superseded` with a first line that names its successor, and change every living
    page that described the old rule.
7.  **List it** in `docs/adr/README.md`, link it from the design that needed it, and run
    `python3 scripts/check-docs.py --strict`.

An accepted record is not edited in substance afterwards. It says what was decided on its date;
the living pages say what is true now.
