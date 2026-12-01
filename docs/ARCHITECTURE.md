# SciRes Architecture

## 1. Principles

1. **Hexagonal / clean architecture** — domain crates have no knowledge of UI, IPC or
   language runtimes. Adapters implement traits defined in the domain.
2. **Rust-native IDE and orchestration** — the IDE shell and application orchestration
   are Rust. The native UI toolkit is not yet selected.
3. **Julia-first execution** — Julia is SciRes' only first-party interactive scripting
   runtime. Python, R, and C/C++ are external algorithm workers invoked for explicit
   specialized or legacy tasks, not equivalent scripting kernels.
4. **Process isolation** — Julia and external algorithm workers run in separate processes.
   This is a crash boundary, not by itself a security sandbox; concrete supervisors are
   not yet implemented.
5. **Versioned kernel boundary** — a versioned SciRes kernel API defines host/kernel
   capabilities. Jupyter-compatible messaging is used where it fits; small control
   messages use JSON or Protobuf.
6. **Plugins contribute; runtimes execute** — plugins declare and register capabilities.
   A language kernel is a separately supervised runtime session, not the plugin's own
   execution protocol or process.
7. **Event driven** — state changes publish `DomainEvent`s; UI views subscribe.
8. **Trust is explicit** — packaging, process separation and manifest validation do not
   imply sandboxing, permissions enforcement or trust. Security policy must be explicit.

## 2. High-level view

```mermaid
flowchart TD
    UI["Rust-native UI (toolkit TBD)"] --> APP["scires-app (Rust orchestration)"]
    APP --> CORE["scires-core (workspace, values, events)"]
    APP --> KER["scires-kernel (Kernel trait, manager)"]
    APP --> DBG["scires-debug (sessions, breakpoints)"]
    APP --> PLG["scires-plugin (manifest, registry)"]
    APP --> VIZ["scires-viz (plot spec)"]
    PLG -->|"registers kernel factories"| KER
    APP --> MAT["MATLAB source import (.m)"]
    MAT --> TR["MATLAB-to-Julia translator (planned, Rust)"]
    TR --> JL
    APP --> XFER["typed input/output transfer boundary (planned)"]
    KER --> JL["Julia kernel (separate process)"]
    APP --> PY["Python algorithm worker (separate process)"]
    APP --> R["R algorithm worker (separate process)"]
    APP --> CC["C/C++ algorithm worker (separate process)"]
    JL --> XFER
    PY --> XFER
    R --> XFER
    CC --> XFER
    DBG --> DAP["DAP adapters (Debugger.jl, debugpy, ...)"]
```

## 3. Bounded contexts

| Context | Crate | Key concepts |
|---------|-------|--------------|
| Workspace | `scires-core` | `Workspace`, `Variable`, `Value`, `Language` |
| Execution | `scires-kernel` | `Kernel`, `KernelFactory`, `KernelManager`, `ExecuteRequest` |
| Source compatibility | Planned Rust translator | Bounded MATLAB syntax to Julia source and diagnostics; no MATLAB execution |
| Transfer | Planned boundary | Versioned typed values; Arrow IPC is the preferred initial representation |
| Debugging | `scires-debug` | `DebugSession`, `DebugState`, `Breakpoint`, `DebugAdapter` |
| Extensibility | `scires-plugin` | `PluginManifest`, `Contributions`, `PluginRegistry` |
| Visualization | `scires-viz` | `PlotSpec`, `Layer`, `Mark`, `Renderer` |

The transfer codec is not yet implemented. Format-specific types should remain outside
`scires-core::Value`, which is a lightweight language-neutral summary.

## 4. Polyglot model

Julia is the only first-party interactive script kernel. Python, R, and C/C++ code may be
invoked as external algorithm workers for explicit tasks; they are not parallel REPLs or
first-party scripting environments. Rust orchestrates the project workspace and each
process owns its state. The workspace is not a shared variable namespace or shared heap:
data crosses the Julia/worker boundary only through explicit, typed request and result
transfers. `Value` summaries (type, shape and preview) support the variable explorer; a
summary is not the transferred data.

**Plugin and runtime boundary:** A plugin packages host-side contributions and may
register a `KernelFactory`; the Julia kernel is the interactive script runtime supervised
by the host. The `process` plugin runtime (JSON-RPC over stdio) is not the Jupyter/SciRes
kernel protocol. A Julia adapter may be a trusted host-side integration that launches a
separate Julia process, but Julia code and project scripts must not execute inside the IDE
process. Python, R, and C/C++ integrations are algorithm workers with explicit inputs and
outputs, not equivalent language kernels. They should expose only the task capabilities
needed by their algorithms rather than inheriting an interactive-kernel contract.

**Apache Arrow IPC is the preferred initial interchange representation.** Start with
copy-based transport. The initial transferable set is:

- Dense N-dimensional arrays of fixed-width numeric or Boolean values, with element type
  and shape metadata preserved.
