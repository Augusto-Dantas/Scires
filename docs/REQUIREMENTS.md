# SciRes System Requirements

**Status:** proposed product baseline for the MVP. These requirements describe desired
behavior; they do not imply that the integrations have already been implemented.

## 1. Purpose and scope

SciRes should be an open-source alternative to MATLAB for scientific computing, enabling
reuse of existing algorithms through translation of supported MATLAB code, task execution
in external runtimes, and integration with compiled libraries. Compatibility will be
incremental and verifiable; the product must not imply general MATLAB compatibility when
only a subset is available.

**MVP** means the first usable product release. Requirements marked MVP define the initial
scope; open decisions must be settled before implementing the corresponding integration.
Code distributed as SciRes must comply with the license declared in the repository, and
dependencies included in distributions must permit that form of distribution.

## 2. Functional requirements

### Product and runtimes

| ID | Priority | Requirement |
|----|----------|-------------|
| SYS-001 | MVP | The primary product must be a desktop application with a Rust-based shell and orchestration. |
| SYS-002 | MVP | The core product must support Windows, Linux, and macOS. Native components are offered only on platforms with a compatible implementation. |
| RUN-001 | MVP | Julia must be the only first-party interactive scripting runtime, including the primary console. |
| RUN-002 | MVP | Python, R, and C/C++ may be used for explicit algorithmic tasks through external processes. These integrations must not be presented as interactive consoles equivalent to the Julia console. |
| RUN-003 | MVP | Each runtime's state must remain associated with its process and namespace. The system must not present the languages as if they automatically shared memory or variables. |
| RUN-004 | MVP | Kernel and worker contracts must use a versioned handshake and capability negotiation. Incompatible major versions must be rejected; additive minor-version capabilities may be used only when advertised by the peer. |
| RUN-005 | MVP | Runtime resolution must prefer the environment declared by the project, then an explicitly user-selected executable/environment, then a visible PATH fallback. The selected runtime/environment must be shown before launch. SciRes must not silently install dependencies, modify project files, or switch runtimes after a failure. |
| RUN-006 | MVP | Kernel interruption must use a thread-safe control handle independent of the mutable execution call. Blocking execution must run off the UI thread. |

### MATLAB compatibility

| ID | Priority | Requirement |
|----|----------|-------------|
| MAT-001 | MVP | The system must accept `.m` files as source for limited transpilation to Julia, according to a documented syntax subset. |
| MAT-002 | MVP | Users must explicitly request a preview or execution of an `.m` file. A preview must show generated Julia without executing it; execution must send only Julia code to the Julia runtime. |
| MAT-003 | MVP | Transpilation must parse language structure rather than substitute text with regular expressions. Unsupported or ambiguous constructs must be rejected with an actionable diagnostic identifying the original file's line and column. |
| MAT-004 | MVP | The system must not silently forward unrecognized MATLAB code to Julia, produce speculative conversions, or execute a file when it is opened or imported. |
| MAT-005 | MVP | Every construct declared as supported must have fixtures that verify accepted code, expected behavior, and rejection of cases outside the subset. The subset must be expanded incrementally and validated before support is announced. |

The proposed initial subset and its exclusions are described in
[ADR-0011](adr/0011-matlab-to-julia-transpilation.md). This is a technical proposal, not
a claim that transpilation already works.

### Algorithm and data reuse

| ID | Priority | Requirement |
|----|----------|-------------|
| INT-001 | MVP | Calls to external workers must have explicit tasks, inputs, outputs, and errors; they must not imply a shared namespace across languages. |
| INT-002 | MVP | Every native library integration must use a library-specific adapter in a separate worker. SciRes must not load arbitrary libraries into the IDE process or guess a library's API from its binary. |
| INT-003 | MVP | The adapter-facing native boundary must use a narrow C-compatible wrapper with fixed-width types, explicit buffer lengths, and status codes. C++ libraries must provide a C-compatible shim; Rust/C++ types and exceptions must not cross the boundary. |
| INT-004 | MVP | The library format must match the platform: `.so` on Linux, `.dll` on Windows, and `.dylib` on macOS, when a compatible artifact and ABI are available. The same native binary must not be assumed to work across all operating systems. |
| INT-005 | MVP | Transfers between processes must use copy-based Apache Arrow IPC with the initial value profile defined below. Unsupported values must be rejected explicitly; the system must not silently coerce data, densify sparse values, or substitute a variable preview for its payload. |
| INT-006 | MVP | Every transfer must carry a versioned profile and request ID, identify its source and target, and include enough schema metadata to validate value kind, type, shape, and payload size before delivery. Unknown required metadata or incompatible profiles must be rejected. |
| INT-007 | MVP | Transfers must enforce configurable resource safeguards and report limit failures explicitly. Numeric size caps must be set from benchmark results. Cancellation must be exposed only when the transport can stop safely and report the outcome. |

The initial Arrow IPC profile covers dense N-dimensional arrays of fixed-width numeric
or Boolean values; UTF-8 strings; rectangular tables with supported primitive columns;
complex values represented as real/imaginary pairs; and sparse matrices in compressed
sparse column (CSC) form with Int64 offsets and indices, shape metadata, and zero-based
wire indices. Sparse values must not be silently densified. Runtime objects, functions,
pointers, device-memory values, ragged arrays, and values without a defined mapping remain
kernel-local unless an explicit conversion is later specified.

