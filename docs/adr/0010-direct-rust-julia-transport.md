# ADR-0010: Direct Rust Jupyter/ZeroMQ transport for the Julia kernel

**Status:** Accepted (implementation deferred)

**Context:** ADR-0009 established the Julia reference-kernel boundary using the Jupyter
messaging protocol behind **SciRes Kernel API v1**, with Apache Arrow IPC on a separate
data plane. An experimental implementation used a Python helper with `jupyter_client`
and `pyzmq` to launch IJulia and relay requests over stdin/stdout JSON-lines. Those
implementation files were removed in the architecture-phase rollback; this ADR records
the selected target design, not an available runtime.

ADR-0009 left one highest-priority architectural decision open: whether to retain the
Python `jupyter_client`/`pyzmq` bridge as a supported runtime dependency or replace it
with direct Rust Jupyter/ZeroMQ transport.

Several concrete limitations of the Python bridge now block Phase 2 work:

- **Packaging and portability:** Every user installation would require a compatible Python
  runtime plus `jupyter_client` and `pyzmq` (which bundles or links native `libzmq`) just
  to run a Julia kernel, alongside OS-specific Python executable discovery (`python` vs.
  `python3` vs. virtualenv layouts).
- **Reliability and startup overhead:** Supervising a double-hop process chain
  (Rust → Python → IJulia) adds failure modes, extra startup latency from spawning Python
  and running `IJulia.installkernel`, and coarse error reporting.
- **Concurrent interrupt and request correlation:** The synchronous stdin/stdout bridge
  cannot issue an interrupt while an execution request is in flight, and does not expose
  native multi-channel (`shell`/`iopub`/`control`) correlation or crash detection.
- **Maintenance:** Maintaining a dual-language Rust + Python protocol shim duplicates
  message framing, lifecycle state, and error handling across two ecosystems.

**Decision:**

1. **Replace the Python bridge with direct Rust Jupyter/ZeroMQ transport** in the future
   Julia adapter, using pure-Rust `zeromq` and `tokio`.
2. **Isolate the wire implementation behind an internal `transport` boundary** inside
   `crates/scires-julia-kernel`. Prefer `jupyter-zmq-client` + `jupyter-protocol` (the
   `runtimed` ecosystem) when the workspace/crate MSRV and dependency constraints permit;
   otherwise implement a minimal pure-Rust Jupyter wire layer (`zeromq` + `hmac`/`sha2` +
   `tokio`) behind the same internal trait/module boundary so the public `JuliaKernel` API
   is identical either way.
3. **Launch Julia directly with an ephemeral connection file** (for example,
   `julia --startup-file=no --project=<env> -e "using IJulia; IJulia.run_kernel()" <conn.json>`),
   removing both the Python supervisor process and per-startup `IJulia.installkernel` /
   temporary kernelspec generation.
4. **Support concurrent interrupt and request correlation** using split async `shell`,
   `iopub`, and `control` ZeroMQ channels on `tokio`:
   - Correlate `iopub` outputs (including full MIME `Output::Display` payloads and
     structured `ename`/`evalue` errors) and `shell` replies to SciRes `RequestId` values
     via Jupyter `msg_id` / `parent_header.msg_id`.
   - Expose a thread-safe `KernelControl` handle so callers can issue interrupts while
     `execute` is blocked, sending `interrupt_request` on the `control` channel (supported
     by IJulia) with OS signal / process-termination escalation on timeout.
5. **Keep `scires-kernel` pure and transport-agnostic.** The domain crate must remain free
   of `tokio`, ZeroMQ, I/O, and `arrow-*` dependencies; language-specific transport and
   encoding belong in adapters.
6. **Keep external conformance tooling optional.** Any Python-based fixture may check
   IJulia's upstream Jupyter protocol behavior, but it must not become a SciRes runtime
   dependency.

**Alternatives considered:**

