# Closed-universe dependency constitution

## Three different boundaries

**Product:** pure Rust, edition 2024, latest qualified nightly. Every FrankenAlignment crate forbids unsafe. No C/C++ FFI, libtorch, ONNX Runtime, Python, BLAS or foreign fallback. Asupersync is the only async/concurrency runtime. Native tensor and graph operations use admitted FrankenSuite code.

**Foundation closure:** membership in the FrankenSuite is not sufficient admission. The actual target/feature graph, build scripts, proc macros, native linking, downloaded runtime artifacts and unsafe sites must be reviewed. The strict “no unsafe written here” claim is separate from the dependency unsafe ledger. Even std/toolchain/OS have trust assumptions; the product never markets this as a proof that all executed machine code is memory-safe.

**Operator infrastructure:** DSR, Git, rustup, the linker/toolchain and local host automation run outside the product. DSR's Bash/yq/jq or local act does not make the product a Python/Bash application. Optional foreign comparison oracles run in isolated evaluation lanes and cannot be a required production service or quietly linked dependency.

## Admission procedure

Record package identity `(name, source URL, exact revision/version, checksum)`, target, feature set, direct reason, complete build/runtime closure, owner and decision. Inspect Cargo metadata with `--format-version 1`; inspect the resolved graph rather than merely the workspace-member list. Do not use `--no-deps` as a transitive audit. Include target-specific and build dependencies. A lockfile pins package resolution; it does not itself prove which features were activated, what a build script did, or what runtime bytes a loader downloaded.

Allowed foundation candidates are the explicit packages from Asupersync and the reviewed FrankenSuite repositories. Fundamental exceptions such as serde require individual rows. No external exceptions are currently admitted to the reference workspace. The name `ft-api` must not resolve to an unrelated registry package when the intended owned package is `frankentorch-api`.

Before admission, use an upstream feature split or a narrowly factored owned crate where practical. Preserve provenance and differential tests for any extraction. A duplicate in-house crypto implementation is not preferable to an existing audited foundation primitive merely to shrink a manifest; use the reviewed foundation interface and exact crypto profile, with no plaintext fallback.

## Concrete blockers found in the review

| Surface | Observed issue | Required route |
|---|---|---|
| FS MVCC | Mandatory compression/synchronization dependencies despite an empty default feature set | Split representation/codec/runtime concerns; choose admitted pure-Rust codecs and Asupersync-owned synchronization |
| Search/reranker | Heavy default/mandatory model-loader and support closure | Native-only feature closure and upstream factoring; verify no dynamic ONNX fallback |
| NumPy linalg | Default parallel activation plus mandatory helpers | Disable/factor Rayon; review small scalar helpers individually; no Python facade |
| Torch | Package names differ from directory names; capture ABI not implied by facade | Pin exact owned packages; explicit native model/tap/gradient bridge |
| ATP | Native and compatibility actor surfaces are distinct | Use native Asupersync bridge, not tokio compatibility |
| NetworkX | Dense cut and allocation-heavy generic views | Safe sparse representation plus explicit projection/cursor bridge and oracle tests |
| FMD | CLI can load assets; core can remain IO-free | Link core-only review profile; external active assets prohibited |

These are source-level admission blockers, not declarations that the donor repositories are unusable.

## Toolchain policy

`rust-toolchain.toml` tracks `nightly` for development. A release campaign must freeze a dated channel and full compiler identity across all hosts. Update locally with `rustup update nightly`, inspect `rustup show` and `rustc -Vv`, and run the full gates. Freeze compiler, Cargo, components, targets, linker/flags and source closure before a campaign. No mixed-nightly release.

## Current enforceable scope

The admitted profile contains exactly three local packages and no external one: `fa-reference` and `xtask`, which depend on nothing, and `fa-journal`, which depends on `fa-reference`. `xtask` rejects any lockfile outside that inventory. This intentionally crude guard is sound for this closed inventory, not a general parser or future package-policy engine. Expanding it requires implementing the complete target-feature/source admission gate first. The 2026-09-07 owned xtask additionally parses actual per-target Cargo metadata, rejects missing or malformed graph evidence, checks feature sets and build/proc-macro/link declarations, and confines actual manifest and target source paths. Its closed-inventory compiler unconditionally refuses external packages; metadata does not inspect all source includes, runtime downloads or build effects. The qualified epoch2 receipt is in `artifacts/execution/2026-09-07-epoch2-receipt.json`; it does not justify relaxing the lock guard. `release-check` refuses release because production qualification is absent.

The epoch4 gate added verification of `registry/source_snapshot.json`: every regular file under its then-selected source/test roots, the named build/plan inputs, and the six embedded registries had to match its reviewed SHA-256 inventory exactly. Missing, changed, unlisted and symlinked inputs refuse. The manifest is operator data, outside its own input set; changing it is a review decision, not evidence that new source passed. Refresh it only after reviewing the selected source/input closure, then execute a new gate against that frozen selection. This is an enumerated current compile-input closure, not a generic Rust include resolver. Host SHA-256 tools are trusted operator infrastructure, and an outer freeze is required against concurrent mutation. [The retained receipt](../artifacts/execution/2026-09-07-epoch4-receipt.json) proves execution for that selected snapshot only.

