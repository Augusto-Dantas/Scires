# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Users

Researchers and analysts working in Julia-first scientific-computing environments, with
secondary workflows in Python, R, and C/C++. The primary use is editing source, starting
a kernel, running code, inspecting variables and plots, debugging, and explicitly
transferring values between runtimes.

## Product Purpose

SciRes is a Rust-native IDE for interactive scientific computing. It unifies project
files, source editing, console output, variable inspection, plots, transfer history,
debugging, environments, and plugins in one workbench while keeping runtime namespaces
separate.

## Positioning

SciRes makes multi-language scientific work explicit: active kernels, source and runtime
states, typed transfers, and diagnostics stay visible instead of appearing to share one
implicit interpreter.

## Operating Context

The desktop workbench is centered on an opened project. The scientific layout has files
on the left, editor in the center, variables and plots on the right, and console or
debugger tools at the bottom.

## Capabilities and Constraints

- Julia is the primary scripting environment.
- Kernels start lazily through explicit user actions and remain independently managed.
- Execution units include file, selection, and current block as the editor integration
  becomes available.
- Value transfers must remain explicit and must not silently coerce or copy previews.
- The Rust UI shell and native toolkit are not yet selected; egui and Slint remain
  candidates.
- This repository's implementation is framework-agnostic Rust. The interactive prototype
  is a web-based evaluation artifact, not a claim that Tauri or web components are selected.

## Evidence on Hand

- `docs/UI_UX.md` defines target users, workbench layout, essential flows, and states.
- `crates/scires-ui/src/theme.rs` defines the SciRes dark and light theme tokens.
- `crates/scires-ui/src/layout.rs` defines the scientific dock layout and panel model.
- `docs/adr/0007-ui-shell.md` records the superseded web shell proposal and Rust-native
  direction.

## Product Principles

1. Make runtime state visible and distinguish it from project/environment state.
2. Keep execution and data movement explicit.
3. Preserve the scientist's source and console context.
4. Use the host-native toolkit and familiar IDE affordances when implemented.
5. Never claim a renderer, debugger, transfer, or kernel capability without implementation.

## Accessibility & Inclusion

The interface must support keyboard operation, visible focus, logical panel navigation,
text labels paired with state icons, high contrast, text scaling, and reduced motion.
