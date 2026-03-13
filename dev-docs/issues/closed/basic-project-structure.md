---
title: "No Rust project structure exists"
date: 2026-03-11
author: agent
closed: 2026-03-11
plan: "dev-docs/plans/done/basic-project-structure.md"
---

# No Rust project structure exists

## Problem

The repository contains only documentation and dev-docs scaffolding. There is no `Cargo.toml`, no `src/` directory, and no Rust source files. The project cannot be built or tested.

## Impact

No implementation work can begin until a compilable Rust project skeleton exists. Every subsequent issue depends on this foundation being in place.

## Context

clank.sh targets both `wasm32-wasip2` and native Rust (`x86_64`/`aarch64`). The architecture described in `README.md` calls for:

- A single top-level Cargo workspace
- A primary crate for the shell binary/component
- Conditional compilation seams for the dual compile targets (HTTP client, process model)
- Dependencies on `brush-parser` and `brush-core` for the bash-compatible scripting layer
- A thin `HttpClient` trait with `reqwest` (native) and `wstd` (WASM) implementations

The project structure must reflect these concerns from the start so that the dual-target build and seam architecture are established as foundational constraints rather than retrofitted later.

## Out of Scope

This issue does not cover implementing any shell functionality, builtins, the `ask` command, the transcript system, or any other feature. It covers only the skeleton: workspace layout, crate structure, build targets, CI configuration, and the minimal code needed to produce a compilable artifact on both targets.
