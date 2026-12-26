---
title: "Releases"
type: index
area: releases
date: 2026-11-20
summary: "The notes of each release, and the changes waiting for the next one."
---

# Releases

The notes of each release, and the changes waiting for the next one. How a release is cut is in the
[release runbook](../runbooks/release.md). The current version is 0.2.0.

| Notes | What they cover |
|---|---|
| [unreleased.md](unreleased.md) | Changes merged into `develop` and not yet released |
| [0.2.0.md](0.2.0.md) | 0.2.0: PostgreSQL connections and OpenBao, per-field payload classification, Studio and CLI, bounded execution increments |
| [0.1.0.md](0.1.0.md) | 0.1.0: the first release under the current numbering, which reset the earlier numbers |
| [earlier-numbering/](earlier-numbering/README.md) | The notes of the numbering that the reset of 2026-10-13 replaced (its 0.4.0), kept as history and not an upgrade path. They are kept out of this folder so that a release of the same number cannot publish them |

## What the notes must say

The notes of a release are `X.Y.Z.md`, and their first heading names `X.Y.Z`. While `develop` is ahead of the last
release, the notes being written are [unreleased.md](unreleased.md); once the workspace version in `Cargo.toml` is
raised for a release, they are `X.Y.Z.md` of that version and must exist.

Those notes name, by its variable, every switch that is on by default now and was not at the last release tag: one
that is new and on, or one whose default turned from off to on. A switch is a variable that the `--help` of a binary
under `apps/` lists with a default of `true`, `on` or `enforce` (on), or `false`, `off` or `report` (off). An operator
who upgrades learns from the notes what starts working without being asked for.

The `--help` text is where a default is stated, so it must be right. A switch listed by several binaries is on in each
or off in each. When the code reads a variable only as a boolean with a fixed default (`flag` or `flag_or`), the help
states that default.

`scripts/check-release-notes.py` checks all of this on every pull request and every release push.
