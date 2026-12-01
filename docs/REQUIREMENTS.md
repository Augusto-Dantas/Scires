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
| INT-002 | MVP | Native libraries must expose a documented C ABI and be accessed through a separate worker. The system must not load arbitrary libraries into the IDE process. |
| INT-003 | MVP | The library format must match the platform: `.so` on Linux, `.dll` on Windows, and `.dylib` on macOS, when a compatible artifact and ABI are available. The same native binary must not be assumed to work across all operating systems. |
| INT-004 | MVP | Transfers between processes must be explicit and typed. A variable description or preview is not a substitute for the original data; failures and incompatible values must be reported without silent coercion or data loss. |

The transfer format, metadata envelope, worker protocol, and ABI details still require
specification and validation. Arrow IPC is the architecture's preferred initial
representation, but it is not yet a finalized requirement or implemented integration.

## 3. Compatibility and quality requirements

| ID | Priority | Requirement |
|----|----------|-------------|
| QA-001 | MVP | Compatibility must be demonstrated by automated reference cases, not merely by syntactic similarity or documentation. |
| QA-002 | MVP | Numerical tests must record the appropriate tolerance for each case. The system must not promise results identical to MATLAB for all programs or features. |
| QA-003 | MVP | When a MATLAB or Octave reference runtime is available for a case, its results may be used for comparison. Cases without such a runtime must clearly identify the source of their expected results. |
| REL-001 | MVP | Kernel or worker failures must be detectable and must not be reported as successful execution. Process separation is a failure boundary, not a security sandbox. |
| REL-002 | MVP | Runtime selection or an unavailable platform-compatible library must produce an explicit error; there must be no silent fallback to another language or implementation. |

### Minimum acceptance criteria

- **Transpiler:** positive and negative fixtures for every supported construct; diagnostics
  with positions in the original `.m` file; no rejected case may reach Julia execution.
- **Execution of transpiled MATLAB code:** representative cases must run in the supported
  Julia runtime and compare values/results with recorded expectations; tolerance is
  specified per case.
- **Workers and transfers:** fixtures must cover supported values, type/shape preservation,
  runtime failures, and explicit rejection of unmapped inputs.
- **Native libraries:** fixtures must exercise the C ABI in a separate process on each
  supported platform and confirm that worker failures are reported to the host.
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

## 5. Open decisions

These decisions must be closed through ADRs, prototypes, or fixtures before committing to
the corresponding implementation:

1. Exact grammar, semantics, diagnostics, and limits of the supported MATLAB subset.
2. Versioning and evolution policy for the kernel and worker contracts.
3. Transfer format, metadata envelope, size limits, and cancellation behavior. Evaluate
   Arrow IPC through prototypes and interoperability tests.
4. C ABI, permitted types, calling convention, and worker communication protocol.
5. Discovery and selection of Julia/Python/R runtimes and environments, without silently
   changing projects or installing dependencies.
6. Trust, permissions, and risk-mitigation policy for project code, plugins, workers, and
   native libraries. Process separation must not be treated as security isolation.
7. Measurable performance, memory-usage, and resource-limit targets.

## 6. References

- [Architecture](ARCHITECTURE.md)
- [ADR-0008: Polyglot Execution and Data Transfer](adr/0008-polyglot-execution-and-data-transfer.md)
- [ADR-0009: Julia Reference Kernel Boundary](adr/0009-julia-reference-kernel-boundary.md)
- [ADR-0011: MATLAB-to-Julia Transpilation](adr/0011-matlab-to-julia-transpilation.md)
- [UI/UX Specification](UI_UX.md)
