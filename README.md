# SciRes

**SciRes** is a scientific computing environment — an open alternative to MATLAB —
centred on the **Julia** language, with a Rust-native IDE and Rust orchestration.

## Goals

- 🧮 **Julia-first** interactive environment (REPL, editor, workspace/variable explorer).
- 🌐 **Polyglot kernels**: separate Julia, R, Python, and C/C++ worker processes for
  scripting, specialized tasks, performance-critical code, and legacy algorithms. They
  participate in one project workspace through explicit typed data transfers, not a
  shared variable namespace.
- 📊 **Easy data visualization** through a declarative, backend-agnostic plot model.
- 🐞 **debugger**: breakpoints, stepping, call stack, variable inspection
  (built on the Debug Adapter Protocol).
- 🧩 **plugins** (like MATLAB toolboxes), declared by a
  `scires-plugin.toml` manifest.

## Status

Phase 1 — **architecture and domain logic**. Concrete language kernels and typed interchange
are not implemented; the native workbench UI is still a proposal. A standalone evaluation
prototype is available in [`design/`](design/README.md). See
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) and the [ADRs](docs/adr).

## Layout

| Crate | Responsibility |
|-------|----------------|
| `scires-core`   | Domain model: languages, values, workspace, domain events |
| `scires-kernel` | Language-agnostic kernel abstraction & kernel manager |
| `scires-debug`  | Debug session state machine, breakpoints, DAP-style adapter trait |
| `scires-plugin` | Plugin manifest, validation, registry, dependency resolution |
| `scires-viz`    | Declarative plot specification & renderer trait |
| `scires-app`    | Application services / command bus wiring everything together |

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
[`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md).

## Workbench prototype

Open [`design/index.html`](design/index.html) for the standalone UI prototype. Its kernel,
project, and data-transfer behavior is illustrative and is not connected to the Rust crates.
