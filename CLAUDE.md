@AGENTS.md

# Claude Code

Everything above is shared with the other agents. What follows is for Claude Code only.

- **Skills** are in `.claude/skills/` and are listed in the table above. Load the skill before the task it names; it is shorter than rediscovering the procedure.
- **Reviewers** (`.claude/agents/`, read-only): `architecture-reviewer`, `correctness-reviewer`, `security-reviewer`. `/independent-review` says when and how to use them. Give them the change and the specification, never your conclusion.
- **Hooks** (`.claude/settings.json`) refuse what must not happen: a commit, merge or push on `main` or `develop`, a `Co-Authored-By` trailer, `--no-verify`, `cargo clean` on a shared target, `docker ... prune`. A force push asks first. Rust files are formatted after an edit. When a hook refuses a command, fix the cause; do not look for a way around it.
- **Context**: read the part of a file you need, and send a subagent to search when the answer may be in many files. Plan before touching more than one package. After a compaction, read the feature's `plan.md` and the files you are editing again.
- **Personal preferences** go in `CLAUDE.local.md`, which git ignores. A `CLAUDE.md` stops Claude from reading `AGENTS.md` on its own, which is why this file imports it; the `CLAUDE.md` of each directory does the same.