- UTF-8 strings and rectangular tables whose columns use supported Arrow primitive types.
  Complex values are represented as a real/imaginary pair.
- Sparse matrices in compressed sparse column (CSC) form with Int64 offsets and indices,
  numeric values, shape metadata and zero-based wire indices. Do not silently densify
  sparse data. Language adapters convert between zero-based wire indices and each
  runtime's native index convention.

The proposed profile should preserve type and shape metadata, represent complex values as
real/imaginary pairs, and use zero-based Int64 indices for CSC sparse matrices. Its
supported value matrix, metadata envelope and wire encoding remain to be implemented and
validated. Runtime objects, functions, pointers, and device-memory values are not part of
the transfer model.

Custom/object values, ragged arrays, runtime objects and values without a defined mapping
remain kernel-local. They may be transferred only after an explicit user conversion;
otherwise the operation returns a clear unsupported-value error rather than silently
coercing data or sending a preview. Sparse formats that cannot be represented by the
CSC profile are likewise rejected. The codec has no lossy conversion path; any future
lossy conversion must be explicit.

Shared-memory Arrow buffers are deferred: any later adoption must follow benchmarks and
define buffer ownership, lifetime, cross-process cleanup and failure recovery first.
No Arrow codec, interoperability fixture or benchmark is included in this architecture
phase; format and runtime interoperability remain unvalidated.

The versioned SciRes kernel API (ADR-0002, refined in ADR-0008) is the Julia-kernel
compatibility boundary. Jupyter-compatible messaging is used where it fits, with small
JSON or Protobuf control messages. Arrow IPC is the planned typed data representation
rather than an implicit shared namespace. External algorithm workers use explicit,
typed inputs and outputs; the IDE must not load arbitrary native libraries into its
process.

The transfer codec, process transport, kernel lifecycle and language-specific adapters
remain unimplemented. The current kernel and app dispatch APIs are synchronous; UI callers
must run blocking execution off the UI thread. `KernelInterrupt` provides a separate
thread-safe control handle so interruption does not need to borrow a kernel during
execution; no concrete Julia interrupt adapter exists yet.

**Julia reference kernel (proposed):** ADR-0009 proposes a Rust-managed Julia process,
capability negotiation behind the versioned SciRes API, Jupyter-compatible execution
semantics where supported, and Arrow IPC as a separate typed data plane. It also defines
the proposed boundary for converting zero-based CSC wire indices to Julia indexing.
This is a planning proposal only: IJulia/Jupyter and Julia Arrow interoperability have
not been verified, and no Julia kernel adapter exists yet.

**Julia kernel contract:** The Julia kernel is the sole first-party interactive scripting
runtime. Its adapter should negotiate the SciRes API and supported `scires.value` profile
versions, report only capabilities it implements, correlate requests and outputs, and map
execution, interruption, errors and shutdown into the host contract. External algorithm
workers have a separate task-oriented contract; they do not become general-purpose
Python, R, or C/C++ scripting kernels.

**Project environments (proposed):** Resolve the Julia executable and project environment
explicitly and show the selected runtime/environment before starting a kernel. Prefer a
project's declared Julia environment when present, with user-level interpreter defaults
and PATH discovery as possible fallbacks; do not silently install packages or change the
project environment. Exact precedence, environment creation, version-manager support and
lockfile policy remain open. External workers use explicitly configured runtimes and
environments for their algorithms; SciRes should not imply a shared environment or a
single cross-language package manager.

**MATLAB source compatibility (planned):** MATLAB `.m` scripts are source input for a
bounded MATLAB-to-Julia transpiler, not a MATLAB runtime or a second scripting language.
The intended path is `.m` source → syntax-aware parse and validation → Julia source →
normal Julia-kernel execution on an explicit user action. The translator belongs in the
Rust application boundary and the Julia kernel receives only Julia; it must not recognize
or execute MATLAB syntax. An import/preview action may expose translated Julia without
running it. The initial proposed subset and its non-goals are specified in
[ADR-0011](adr/0011-matlab-to-julia-transpilation.md). This capability is planned and
does not imply full MATLAB, toolbox, or Octave compatibility.

**Visualization and debugging boundaries:** Kernels may emit structured MIME output,
including the current `application/vnd.scires.plot+json` `PlotSpec`. `scires-app` should
route validated plot specifications to a contributed `Renderer`; renderer choice and
large-data handling remain separate from kernel execution. The current plot model embeds
Float64 samples and has no Arrow-backed data reference. Debugging remains a DAP client
boundary: the Julia adapter, kernel process and selected project environment must agree,
but whether a debugger launches or attaches to a kernel and how a paused session affects
console execution remain open. `scires-debug` currently provides domain state and ports,
not concrete DAP or kernel integration.

