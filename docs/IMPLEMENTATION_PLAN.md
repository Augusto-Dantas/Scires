# SciRes MVP Implementation Plan

This plan turns the product baseline in [REQUIREMENTS.md](REQUIREMENTS.md) and its
architecture decisions into verifiable implementation milestones. It does not expand the
MVP compatibility claims. Update it when a feasibility prototype or benchmark changes a
decision.

## Principles

- Keep runtime and transport adapters outside the pure domain crates.
- Prove process, protocol, and data-transfer behavior before freezing wire contracts.
- Reject unsupported inputs explicitly; do not silently coerce, fall back, or execute.
- Use automated fixtures and cross-platform checks as exit gates, not compatibility claims
  based only on documentation.
- Do not enable third-party executable plugins or untrusted native libraries before trust
  and permission enforcement exists.

## Milestones

### 0. Establish the architecture baseline

**Scope:** Keep kernel interruption independent of mutable execution; reject unsupported
file extensions; preserve text and binary display payloads distinctly; report plugin
lifecycle truthfully; require explicit plugin runtimes; reject manifest-installed native
plugins without a trusted host.

**Exit gate:** Focused regression tests, workspace tests, and rustdoc pass. Clippy and
formatting exceptions must be tracked separately from changes introduced by a milestone.

### 1. Prove the Julia process and kernel boundary

**Scope:** Implement a real Julia process adapter and supervisor behind the kernel ports.
Resolve and display the selected Julia executable and project environment according to
RUN-005. Prototype version/capability negotiation, request correlation, execution output,
errors, process exit, interruption, and shutdown. Keep blocking execution off the UI thread.

**Exit gate:** A vertical prototype demonstrates the QA-004 behaviors on Windows, Linux,
and macOS. Record Julia version support and environment discovery. Choose and document
control-channel framing only after the prototype passes; do not treat Jupyter compatibility
as established until verified.

### 2. Implement and validate typed Arrow IPC transfer

**Scope:** Implement the versioned copy-based value profile and request envelope described
in REQUIREMENTS.md. Preserve supported types and shapes, including complex pairs and CSC
sparse matrices. Validate request IDs, source/target, profile versions, schema metadata,
payload sizes, and explicit errors. Reject unmapped inputs rather than coercing or sending
previews.

**Exit gate:** Rust and Julia interoperability fixtures pass for supported values and
rejections. Tests cover malformed metadata, unsupported types, worker errors, process
failure, and resource-limit reporting. Set numeric limits and performance targets only
after representative latency, throughput, and memory benchmarks.

### 3. Connect application lifecycle and workbench state

**Scope:** Integrate kernel startup, execution, output, interruption, failure, and shutdown
with `scires-app` commands/events. Keep UI-facing calls nonblocking and make busy, stopped,
failed, and interrupted states observable. Build the Rust-native shell from the UI/UX
specification without coupling it to a specific transport.

**Exit gate:** Integration tests exercise lifecycle transitions and ensure UI-facing
execution cannot block the event thread. Select the UI toolkit through its own decision
record before committing the shell to toolkit-specific behavior.

### 4. Implement the bounded MATLAB-to-Julia translator

**Scope:** Implement the grammar and supported subset in ADR-0011 as a syntax-aware parser
and translator. Keep preview separate from execution; only an explicit run action may send
generated Julia to the Julia kernel. Reject unsupported and ambiguous syntax with
source-positioned diagnostics.

**Exit gate:** Every supported construct has positive and negative fixtures, diagnostic
position tests, and Julia execution cases with recorded expected results and numerical
tolerances. Where a MATLAB or Octave reference runtime is available, compare against it.
Do not claim support for constructs that lack these fixtures.

### 5. Add task-oriented workers and native adapters

**Scope:** Define explicit request/result contracts for Python and R task workers. Add
native integrations only as library-specific adapters in separate worker processes, using
the narrow C-compatible boundary required by INT-002 and INT-003. Do not introduce
parallel Python, R, or C/C++ interactive consoles.

**Exit gate:** Worker fixtures cover value transfer, errors, cancellation where safe,
process exits, and platform-specific availability. Native adapters validate ABI, buffer
ownership, and failure handling. Third-party execution remains disabled until trust,
permissions, and distribution controls are enforced.

### 6. Release readiness

**Scope:** Complete cross-platform build/startup checks, dependency and licensing review,
security and trust review, and benchmark baselines. Resolve remaining open requirements
through prototypes or ADRs before freezing corresponding interfaces.

**Exit gate:** Each claimed operating system has build and startup evidence; compatibility
claims match the tested subset; worker and translator fixtures pass; transfer benchmarks
are published; and no disabled trust boundary is represented as enforced.

## Parallel work

UI/UX refinement and Julia/Arrow feasibility investigation can proceed in parallel. The
live shell and integrations should wait for stable application lifecycle and value
contracts. MATLAB translation should begin after the Julia execution path is proven.