Arrow IPC is the selected initial representation, but the codec and interoperability
fixtures are not implemented. Shared-memory transport is deferred until benchmarks and
buffer ownership, lifetime, cleanup, and failure recovery rules justify it.

## 3. Compatibility and quality requirements

| ID | Priority | Requirement |
|----|----------|-------------|
| QA-001 | MVP | Compatibility must be demonstrated by automated reference cases, not merely by syntactic similarity or documentation. |
| QA-002 | MVP | Numerical tests must record the appropriate tolerance for each case. The system must not promise results identical to MATLAB for all programs or features. |
| QA-003 | MVP | When a MATLAB or Octave reference runtime is available for a case, its results may be used for comparison. Cases without such a runtime must clearly identify the source of their expected results. |
| QA-004 | MVP | Before freezing worker wire framing, a vertical prototype must demonstrate version negotiation, an Arrow request/response round trip, request correlation, explicit failures, process-exit handling, and interruption behavior. The chosen protocol must then be verified on each supported operating system. |
| QA-005 | MVP | Performance benchmarks must cover interactive-sized transfers and larger scientific datasets, and measure latency, throughput, and memory use. Numeric targets must be based on measured baselines rather than assumed in advance. |
| REL-001 | MVP | Kernel or worker failures must be detectable and must not be reported as successful execution. Process separation is a failure boundary, not a security sandbox. |
| REL-002 | MVP | Runtime selection or an unavailable platform-compatible library must produce an explicit error; there must be no silent fallback to another language or implementation. |
| REL-003 | MVP | Project code and worker tasks must execute only after an explicit user action. Third-party executable plugins and untrusted native libraries must remain disabled until a trust and permission policy is implemented and enforced. |

### Minimum acceptance criteria

- **Transpiler:** positive and negative fixtures for every supported construct; diagnostics
  with positions in the original `.m` file; no rejected case may reach Julia execution.
- **Execution of transpiled MATLAB code:** representative cases must run in the supported
  Julia runtime and compare values/results with recorded expectations; tolerance is
  specified per case.
- **Workers and transfers:** fixtures must cover supported values, type/shape preservation,
  runtime failures, and explicit rejection of unmapped inputs.
- **Protocol prototype:** demonstrate the QA-004 behaviors before selecting final wire
  framing; then verify the protocol across Windows, Linux, and macOS.
- **Native libraries:** fixtures must exercise each library-specific adapter through the
  narrow C-compatible boundary in a separate process and confirm that worker failures are
  reported to the host.
- **Performance:** publish benchmark baselines for the QA-005 workload classes before
  setting numeric latency, throughput, memory, or payload-size targets.
- **Cross-platform distribution:** each release that claims support for an operating
  system must have a build and startup check on that system.

## 4. Out of scope for the MVP

The following are not MVP requirements and must not be included in initial compatibility
claims:

- Executing MATLAB code in a MATLAB runtime or providing a MATLAB kernel.
- Compatibility with MATLAB toolboxes, MEX, or MATLAB APIs not implemented by the
  transpiler subset.
- General compatibility with the entire MATLAB language, Octave, or arbitrary `.m` code.
- Python, R, or C/C++ consoles as interactive environments equivalent to the Julia console.
- Loading arbitrary native libraries directly into the IDE process.
- A namespace, heap, or set of variables automatically shared across languages.

## 5. Settled baseline and remaining decisions

The MVP baseline adopts the bounded MATLAB syntax subset proposed in
[ADR-0011](adr/0011-matlab-to-julia-transpilation.md); any expansion requires fixtures
and Julia execution validation. The runtime resolution order, versioned capability
handshake, copy-based Arrow IPC profile, transfer envelope, native adapter boundary, and
initial trust restrictions are specified above.

The following details remain open and must be resolved through ADRs, prototypes,
benchmarks, or fixtures before the related behavior is frozen or distributed:

1. **Worker wire framing:** choose the exact control/data transport only after the
   QA-004 vertical prototype passes. Do not equate the plugin JSON-RPC protocol with a
   kernel or worker protocol.
2. **Native ABI signatures:** define adapter entry points, calling convention, supported
   C-level value mappings, and library-specific ownership/lifetime rules. The narrow C
   boundary above is required; exact signatures are not yet selected.
3. **Runtime compatibility matrix:** identify supported Julia, Python, and R versions and
   the precise project-environment discovery rules. The precedence and no-silent-mutation
   policy in RUN-005 are already settled.
4. **Resource and performance thresholds:** set numeric transfer caps, latency,
   throughput, and memory targets only after QA-005 benchmarks establish representative
   baselines.
5. **Trust enforcement:** define and implement permissions, approval, and distribution
   controls before enabling third-party executable plugins or untrusted native libraries.
   Process isolation alone is not sufficient.

## 6. References

- [Architecture](ARCHITECTURE.md)
- [ADR-0008: Polyglot Execution and Data Transfer](adr/0008-polyglot-execution-and-data-transfer.md)
- [ADR-0009: Julia Reference Kernel Boundary](adr/0009-julia-reference-kernel-boundary.md)
- [ADR-0011: MATLAB-to-Julia Transpilation](adr/0011-matlab-to-julia-transpilation.md)
- [UI/UX Specification](UI_UX.md)