**Security and implementation status:** The manifest parser, validator and registry are
implemented; plugin loading, package installation, WASM hosting, process supervision,
trust prompts, permission enforcement and resource limits are not. The manifest requires an explicit `runtime`; omission is a parse error. Native plugins
are first-party trusted host code only, and the manifest-based registry rejects native
plugins because it cannot establish trusted host provenance. Separate kernel or plugin
processes limit crash impact but do not prevent filesystem, network or secret access.
WASM capability restrictions, process-plugin approval, archive extraction safety,
signatures and update trust policy need implementation and threat review before
third-party executable distribution.

## 5. Plugins

A plugin is a directory with a `scires-plugin.toml`:

```toml
id = "scires.python"
name = "Python support"
version = "0.1.0"
scires = "^0.1"
runtime = "native" # first-party trusted adapter only
activation = ["onLanguage:python"]

[contributes]
kernels = ["python"]
commands = [{ id = "python.selectInterpreter", title = "Select Python interpreter" }]

[dependencies]
"scires.arrow" = "^0.1"
```

Target lifecycle: `Installed → Enabled → Active → (Disabled | Failed)`. Activation is
intended to be lazy (VS Code-style activation events) to keep start-up fast; the host
loader and activation runtime are not implemented.

Plugins declare a `runtime` — `declarative`, `native`, `wasm` or `process` — and may
contribute dockable `views`. WASM as the default for third-party code is a proposed host
policy, not currently enforced by the manifest parser or a runtime. See
[PLUGINS.md](PLUGINS.md) and ADR-0006 for the implementation boundary.

## 5a. UI

`scires-ui` is a pure, toolkit-agnostic model of the shell: a dock `Layout`
(`left | center | right | bottom`) of `Panel`s and `Theme` design tokens. The default
`Layout::scientific()` mirrors Spyder/RStudio: Files · Editor · Variables/Plots ·
Console/Debugger. The UI must be Rust-native; the specific native toolkit remains open
(ADR-0007). The design proposal is in [UI_UX.md](UI_UX.md); it does not select a toolkit.
The existing UI/UX prototype lives in Figma:
<https://www.figma.com/design/mX6AQKKVN9mkPeRU6v44k1> (Main Window, Plugin Manager),
with colour variables matching `Theme::dark()`.

## 6. Debugger

The IDE is a DAP client; each language may provide a DAP adapter (ADR-0004). A debug
session should use the same selected runtime and project environment as the kernel it
debugs, and its lifetime must be invalidated if that process exits or restarts.
`scires-debug` models breakpoints and a session state machine, but it does not yet
integrate a concrete DAP adapter with a kernel. Whether Julia debugging launches a
separate debuggee or attaches to the interactive kernel, and whether the REPL may be
used while paused, remain open.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: launch
    Running --> Paused: breakpoint/step/pause
    Paused --> Running: continue/step
    Running --> Terminated
    Paused --> Terminated
    Terminated --> [*]
```

## 7. Roadmap

| Work | Depends on / exit gate | Status |
|------|------------------------|--------|
| Core ports/mocks, plugin manifest/registry and plot model | Unit tests | Implemented; no concrete runtime adapter |
| Specify bounded MATLAB-to-Julia source compatibility | Define grammar, explicit exclusions, source diagnostics, and Julia-boundary integration in ADR-0011 | Proposed; no compatibility or runtime claim |
| Implement MATLAB-to-Julia transpilation | Parser/AST fixtures, rejection tests, and execution validation against a pinned Julia runtime | Deferred; planned only |
| Define a versioned typed transfer profile | Specify value coverage, metadata, errors and conformance fixtures | Proposed; codec and fixtures not present |
| Specify the versioned kernel API: handshake, capabilities, request correlation, lifecycle, errors and output events | Keep process transport and language-specific details behind adapters | Planning; current `Kernel` trait is smaller than the proposed contract |
| Validate the Julia reference boundary and environment policy (ADR-0009) | Demonstrate a supported Julia/Jupyter path and real Julia Arrow/CSC conversions before choosing its control transport | Proposed; interoperability unverified |
| Implement the Julia process supervisor and adapter | API contract and feasibility gate above; environment discovery, cancellation, interrupt, restart and diagnostics | Not implemented |
| Build the Rust-native workbench from the UI/UX spec | `scires-app` commands/events and stable kernel/output/transfer states; toolkit remains open | UI model only; no shell |
| Connect variable, plot and debug panels | Kernel summaries and MIME events; Renderer contract; DAP capability/lifecycle alignment | Domain models/ports exist; integrations unimplemented |
| Define plugin trust, runtime permissions, package/install and environment policy | Threat model, archive/signature policy and explicit process/WASM enforcement | Manifest/registry only; distribution and sandboxing unimplemented |
| Define Python, R, and C/C++ external algorithm-worker contracts | Typed input/output boundary, lifecycle, error handling, and trust model | Later; not general-purpose scripting kernels |

UI/UX design can proceed in parallel with kernel API and Julia feasibility work; the live
shell should not assume transport-specific behavior. Third-party plugin distribution
depends on the trust and isolation policy, not merely on the manifest format.
