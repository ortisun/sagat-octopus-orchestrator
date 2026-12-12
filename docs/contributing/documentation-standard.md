---
title: "The documentation standard"
type: standard
area: contributing
date: 2026-12-11
summary: "How the documents are organized and written: the folders, the kinds of page, where a change goes, the rules of writing, and what a page never carries."
---

# The documentation standard

This page is the rule for everything under `docs/`. It says where a page lives, what kind of
page it is, where a change to the platform is written, and how a sentence is written. Follow
it for every new feature and every correction. A reader finds here the folders and their
purpose, the kinds of page with a template for each, the rule that decides where new text
goes, the rules of writing, and the report that checks a page.

How a feature is specified before it is built has its own page,
[the specification standard](specification-standard.md).

## The four ideas behind it

1.  **A page answers one question of one reader.** A newcomer asks "what is this?", a
    workflow author asks "how do I do it?", an operator asks "what do I do now that it
    failed?", and a maintainer asks "why is it built this way?". A page that tries to answer
    two of them serves neither reader. The kind of a page names the question it answers.
2.  **The platform is described once, as it is now.** Each subject has one page that owns
    it. That page is edited in place when the platform changes, so that it always reads as
    if it had been written today. Other pages link to it and do not repeat it.
3.  **The past is kept, apart from the present.** What was asked, what was specified, what
    was decided and what was measured are records with a date. A record is not rewritten
    when the platform moves on. The reader who wants the history reads the records; the
    reader who wants the platform reads the living pages and is not made to read the history
    first.
4.  **A page can be lifted out of the repository.** Its front matter, its opening paragraph
    and its sections are written so that a tool can turn the same file into a page of a
    public site with no rewriting.

## The structure

The folders follow the order in which a person learns the platform, and then the order in
which the project happened.

```mermaid
flowchart LR
    subgraph living["Living pages: the platform as it is now"]
        direction LR
        concepts["concepts/<br/>what it is and how it behaves"] --> quickstarts["quickstarts/<br/>a first workflow"]
        quickstarts --> guides["guides/<br/>each part, in the order it is learned"]
        guides --> reference["reference/<br/>every operation, command, field, error, term"]
        guides --> runbooks["runbooks/<br/>running it and repairing it"]
    end
    subgraph records["Records: what happened, by date"]
        direction LR
        briefs["project/briefs/<br/>what was asked"] --> specs["specs/<br/>what was specified"]
        specs --> decisions["adr/<br/>what was decided"]
        decisions --> verification["verification/<br/>what was measured"]
    end
    records -. "each living page names the records behind it" .-> living
```

The diagram shows the two halves. The living pages run from the concepts, through the
quickstarts and the guides, to the reference and the runbooks. The records run from a brief,
to the specification that answers it, to the decisions taken, to the notes of what was
measured.

| Folder | The reader's question | Kinds of page |
|---|---|---|
| `concepts/` | What is this platform, and how does it behave? | concept |
| `quickstarts/` | Can I run a workflow once, from nothing? | tutorial |
| `guides/` | How does this part work, and how do I use it? | guide |
| `reference/` | What exactly is this operation, command, field, error or word? | reference |
| `releases/` | What changed in this version? | reference |
| `runbooks/` | How do I install it, upgrade it, watch it and repair it? | runbook |
| `architecture/` | How is it built, and why this way? | concept |
| `adr/` | What was decided, and is it still in force? | decision |
| `specs/<number>-<name>/` | What was agreed for this feature, and how was it to be built? | specification, design, plan |
| `project/` | Where does the project stand against its goals and its competitors? | plan, reference, index |
| `project/briefs/` | What did the owner ask for? | brief |
| `verification/` | Was this measured, and what came out? | record |
| `contributing/` | How do I change the code and the documents? | guide, standard, template |

Every folder has a `README.md` that is its index: one line for each page, in reading order,
with the page's summary. The [home page](../README.md) links to every index. A feature's
folder under `specs/` needs no index of its own:
[the index of the features](../specs/README.md) lists it.

The wire contracts of the platform (the OpenAPI document, the worker protocol, the event
catalog and the schema of the workflow document) are not documents. They live in
`contracts/` at the root of the repository, because code is built from them.

### The areas of the guide

