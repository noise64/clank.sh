---
title: "No infrastructure for registering clank-specific builtins"
date: 2026-03-12
author: agent
closed: 2026-03-12
plan: "dev-docs/plans/done/custom-builtin-registration.md"
---

# No infrastructure for registering clank-specific builtins

## Problem

clank.sh requires a set of custom builtins that have no equivalent in standard
bash: `context`, `prompt-user`, `ask`, `model`, `mcp`, `golem`, `grease`.
These must be registered with the brush-core shell instance as first-class
builtins — discoverable via `type`, accessible in scripts, and composable
with pipes. Currently, no mechanism exists in the codebase for registering
any clank-specific command with the shell.

## Impact

Every clank-specific command is blocked on this issue. The `context` builtin
(which operates on the transcript), `prompt-user` (human-in-the-loop), and
eventually `ask` (the AI invocation interface) cannot be implemented until
there is a defined pattern for adding custom builtins to the shell.

## Context

`brush-core` exposes a builtin registration API via `ShellBuilder::builtin(name, registration)`
and `ShellBuilder::builtins(iter)`. Each builtin is a struct implementing
`brush_core::builtins::Command` — an async trait with an `execute` method that
receives arguments and an execution context.

`brush-builtins` registers the standard bash builtins (echo, cd, export, etc.)
using this same API. clank.sh must register its own builtins alongside or in
place of some of these defaults.

The registration infrastructure needs to be:
- Defined in `clank-core` as a trait or function that produces the set of
  clank builtins for registration with `ShellBuilder`
- Callable from `repl.rs` during shell construction
- Extensible: adding a new builtin should require only a new struct implementing
  the brush builtin trait and a single registration call, no other changes

## Scope

This issue covers:

1. A `clank_builtins()` function (or equivalent) in `clank-core` that returns
   the set of clank-specific builtins for registration
2. A skeleton `ClankBuiltin` trait or type alias around `brush_core::builtins::Command`
   to define the pattern for adding future builtins
3. A minimal placeholder builtin (e.g. `clank-version` that prints the version)
   to validate the registration machinery end-to-end
4. Integration into `repl.rs`: clank builtins registered during shell construction
5. A goldenfile spec verifying the placeholder builtin is callable from the shell

This issue does not cover:
- Any specific clank builtin beyond the placeholder validation builtin
- The `context`, `prompt-user`, `ask`, or any other real builtin (separate issues)
