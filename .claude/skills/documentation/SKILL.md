---
name: documentation
description: Write or change a page under docs/ to the project's documentation standard - one question of one reader per page, the platform described once as it is now, the past kept apart as dated records, plain sentences with no filler. Use when a change of behavior must reach the guides, the reference or the runbooks, when writing a concept page, a guide, a runbook, a measurement note or a release note, when a page reads badly or carries history, review records or pasted output, and when reorganizing a docs folder.
when_to_use: "document this; update the docs; write a runbook; write a guide; write the release notes; this page is unclear; clean up this page; where does this go in the docs; record this measurement"
---

# Write a page

The rule is `docs/contributing/documentation-standard.md`. Read it once per session. This skill
is the procedure; the standard settles any doubt.

## 1. Find the page that owns the subject

A subject has one home. Before writing, find it:

1.  Say in one sentence who the reader is and what they are asking. "An operator asks why a
    schedule did not start a run." If you need "and", you have two pages.
2.  Search for the home: `grep -ril '<the term>' docs --include='*.md' | head`, then read the
    index of the folder (`README.md`) where it should live. The table "Where a change goes" of
    the standard names the folder for each kind of change.
3.  **If a page owns the subject, change that page.** Rewrite the sentences that are no longer
    true; do not append a paragraph that begins "since version", "now" or "update". Add one row
    to its History table.
4.  **If no page owns it, write one** in the folder of its reader, with the front matter of its
    kind, and add it to the folder's index in reading order.

What happened (a decision, a measurement, a review, an incident) is a record, with its date in
its name, in `docs/adr/`, `docs/verification/` or the folder of its feature. A record is never
edited to follow the code; a living page always is.

## 2. Write it

1.  **Open with the answer.** The first paragraph says what the thing is or what the reader
    will be able to do, in words the reader already has.
2.  **One idea per sentence, at most 30 words.** Subject, verb, object. If a sentence has a
    parenthesis inside a parenthesis, it is three sentences.
3.  **Name things in full, once, the same way every time.** "Requirement 7", "Step 14",
    "Architecture decision 0110". Define a term where it first appears and link to the
    glossary; do not rename it later for variety.
4.  **Show, then tell.** A command the reader can paste, with the output they will see. A
    diagram when three or more things act on each other in time; the paragraph after it says
    what the diagram shows.
5.  **State limits as facts.** "A wait lasts at most 366 days." Not "should generally" and not
    "it is recommended that".
6.  **Stop when the question is answered.** No closing summary, no "in conclusion".

## 3. What a page never carries

Remove these when you find them, whoever wrote them:

- Who approved, reviewed or accepted the text, and counts of findings.
- Hashes, commit ids, branch names, pull request numbers.
- Pasted test output or logs. Name the test; the reader can run it.
- The story of how the text came to be: "an earlier draft said", "after review", "amended".
- A status that another page owns. The state of a feature is the `status` of its `spec.md`.
- Identifiers made of a letter and a number (`T014`, `FR-7`, `G2093`). Write the words.
- Emphasis doing the work of content: bold on every other phrase, capitals, exclamation.
- Filler: "it is important to note", "comprehensive", "robust", "seamless", "leverage".

## 4. Check it

```sh
python3 scripts/check-docs.py docs/<folder>     # notes on form, for the pages you touched
python3 scripts/check-docs.py --write           # rewrites the index of the features and the timeline
python3 scripts/check-docs.py --strict          # what CI runs: links and indexes
```

Then read the page once as its reader, from the top, with nothing else open. Every term you
had to look up needs a definition or a link. Every sentence you read twice needs rewriting.

The pages `docs/reference/api.md`, `cli.md` and `workflow-document.md` are written by a test
from the contracts and the code. Change the contract or the code, run
`SAGAT_DOCS_BLESS=1 cargo test -p sagat-tests --test contract_developer_experience`, read the
diff, and run the test again without the switch.

## 5. A change of behavior

The page and the code go in the same pull request (`AGENTS.md`, rule 23):

| The change | The pages |
|---|---|
| A new capability a user calls | its guide in `docs/guides/`, the reference, the release notes |
| A new setting, metric or alert | the runbook of its component |
| A new error code | `docs/quickstarts/errors.md` and the help in `apps/cli/src/diagnostics.rs`, same sentence |
| A new failure an operator can meet | the runbook: how it shows, what to check, how to repair |
| A decision that is hard to reverse | a record in `docs/adr/` (`/adr`) and every living page it changes |
| A measurement | a dated note in `docs/verification/`, and the number in the page that states it |