An area is one part of the platform that a reader learns as a whole. The areas are, in the
order they are learned: workflows, workers, sagas, events, scripts, data, the Studio and
security. [The index of the guides](../guides/README.md) groups its pages by area, in that
order. A new part of the platform joins the area it belongs to. A new area is made only when
a part fits none of them; it takes its place by what a reader must know before it, not at
the end because it is the newest.

### Pages that a tool writes

`reference/api.md`, `reference/cli.md` and `reference/workflow-document.md` are generated
from the code by the `contract_developer_experience` test. They are changed by changing the
code and running the test with `SAGAT_DOCS_BLESS=1`, after reading the difference, never by
hand.

## Where a change goes

This is the rule that keeps the documents from growing by layers. **A change to the platform
is written into the page that owns the subject, at the place in that page where the subject
belongs. It is not added at the end of the page, and it is not written as a new page beside
the old one.**

| What changed | Where it is written |
|---|---|
| A new REST operation, command or field of the workflow document | The code that generates the reference page, then the guide page of its area |
| A new error code | [The error reference](../quickstarts/errors.md), and the help text of the command line, in the same sentence |
| A new setting | The configuration section of the runbook of its component |
| A new word of the project | The [glossary](../reference/glossary.md), in alphabetical order |
| A new capability of an existing part | The guide page of that part: the section that explains the subject is rewritten to include it |
| A new part of the platform | A new page in the area it belongs to, added to the area's index at its place in the learning order |
| A correction of behavior | The sentences that described the old behavior are rewritten. The old text is removed, not struck through and not left beside the new |
| A new metric, alert or way to fail | The runbook of the component, with the other cases of the same component |
| Something measured | A new dated note in `verification/`, a row in its register, and the figure with a link in the living page that states it |
| A decision that is expensive to reverse | A new record in `adr/`, and every living page it changes is edited to state the new rule |
| A decision that replaces an older one | The new record says which it replaces. Only the status of the old record changes; its text stays |
| A new feature, before it is built | A folder in `specs/` ([the specification standard](specification-standard.md)) |
| A change for users in a release | [The notes of the next release](../releases/unreleased.md) |

After the owning page is edited, **sweep the related pages**: search the documents for the
names that changed, as the tests are searched for callers. The pages most often forgotten
are the index of the folder, getting started, the glossary and the roadmap.

Three things are never done in a living page:

*   **No dated layers.** A section titled "Update of 2026-12-03", a paragraph that begins
    "Since release 0.3" and a label "new" all describe the history, and the page describes
    the platform. The date of a change goes in the page's history section.
*   **No second statement.** When a rule changes, the sentence that stated it is changed. A
    note elsewhere that says the page is no longer right is not a correction.
*   **No result without its record.** A figure that was measured is stated with the date and
    a link to the verification note that holds the method and the limits.

### The history section

A living page ends with a section named "History": a table of the dated changes of
substance, newest first, each with a link to the specification, decision or note behind it.
A change of wording is not listed; a change of what the platform does is.

```markdown
## History

| Date | What changed |
|---|---|
| 2026-12-03 | A step can set a deadline from schedule to start ([feature 045](../specs/045-activity-timeouts/design.md)). |
| 2026-10-11 | First written. |
```

## The kinds of page

The kind is written in the front matter as `type`. Each kind has a template in
[`templates/`](templates/README.md); a new page starts from it.

| Kind | It answers | It contains | It never contains |
|---|---|---|---|
| `concept` | What is it, and why is it this way? | The idea, the parts, a diagram, the rules with their reasons | Steps to follow, complete lists of options |
| `guide` | How does this part work and how do I use it? | What the part does, how it works, the tasks in the order they are done with real output, the limits | The history of how it was built |
| `tutorial` | Can I run it once, from nothing? | One path with every command and what to expect after each | Choices, alternatives, explanations longer than a sentence |
| `reference` | What exactly is this item? | Every item, in a fixed shape, complete | Reasons at length, procedures |
| `runbook` | It failed. What do I do? | One section per case: how it shows, what it means, what to do, how to know it is repaired | Background |
| `plan` | What is built, and what comes next? | The state of each item, with links | Explanations of how a part works |
| `specification` | What was agreed for this feature? | The problem, scenarios, requirements, what is out of scope | Anything about how it is built |
| `design` | How was this feature to be built? | The data, the states, decisions with reasons, failure cases, tests | Edits after the build, other than "What the build changed" |
| `decision` | What was decided, and is it in force? | Status, context, the decision, the alternatives, what follows | A second decision |
| `brief` | What did the owner ask for? | The request as received | Edits to the received text |
| `record` | What was measured? | The date, what was run, on what, the result, what it does not cover | Later rewriting. What followed is added with its own date |
| `index` | What is in this folder? | One line a page, in reading order | Content of its own |
| `standard` | What is the rule? | The rule and its reason | |
| `template` | How do I start a page of this kind? | The headings and what goes under each | |

