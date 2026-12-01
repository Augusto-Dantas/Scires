# Sigma

<p align="center">
  <img src="assets/sigma-logo.svg" alt="Sigma" width="520">
</p>

**Sigma** is a scientific computing environment — an open alternative to MATLAB —
centred on the **Julia** language, with a Rust-native IDE and Rust orchestration.

## Goals

- 🧮 **Julia-first** interactive environment (REPL, editor, workspace/variable explorer).
- 🌐 **Algorithm workers**: Python, R, and C/C++ processes can run explicit specialized,
  performance-critical, or legacy tasks. They exchange typed data with the Julia
  environment; they are not parallel interactive consoles or a shared variable namespace.
- 📊 **Easy data visualization** through a declarative, backend-agnostic plot model.
- 🐞 **debugger**: breakpoints, stepping, call stack, variable inspection
  (built on the Debug Adapter Protocol).
- 🧩 **plugins** (like MATLAB toolboxes), declared by a
  `sigma-plugin.toml` manifest.

## Status

Phase 1 — **architecture and domain logic**. Concrete language kernels, typed interchange,
and the workbench UI are not implemented. The proposed workbench experience is documented
in [`docs/UI_UX.md`](docs/UI_UX.md). See
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and the [ADRs](docs/adr).

## Layout

| Crate | Responsibility |
|-------|----------------|
| `sigma-core`   | Domain model: languages, values, workspace, domain events |
| `sigma-kernel` | Language-agnostic kernel abstraction & kernel manager |
| `sigma-debug`  | Debug session state machine, breakpoints, DAP-style adapter trait |
| `sigma-plugin` | Plugin manifest, validation, registry, dependency resolution |
| `sigma-viz`    | Declarative plot specification & renderer trait |
| `sigma-app`    | Application services / command bus wiring everything together |

## Development

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --open
```

## Documentation

API documentation is generated with **rustdoc** across all workspace crates (including runnable doc-tests verified by `cargo test --workspace`). Build and open the docs locally with:

```sh
cargo doc --no-deps --workspace --open
```

Architecture, UI/UX, style conventions, and decision records live in
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md), [`docs/UI_UX.md`](docs/UI_UX.md),
[`docs/STYLE_GUIDE.md`](docs/STYLE_GUIDE.md), and [`docs/adr`](docs/adr).
The initial product requirements are listed in
[`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md), with the delivery sequence in
[`docs/IMPLEMENTATION_PLAN.md`](docs/IMPLEMENTATION_PLAN.md).