| Criterion | Pure-Rust `zeromq` + `tokio` via `jupyter-zmq-client` / `jupyter-protocol` | Pure-Rust `zeromq` + `tokio` with minimal wire layer (`hmac`/`sha2`) (**selected**) | `zmq` crate (`libzmq` C++ FFI) | Retain Python `jupyter_client` / `pyzmq` bridge |
|---|---|---|---|---|
| **Packaging** | Single Rust binary; no Python runtime or system `libzmq` | Single Rust binary; no Python runtime or system `libzmq` | Requires C++ toolchain, `cmake`, or preinstalled `libzmq` | Requires user Python + `jupyter_client` + `pyzmq` |
| **Portability** | High; pure-Rust ZeroMQ compiles cleanly across Linux/macOS/Windows | Highest; 100% pure Rust with no C/asm crypto dependencies | Low; C++ FFI complicates cross-compilation and Windows builds | Low; OS-specific Python discovery and venv/wheels fragility |
| **Reliability** | Direct Rust → Julia supervision; explicit crash→`Failed` detection and timeout escalation | Same direct supervision and failure semantics | Direct supervision, but `!Send` `libzmq` sockets require thread-pinned workarounds | Double-hop Rust → Python → Julia process chain and per-start `installkernel` |
| **Maintenance** | Active upstream (`runtimed` ecosystem) owns Jupyter wire types and signing | Small (~250 LOC) ZMTP/HMAC wire layer owned in-repo; no Python shim | Sporadic upstream maintenance on Rust `libzmq` bindings | High dual-language maintenance across Rust and Python |
| **`unsafe_code = "forbid"`** | Compliant (zero workspace `unsafe`; crypto dep may use `ring`/`aws-lc-rs`) | Compliant (zero workspace `unsafe`; pure-Rust `hmac`/`sha2`) | Compliant in workspace, but wraps heavy C++ FFI in dependency | Compliant in workspace, but delegates runtime to Python/C extensions |
| **MSRV** | Watch-out: `zeromq` 0.7 requires Rust ~1.89 vs. workspace `rust-version = "1.75"`; requires crate-local MSRV bump or fallback | Lower MSRV possible; isolates MSRV impact to `scires-julia-kernel` | Tied to C++ toolchain as well as Rust version | Adds Python version matrix on top of Rust MSRV |
| **Async correlation & concurrent interrupt** | Native `tokio` split `shell`/`iopub`/`control` channels (`interrupt_request` + signal fallback) | Native `tokio` split `shell`/`iopub`/`control` channels (`interrupt_request` + signal fallback) | Awkward; `!Send` sockets resist ergonomic async splitting | Requires inventing a custom multiplexed async stdio protocol over the Python shim |

**Consequences:**

- The target design avoids making Python a runtime prerequisite for Julia users,
  simplifying packaging and cross-platform distribution.
- `crates/scires-kernel` stays pure, synchronous/transport-agnostic at the domain
  boundary, and reusable for future Python, R, and C/C++ adapters without leaking ZeroMQ
  or `tokio` into domain crates.
- `crates/scires-julia-kernel` will take on `tokio` and pure-Rust `zeromq` (plus either
  `jupyter-zmq-client`/`jupyter-protocol` or `hmac`/`sha2`), and may declare a higher
  crate-local MSRV than the workspace baseline (`1.75`) if required by `zeromq`.
- Arrow data-plane exchange remains separate from Jupyter JSON control messages (per
  ADR-0008 and ADR-0009) and will be implemented over a dedicated local binary channel in
  a subsequent slice rather than multiplexed into Jupyter JSON frames.

**Implementation status and rollout:**

The selected architecture is not implemented in this snapshot. The Julia adapter,
transport, transfer data plane, workbench spike, and their environment and test artifacts
have been removed to return the repository to its architecture phase.

When implementation resumes, keep the kernel contract transport-agnostic, implement the
control and data planes behind adapter boundaries, and validate launch, capability
negotiation, correlated execution and output, concurrent interrupt, restart, shutdown,
and typed-value interoperability against a pinned Julia/IJulia environment. Treat this
list as a validation gate, not evidence that these behaviors are currently available.