A page that needs to answer two questions is two pages that link to each other.

## The front matter

Every page starts with a block of fields between two lines of `---`.

| Field | Required for | What it holds |
|---|---|---|
| `title` | Every page | The same words as the first heading |
| `type` | Every page | One kind from the table above |
| `area` | Every page | The folder the page lives in: `concepts`, `quickstarts`, `guides`, `reference`, `releases`, `runbooks`, `architecture`, `specs`, `project`, `verification`, `contributing`, or `home` |
| `date` | Every page | The day the page was first written. For a record it is the day of the thing itself, and it never changes |
| `summary` | Every page but a record and a decision | One sentence of at most 200 characters that says what the reader finds. It stands alone: it does not begin with "This page" |
| `number` | A specification, a design, a decision | The number, as the folder or the file has it |
| `status` | A specification (or the design of a feature that has none), a decision | A specification: `draft`, `approved`, `building`, `built`, `withdrawn`. A decision: `proposed`, `accepted`, `superseded`, `withdrawn` |

```yaml
---
title: "Timeouts and retries of an activity"
type: guide
area: guides
date: 2026-12-03
summary: "The four deadlines of a step, what happens when each passes, and how a retry policy decides by failure code."
---
```

## Names of files and folders

*   Lowercase words joined by hyphens, in English, with no abbreviation a reader has to
    decode: `payload-classification.md`, not `pcls.md`.
*   A living page is named for its subject. Its name has no date, no number and no word
    such as "new" or "v2", because it will be edited for as long as the subject exists.
*   A record starts with its day: `2026-11-11-transitions-per-second-on-one-primary.md`.
*   A feature folder and a decision start with their number: `045-activity-timeouts/`,
    `ADR-0110-step-timeouts-are-deadlines-on-the-database-clock.md`.
*   A page is not renamed without need: a name is an address that other pages, code
    comments and people keep.

## How to write

### The reader

Write for a person who was not there: who writes software, has not read this repository,
and reads this page alone, perhaps reached from a search. Nothing may depend on having read
the conversation, the commit or the page before.

### The opening

The first paragraph after the title says what the page is about and what the reader will
find in it, in two to four sentences. A reader decides from it alone whether to go on. It
names no history and no author.

### Sentences

*   **Plain words and short sentences.** One idea in a sentence. Prefer the common word:
    "use", not "utilize"; "before", not "prior to".
*   **Present tense, active voice, a named subject.** "The scheduler leases the step", not
    "the step will be leased". The subject is the component, the command or the person who
    acts.
*   **Steps are orders.** "Run `sagat run start`." In a tutorial and in the steps of a
    guide the reader may be addressed as "you". Elsewhere the page describes the platform
    and names no reader.
*   **Say what is, then what is not.** State the behavior first. Limits, exceptions and
    what was not built come after, in a section named "Limits".
*   **No word that sells or soothes.** Not "simply", "just", "easily", "powerful",
    "robust", "seamless", "comprehensive". A step is not easy for the reader who is stuck
    on it.
*   **No filler.** Not "it is important to note that", "in order to", "as mentioned
    above". A section must make sense to a reader who landed on it, so it does not say
    "above" or "below": it links.
*   **A paragraph holds one point** and seldom passes five sentences. A sentence that
    needs three commas and a parenthesis is two sentences.
*   **American spelling:** "behavior", "organize", "color".

### Words

*   **One word for one thing.** Once a thing is called "run", it is not called
    "execution" or "instance" later. The [glossary](../reference/glossary.md) fixes the
    words.
*   **A term is explained where it first appears on the page,** in a few words, or links
    to the glossary.
*   **Words are written in full.** "Requirement 7", "Step 14", "Decision 2",
    "Architecture decision 0110", "feature 045". No letter stands for a word, and no identifier is built
    from a letter and a number. Names the world already uses stay as they are (API, UTC,
    gRPC, OIDC) and are explained at first use. An identifier of the code is written as
    the code has it, in code type.