Official tool contracts: [rustup toolchains](https://rust-lang.github.io/rustup/concepts/toolchains.html), [rustup overrides](https://rust-lang.github.io/rustup/overrides.html), and [Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html). These explain tool behavior; the stricter admission policy above is this project's design.


## Reviewed local closure and policy binding

The initial inventory uses one normalized source descriptor and one row for each of the three local packages. Each row references the same reviewed workspace snapshot, names its exact version and manifest, enumerates the target profiles, and carries its reason, owner, decision, date, evidence, build closure and runtime review. The descriptor records the repository URL and SHA-256 of the source-manifest bytes; each row records its exact package version. The gate establishes this content identity. Git base/overlay provenance belongs to the outer RCH receipt: its frozen source archive contains no Git history, so the inner gate makes no ancestry claim. Target feature sets remain normalized in `target_profiles` and are checked against newly collected metadata. Both the Apple and Linux target profiles are mandatory; jointly deleting a profile and its row references refuses.

The first review, at `5e947702bb68c1852d1237895ebd069d88e58c1e`, covered seven `fa-reference` files that only modelled state in memory. The package has grown since, and on 2026-12-25 a pattern scan of every Rust file in the three packages, 3,023 of them, comments excluded, found the following. Test-only code was set aside except in the first two rows, and the one function that starts a program was read.

| What the code can reach | Where |
|---|---|
| Unsafe code, foreign functions, inline assembly, build scripts | None in any package, tests included |
| TCP, UDP, name lookup | None. `std::net` appears only for `Shutdown`, the argument that closes a Unix socket |
| Unix sockets | The library uses sockets the host hands it, and checks the peer's user and process on Linux. It never binds or connects one. The example programs do, at paths given in their profiles |
| Other programs | One place in the library: `helper_processes.rs` starts a reviewed helper by absolute path, with a cleared environment and one end of a socket pair as input. The examples start programs only through it. `xtask` runs Cargo, rustc and the host's SHA-256 tool |
| File writes | Four `fa-journal` files, which hold the append-only journal, and six in `fa-reference`: the publication endpoint, the publication journal, two generation archives, probe training output and evaluation output |
| Environment variables | None read by either library. The helper program and `xtask` read their command lines |
| Clock | One place in the library, the deadline of a native helper process. Every other time is supplied by the host |
| Randomness | None in either library; seeds and salts are supplied by the host. The example programs read `/dev/urandom` for review codes and salts |
| Files compiled in from outside the scanned folders | Seven, exactly those the gate names in `EMBEDDED_INPUTS` |

A pattern scan can miss an unusual spelling. It supports the review of a source snapshot and does not replace it.

The reviewed xtask paths intentionally read workspace/operator files and invoke Cargo, rustc and SHA-256 utilities. Its non-test Rust entry points contain no direct networking or dynamic-loader calls and download no artifacts themselves. Cargo/rustc/hash executables and their effects remain trusted operator infrastructure; `std`, OS and toolchain are explicit trust boundaries. Tests create and remove owned temporary sandboxes, run real Cargo/hash subprocesses and an intentionally refusing operator command. These facts describe the inspected local code, not the hidden behavior or authenticity of operator binaries. New source must be reviewed and rebound before it receives the same scope of admission.

The policy records empty local dependency/build-dependency/build-script/proc-macro/native-link sets because the actual local graph is empty; the metadata checker independently enforces those facts. It records xtask's operator tools explicitly rather than calling its runtime closure empty. Future external field requirements are executable contract data. Missing requirements or permissive external flags refuse; external rows, exceptions and foundation admissions remain empty, and donor feature audits remain pending.


The admission evaluator compares exact `(source, name, version)` identities, target scopes, resolved edges and activated features. The live metadata path supplies the actual observed graph; missing collection or unreadable graph data remains Unknown and refuses. Hypothetical reviewed rows in compiler unit tests exercise allowed and forbidden target/source cases through this same evaluator. They are not real donor admissions: the separately enforced current policy and lock guard admit only the three local packages.


## 2026-10-24 closure-discovery repair

This section records the state on that date, when `fa-journal` was not yet
admitted. The current scope is at the top of this page.

Source discovery now includes all eight selected roots: `fa-reference` source,
tests, examples and fixtures; `fa-journal` source and tests; and xtask source
and tests. Explicit inputs also include the journal manifest. Unlisted files
in these roots and same-path changes to reviewed journal/operator inputs refuse
through the original inventory and digest checks. The existing traversal, byte
and hash-argument limits are unchanged. This repairs omitted inputs; it does
not refresh the reviewed manifest, approve the journal, or inspect all arbitrary
Rust includes and runtime dependencies.

The real metadata collection test retains all three actual package identities
and the journal-to-reference edge, then demonstrates that the original closed
two-package policy refuses that graph. Observation never grants admission. The
full driver still stops at its unchanged lock guard; the reviewed local closure,
package admission, Clippy and complete target qualification remain required.

Registry reference-test lookup now distinguishes conditional language-feature
declarations from conditional hiding or ignoring of tests. Only a sole
`feature(...)` payload receives lexical eligibility; conditional `ignore`,
`cfg`, nested conditionals and mixed payloads still refuse. This lookup proves
that a declaration is present, not that it compiled, ran or proved an invariant.
