# ADR-0011: MATLAB source transpilation to Julia

**Status:** Proposed (implementation deferred)

**Context:** SciRes is a Julia-centered scientific-computing environment with a
Rust-native IDE. Julia is its only first-party interactive scripting runtime. MATLAB
users need a migration path for a useful subset of existing scripts, but SciRes will not
ship or supervise a MATLAB runtime. Python, R, and C/C++ remain external algorithm
workers, not equivalent interactive scripting environments.

MATLAB and Julia have overlapping scientific syntax but differ in language semantics,
libraries, indexing edge cases, evaluation behavior, and runtime APIs. Replacing tokens
or forwarding `.m` text to Julia would silently change behavior and produce misleading
compatibility claims. The migration feature must parse source structure, state its limits,
and report unsupported syntax at the original source location.

**Decision (proposed):**

1. **Treat `.m` files as source input, not a runtime selection.** Opening or running a
   MATLAB file does not create a MATLAB kernel, add MATLAB to `scires_core::Language`, or
   change Julia's status as the only first-party script runtime.
2. **Translate before execution.** The planned flow is:
   - A user explicitly requests preview/transpile or Run File on an `.m` source file.
   - A Rust-side, syntax-aware translator tokenizes and parses the source into a bounded
     representation. It either produces Julia source or a diagnostic with the MATLAB
     line and column; it must not silently pass unknown source through.
   - Preview exposes the generated Julia without executing it. Run File submits only the
     generated Julia text through the existing application execution path to the
     configured Julia kernel.
   - Julia execution errors are reported as Julia runtime errors and retain the original
     file association where source mapping is available. The translated source is never
     sent to a MATLAB process, and the Julia kernel does not need MATLAB-specific logic.
3. **Use a parser/AST, not regex substitution.** Preserve source positions in tokens and
   diagnostics. Keep parsing/transformation in a pure Rust boundary crate or module;
   runtime processes, UI widgets, and kernel transport do not belong in that translator.
4. **Start with a deliberately small script subset.** The initial compatibility target
   is assignments and expression statements; numeric literals; rectangular numeric
   matrix literals; ordinary one-based indexing of unambiguously known arrays; arithmetic,
   element-wise arithmetic and comparisons; `%` line comments; and `if`/`elseif`/`else`,
   `while`, and colon-range `for` loops. Matrix row/column separators and loop ranges
   require grammar-aware handling. Semicolon output suppression may be retained where
   Julia's behavior matches.
5. **Reject ambiguity and unsupported constructs.** The first version does not claim
   support for function or class definitions/calls, toolbox APIs, cell arrays, structs,
   strings/chars, tables/timetables, scripts that depend on undeclared MATLAB base
   workspace variables, `end`-relative or colon indexing, multidimensional/implicit
   expansion corner cases, sparse arrays, `try`/`catch`, `switch`, `parfor`, graphics,
   file I/O, MATLAB-specific operators such as left division, or arbitrary `eval` and
   shell escape behavior. Unsupported syntax must produce an actionable diagnostic with
   original line and column, never a plausible-looking but unverified Julia translation.

**Semantic risks and required handling:**

- `*`, `/`, and `^` are matrix operations in MATLAB; `.*`, `./`, and `.^` are
  element-wise. Preserve that distinction explicitly in the AST and emitted Julia.
- Matrix literals use whitespace, comma, and semicolon separators. Whitespace can be
  ambiguous around unary signs and operators; require unambiguous separators or
  parenthesized element expressions and reject ambiguous forms.
- MATLAB and Julia both use one-based indexing, but this does not cover MATLAB's `end`,
  colon indexing, linear indexing shape rules, or all array growth semantics. Those
  remain excluded until individually specified and validated.
- MATLAB and Julia differ in scope, loop-variable lifetime, scalar/array truth behavior,
  numeric promotion, and exception behavior. Control-flow translations need targeted
  execution fixtures; syntactic similarity alone is not evidence of equivalent behavior.
- MATLAB functions often share call syntax with array indexing. The parser must not
  guess whether `name(args)` is a function call or an index operation; the initial
  grammar should accept only cases whose interpretation is established by its bounded
  rules and reject unresolved cases.
- Julia package and toolbox equivalents are not inferred. A syntactically valid
  translation can still require a separately installed Julia package or manual rewrite.

**Integration boundary:** `scires-app` owns the explicit import/preview/run intent and
chooses the Julia execution path. The translator emits Julia text and diagnostics; it
does not access the filesystem, start a kernel, load MATLAB libraries, or resolve Julia
packages. `scires-kernel` continues to execute Julia only. MATLAB support must not be
modeled as a kernel factory, plugin-provided language runtime, or parallel interpreter.
Any future external algorithm worker call remains a distinct explicit typed
input/output operation.

**Alternatives considered:**

| Option | Assessment |
|---|---|
| Execute `.m` text in a MATLAB-compatible runtime | Rejected: conflicts with Julia as the sole first-party script runtime and adds a separate runtime/dependency/compatibility contract. |
| Rewrite source with regular expressions | Rejected: cannot reliably distinguish syntax, comments, strings, calls, operators, or nested control flow and risks silent semantic corruption. |
| Parse a defined subset and emit Julia | Selected proposal: supports a useful migration path while making unsupported syntax visible and keeping execution on the Julia boundary. |
| Translate every MATLAB feature up front | Deferred: scope is too broad to validate; toolboxes, classes, graphics, and runtime behavior require separate product and compatibility decisions. |

**Staged implementation and validation gates:**

1. **Specify the subset:** settle grammar, identifier/indexing disambiguation, matrix
   separator rules, diagnostic format, and explicit exclusions before broadening syntax.
   Add golden fixtures for accepted syntax and rejection fixtures for every exclusion
   category; verify source line/column reporting, precedence, matrix dimensions, and
   nested blocks.
2. **Validate translation semantics:** for each supported construct, compare expected
   results against MATLAB or Octave reference fixtures where available and document any
   cases validated only by hand-authored expectations. Unsupported syntax must be proven
   to fail before execution.
3. **Validate the Julia boundary:** run generated code through a pinned supported Julia
   kernel, check values and errors for representative matrices, indexing, operators, and
   control flow, and confirm the kernel receives Julia only.
4. **Integrate explicit UX:** preview generated Julia and diagnostics before execution;
   make Run File opt-in, preserve source-file context, and never auto-install packages or
   auto-run code during project open/import.
5. **Expand only with evidence:** add functions, MATLAB built-ins, or library mappings as
   individually specified, tested compatibility slices. Do not describe a partial subset
   as general MATLAB, MATLAB toolbox, or Octave compatibility.

**Consequences:** MATLAB becomes a source-compatibility/import workflow for Julia. The
feature can help users migrate supported scripts without introducing a MATLAB kernel or
altering the product's runtime boundary. Unsupported scripts require manual Julia
rewrites or remain outside the feature until a separately validated slice is proposed.
This ADR does not establish that the translator, Julia runtime adapter, or end-to-end
execution path is implemented.