### Rules, reasons and claims

*   **A rule has its reason beside it.** "A deadline that ends a live attempt leaves the
    step for reconciliation, because nobody knows whether the effect happened" lets the
    reader apply the rule to a case the page did not foresee.
*   **A claim about a result names its evidence.** A figure carries its unit, its
    environment and a link to the note that measured it. A claim that was not checked is
    written as not checked.
*   **What is not built is marked.** "Planned.", "Not built." at the place the reader
    meets the thing, not only in the roadmap.
*   **A page states what is true now.** Text that stopped being true is corrected or
    removed in the same change that made it untrue.
*   **A source is a link, and one is enough.** "The lease is fenced by a token
    ([execution semantics](../architecture/execution-semantics.md#leases))", not a
    parenthesis of four identifiers.

### What a page never carries

These are the habits that made the earlier documents hard to read. A page that has one is
not finished.

*   **The story of its own writing.** Who reviewed it, in which round, what an earlier
    draft said, which tool produced it. The pull request holds that.
*   **A sentence for a checker.** Text whose only purpose is to satisfy a script or to
    answer a reviewer in advance. If a rule needs a check, the check reads the code.
*   **Evidence pasted in place.** Test output, hashes and transcripts belong to the pull
    request, or to a verification note when they are a measurement.
*   **Everything that is true.** A page holds what its reader needs for its question. The
    rest belongs to another page or to nobody.
*   **Emphasis as decoration.** Bold marks the term being defined or the one warning of
    the section. A paragraph in bold has no emphasis left.
*   **Capital letters as force.** "MUST" in capitals is kept for the principles and for
    requirements. Elsewhere "must" is enough.

### Structure inside a page

*   One first-level heading, the title. Sections are second-level; a third level is used
    when a section has parts; there is no fourth.
*   A heading names its content in a few words, in sentence case. A guide's task headings
    start with a verb.
*   The order of sections follows the order in which a reader needs them: what it is, how
    it works, how to use it, its limits, its history.
*   **A list** for items of the same kind; **numbered** only when the order matters. **A
    table** when the reader looks something up by a key. **A diagram** (Mermaid, written in
    the page) for a flow, a structure or a state machine, followed by a sentence that says
    what the diagram shows.
*   A note for the reader is a quoted paragraph that opens with one of three words in
    bold: `> **Note.**` for something useful, `> **Important.**` for something that changes
    a result if missed, `> **Warning.**` for something that can lose data.

### Commands, code and numbers

*   A command is shown in a fenced block marked `bash`, complete, as it would be typed
    from the root of the repository. What it prints follows in a block marked `text`,
    copied from a real run and cut with `...` where it is long.
*   A value the reader must replace is written `<in-angle-brackets>` and explained.
*   Names of commands, options, files, fields and identifiers are in code type.
*   Dates are `2026-12-11`. Times are UTC and say so. Numbers of four digits or more are
    grouped: `1,250,329`. A percentage says of what.

### Links

*   A link's words say where it leads: "[the release runbook](../runbooks/release.md)",
    never "click [here](../runbooks/release.md)".
*   Links between pages are relative.
*   The first mention of another page's subject is a link to it. Later mentions are not.

## Checking a page

`scripts/check-docs.py` reads every page and reports what does not follow this standard: a
missing field of the front matter, a title that differs from the first heading, a summary
that is too long, a link that leads nowhere, a page that its folder's index does not list,
a record whose name does not start with its day, a specification over its budget. It
reports and refuses nothing; with `--strict` it ends with an error when it found a link
that leads nowhere or a page missing from its index, which is what the continuous
integration runs.

```bash
python3 scripts/check-docs.py
python3 scripts/check-docs.py docs/runbooks
```

The report checks the form. No script judges whether a page is clear: that is the work of
the person who writes it and of the person who reviews the pull request.

## Bringing an older page to the standard

The pages written before 2026-12-11 were moved into this structure and given front matter
and an index line. Their sentences were not all rewritten that day. An older page is
brought to the rules of writing when it is next changed for another reason: the person who
edits a section rewrites that section to the standard, and does not leave a new paragraph
in one style beside old paragraphs in another. Records are not rewritten.

## History

| Date | What changed |
|---|---|
| 2026-12-11 | First written, with the reorganization of the documents. |
