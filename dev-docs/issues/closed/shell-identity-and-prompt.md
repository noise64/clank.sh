---
title: "Shell has no identity: wrong prompt, no version, no --help"
date: 2026-03-12
author: agent
closed: 2026-03-12
plan: "dev-docs/plans/done/shell-identity-and-prompt.md"
---

# Shell has no identity: wrong prompt, no version, no --help

## Problem

The shell currently renders `clank-0.4$` as its prompt — brush-core's default
`PS1`, derived from its own version string. There is no `--help` flag, no
`--version` flag, and no identity separate from the upstream brush library.
The binary presents itself as brush, not as clank.sh.

## Impact

Every user interaction starts with the wrong prompt. The shell has no
discoverable identity. This must be resolved before any user-facing feature
work makes sense — it is the minimum bar for the shell to feel like a real
product.

## Context

Brush exposes `PS1` and `PS2` as shell variables that can be set before or
after `Shell::new`. The prompt is rendered via `shell.compose_prompt()`, which
evaluates the current `PS1` variable. Setting `PS1` to a clank-appropriate
value (e.g. `clank$ ` for a simple prompt, or `\u@clank:\w$ ` for a more
informative one) at shell construction time is the minimal fix.

Beyond the prompt, the binary should handle `--version` and `--help` flags
before entering the REPL, printing structured output and exiting 0. This
requires argument parsing in `main.rs` (or a thin `cli.rs` module) before
the REPL is started.

## Scope

This issue covers:

1. Setting a clank-appropriate `PS1` (and `PS2`) in the shell at startup
2. `--version` flag: print `clank <version>` to stdout, exit 0
3. `--help` flag: print a brief usage summary to stdout, exit 0
4. Passing through remaining arguments to the REPL (for future use)

This issue does not cover:
- User-configurable prompts via `~/.profile` or `etc/clank/config.toml`
- Readline/reedline integration
- The full `shell-info` or `uname` builtins
