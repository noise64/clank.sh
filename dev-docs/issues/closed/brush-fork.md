---
title: "Maintain a clank.sh fork of brush for WASM and clank-specific patches"
date: 2026-03-12
author: agent
closed: 2026-03-12
---

# Maintain a clank.sh fork of brush for WASM and clank-specific patches

## Problem

clank.sh depends on `brush-core` and `brush-builtins` from the upstream
`reubeno/brush` repository, pinned to a specific git commit. Two categories of
changes are needed that the upstream project cannot be expected to accept or
merge quickly:

1. **WASM compatibility fixes** — e.g., the `find_first_executable_in_path`
   panic on `wasm32-wasip2` (tracked in
   `dev-docs/issues/open/wasm-external-command-crash.md`). These are
   legitimate upstream improvements but have no guaranteed merge timeline.

2. **clank-specific extension points** — e.g., output capture hooks, custom
   stream types, process trait seams. Some of these may be too
   clank-specific for upstream inclusion.

Currently, all needed changes must wait for upstream PRs to be reviewed and
merged before clank.sh can benefit from them. This blocks development.

## Solution

Fork `reubeno/brush` into a `clank.sh`-controlled repository (e.g.
`degoes-xyz/brush` or `clanksh/brush`). The fork:

- Tracks upstream `main` as a remote, rebasing clank patches on top regularly
- Carries a minimal, clearly-labelled set of clank-specific patches as commits
  on a `clank` branch
- Is pinned in clank.sh's `Cargo.toml` via `git = "<fork-url>", rev = "<sha>"`
- Opens upstream PRs for all patches that are generally useful, so they can be
  dropped from the fork once merged

## Fork maintenance policy

1. **All patches are labelled.** Commits on the fork's `clank` branch that are
   not in upstream `main` carry a `[clank]` prefix in their commit message, e.g.
   `[clank] fix: guard find_first_executable_in_path on wasm32-wasip2`.

2. **Upstream PRs are mandatory.** Every `[clank]` patch must have a
   corresponding open PR to `reubeno/brush`. When the PR is merged upstream,
   the patch is dropped from the fork on the next rebase.

3. **Rebases are regular.** When upstream `main` advances significantly or a
   relevant upstream fix is merged, the `clank` branch is rebased onto the new
   upstream commit and the `rev` pin in `Cargo.toml` is updated.

4. **The fork is minimal.** No clank application logic lives in the fork.
   Only fixes that belong in brush itself are committed there.

## Scope

This issue covers:

1. Creating the fork (human action — provide the fork URL)
2. Adding `clank` branch with the initial patch set (agent action):
   - `[clank] fix: guard find_first_executable_in_path on wasm32-wasip2`
3. Updating `Cargo.toml` to point `brush-core` and `brush-builtins` at the fork
4. Verifying all builds and tests pass with the fork

Future patches are tracked in their own issues and reference this issue for
fork policy.
