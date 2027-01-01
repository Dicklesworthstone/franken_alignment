# Closed-universe dependency constitution

## Three different boundaries

**Product:** pure Rust, edition 2024, latest qualified nightly. Every FrankenAlignment crate forbids unsafe. No C/C++ FFI, libtorch, ONNX Runtime, Python, BLAS or foreign fallback. The one exception is `libc` in the Mac build, [described below](#the-first-packages-from-outside). Asupersync is the only async/concurrency runtime. Native tensor and graph operations use admitted FrankenSuite code.

**Foundation closure:** membership in the FrankenSuite is not sufficient admission. The actual target/feature graph, build scripts, proc macros, native linking, downloaded runtime artifacts and unsafe sites must be reviewed. The strict “no unsafe written here” claim is separate from the dependency unsafe ledger. Even std/toolchain/OS have trust assumptions; the product never markets this as a proof that all executed machine code is memory-safe.

**Operator infrastructure:** DSR, Git, rustup, the linker/toolchain and local host automation run outside the product. DSR's Bash/yq/jq or local act does not make the product a Python/Bash application. Optional foreign comparison oracles run in isolated evaluation lanes and cannot be a required production service or quietly linked dependency.

## Admission procedure

Record package identity `(name, source URL, exact revision/version, checksum)`, target, feature set, direct reason, complete build/runtime closure, owner and decision. Inspect Cargo metadata with `--format-version 1`; inspect the resolved graph rather than merely the workspace-member list. Do not use `--no-deps` as a transitive audit. Include target-specific and build dependencies. A lockfile pins package resolution; it does not itself prove which features were activated, what a build script did, or what runtime bytes a loader downloaded.

Allowed foundation candidates are the explicit packages from Asupersync and the reviewed FrankenSuite repositories. Fundamental exceptions such as serde require individual rows. The owner has approved [two exceptions](#the-first-packages-from-outside), `sha2` and, for Macs alone, `libc`. The name `ft-api` must not resolve to an unrelated registry package when the intended owned package is `frankentorch-api`.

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

The table is from September. On 2026-12-30 Cargo resolved the graph of every package that the plan wants to
use, for both targets: [what the foundations would bring along](FOUNDATION_CLOSURES.md). Two of them bring
nothing from outside, and Asupersync has a small core now. None is admitted. The official check compares
that inventory with the policy.

## Toolchain policy

`rust-toolchain.toml` tracks `nightly` for development. A release campaign must freeze a dated channel and full compiler identity across all hosts. Update locally with `rustup update nightly`, inspect `rustup show` and `rustc -Vv`, and run the full gates. Freeze compiler, Cargo, components, targets, linker/flags and source closure before a campaign. No mixed-nightly release. `xtask toolchain-record` and `toolchain-agree` compare the compilers of two machines file by file ([how](LOCAL_RELEASE.md#do-two-build-machines-have-the-same-compiler)); the linker is not part of that.

## Current enforceable scope

The admitted profile contains three local packages and nine from outside. `fa-reference` depends on `sha2`, `fa-journal` on `fa-reference`, and `xtask` on nothing. `xtask` refuses any other lockfile. It also reads the graph that Cargo reports for each target, refuses missing or malformed evidence, and checks features, dependencies, build scripts, proc macros, link declarations and where the source files lie. A package from outside passes only with an approved name and a row that agrees with the lockfile and with that graph. Metadata does not show every source include, runtime download or effect of a build. The qualified epoch2 receipt is in `artifacts/execution/2026-09-07-epoch2-receipt.json`; it does not justify relaxing the lock guard. `release-check` refuses release because production qualification is absent.

The epoch4 gate added verification of `registry/source_snapshot.json`: every regular file under its then-selected source/test roots, the named build/plan inputs, and the six embedded registries had to match its reviewed SHA-256 inventory exactly. Missing, changed, unlisted and symlinked inputs refuse. The manifest is operator data, outside its own input set; changing it is a review decision, not evidence that new source passed. Refresh it only after reviewing the selected source/input closure, then execute a new gate against that frozen selection. This is an enumerated current compile-input closure, not a generic Rust include resolver. Host SHA-256 tools are trusted operator infrastructure, and an outer freeze is required against concurrent mutation. [The retained receipt](../artifacts/execution/2026-09-07-epoch4-receipt.json) proves execution for that selected snapshot only.

Official tool contracts: [rustup toolchains](https://rust-lang.github.io/rustup/concepts/toolchains.html), [rustup overrides](https://rust-lang.github.io/rustup/overrides.html), and [Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html). These explain tool behavior; the stricter admission policy above is this project's design.


## The first packages from outside

On 2026-12-28 the owner approved `sha2`, so that a judge's sealed vote can be protected by
SHA-256 instead of a checksum that anyone can match on purpose. The owner also approved `libc`
for the Mac build alone, as an exception to the rule against C. The Linux build, where the live
service runs, does not contain it, and the gate refuses it there.

| Package | Why it is there | Unsafe code |
|---|---|---|
| `sha2` 0.11.3 | SHA-256 | Yes. The parts for x86-64, for Apple processors and the plain version were read |
| `digest` 0.11.3 | The common interface of hash functions | Forbidden by the crate |
| `block-buffer` 0.12.3 | Collects input into blocks | Yes, read |
| `crypto-common` 0.2.2 | Shared type definitions | Forbidden by the crate |
| `hybrid-array` 0.4.16 | Arrays whose length is a type | Yes, read |
| `typenum` 1.20.1 | Numbers as types | Forbidden by the crate |
| `cfg-if` 1.0.5 | Selects code by platform | None |
| `cpufeatures` 0.3.1 | Asks the processor whether it has SHA instructions | Yes. The parts for x86-64 and Apple were read |
| `libc` 0.2.192, Macs only | `cpufeatures` needs one of its functions there, `sysctlbyname` | Yes, its declarations of C functions were not read |

Not read either: the SHA-512 code in `sha2`, and what `sha2` and `cpufeatures` contain for other
processors. Neither is used in these two builds.

A package is built only when three things agree: the lockfile text in `xtask/src/main.rs`, its row
in [`registry/dependency_policy.json`](../registry/dependency_policy.json), and the graph that Cargo
reports for the target. The row fixes its version, checksum, features and dependencies for each
target. Approving a name takes a change to `xtask/src/external_rows.rs` as well, so a new row alone
admits nothing.

One build script is allowed, that of `libc` 0.2.192 on Macs. It asks `rustc` for its version, reads
environment variables and prints compiler settings. `cpufeatures` stays at 0.3.1 because 0.3.2 adds
a build script on every platform.

What this does not show:

- Cargo compares a download with its checksum only when it unpacks it. The official check therefore
  unpacks every archive again, after comparing it with the approved checksum, and compares each file
  with the copy that Cargo builds from. Somebody who changes a file between this check and the build
  is not found, and neither is a changed Cargo, compiler or `tar`.
- Reading the unsafe code found no fault. That does not prove there is none.
- The approval covers these nine packages in these versions. No package of Asupersync or the
  FrankenSuite is admitted by it. [What each would bring along](FOUNDATION_CLOSURES.md) is listed.

## Reviewed local closure and policy binding

The initial inventory uses one normalized source descriptor and one row for each of the three local packages. Each row references the same reviewed workspace snapshot, names its exact version and manifest, enumerates the target profiles, and carries its reason, owner, decision, date, evidence, build closure and runtime review. The descriptor records the repository URL and SHA-256 of the source-manifest bytes; each row records its exact package version. The gate establishes this content identity. Git base/overlay provenance belongs to the outer RCH receipt: its frozen source archive contains no Git history, so the inner gate makes no ancestry claim. Target feature sets remain normalized in `target_profiles` and are checked against newly collected metadata. Both the Apple and Linux target profiles are mandatory; jointly deleting a profile and its row references refuses.

The first review, at `5e947702bb68c1852d1237895ebd069d88e58c1e`, covered seven `fa-reference` files that only modelled state in memory. The package has grown since. The table says what the code of the three packages reaches now. Test-only code is set aside except in the first two rows, and the one function of the library that starts a program was read.

| What the code can reach | Where |
|---|---|
| Unsafe code, foreign functions, inline assembly, build scripts | None in any package, tests included |
| TCP, UDP, name lookup | None. `std::net` appears only for `Shutdown`, the argument that closes a Unix socket |
| Unix sockets | The library uses sockets the host hands it, and checks the peer's user and process on Linux. It never binds or connects one. The example programs do, at paths given in their profiles |
| Other programs | One place in the library: `helper_processes.rs` starts a reviewed helper by absolute path, with a cleared environment and one end of a socket pair as input. The examples start programs only through it. `xtask` runs Cargo, rustc, `tar` and the host's SHA-256 tool. For the formal checks it also runs Lean's `lake` and Java with TLC, where they are installed |
| File writes | Four `fa-journal` files, which hold the append-only journal, and six in `fa-reference`: the publication endpoint, the publication journal, two generation archives, probe training output and evaluation output. `xtask` writes TLC's settings and the unpacked archives into temporary folders of its own and removes them afterwards |
| File reads | Four files of `fa-journal` and fifteen of `fa-reference`. The journals, the two generation archives and the publication endpoint read back what they wrote. The rest reads what the operator names: model settings, tokenizers and weights, training and evaluation plans, probe files, evidence, a helper's profile, a perimeter inventory. The perimeter check lists folders and follows links. The examples read their settings, checkpoints and `/dev/urandom`. `xtask` reads the workspace, Cargo's store and the paths on its command line |
| Environment variables | None read by either library. The helper program and `xtask` read their command lines. `xtask` also reads where Lean and TLC are installed: `ELAN_HOME`, `HOME`, `PATH` and `TLA2TOOLS_JAR`. `toolchain-record` also copies the variables that can change a build, such as `RUSTFLAGS`, into its record |
| Clock | One place in the library, the deadline of a native helper process. Every other time is supplied by the host |
| Randomness | None in either library; seeds and salts are supplied by the host. The example programs read `/dev/urandom` for review codes and salts |
| Files compiled in from outside the scanned folders | Ten, exactly those the gate names in `EMBEDDED_INPUTS` |

The official check compares five of these rows with the code: the internet, sockets, other programs,
file changes and file reads. The policy names every file that opens a socket, starts a program, changes
files or reads them, examples included. A file that is missing from a list is refused, and so is one that no
longer belongs there. The check ([`os_reach.rs`](../xtask/src/os_reach.rs)) begins at the targets that
Cargo reports and follows every `mod`, as the compiler does, so a file's name does not decide whether it
counts as a test. It also refuses a Rust file that nothing compiles, because tests in it would never
run. Until 2026-12-28 the policy said that both libraries work in memory only. That had
long been wrong, and nothing compared it with the code.

The same check follows `include_str!` and `include_bytes!`, tests included, and refuses a file that is
compiled in without being in the reviewed snapshot. Until 2027-01-01 three such files were missing there.

`web/engine` is not covered by any of this. It runs the demonstrations on the website in a browser, is a
workspace of its own and is not part of a release. So `wasm32` is no target of the product.

Reading means contents. Who owns a file and whether it exists is asked in more places, and none of them is
on the list. The names of the tools that `xtask` starts are compared only with a fixed list in the
code, `cargo`, `rustc`, `sha256sum`, `shasum`, `tar`, `lake` and `java`. Nothing looks for a further one, but
the file that starts it has to be on the list of those that start programs.

It reads words. A name that a macro puts together from pieces is not seen, and a program that is started
may use the internet itself. The other rows come from a pattern scan of 2026-12-25, which can miss an
unusual spelling. None of this replaces reading the source.

The reviewed xtask paths intentionally read workspace/operator files and invoke Cargo, rustc, `tar` and SHA-256 utilities, and for the formal checks `lake` and `java`. Its non-test Rust entry points contain no direct networking or dynamic-loader calls and download no artifacts themselves. These executables and their effects remain trusted operator infrastructure; `std`, OS and toolchain are explicit trust boundaries. Tests create and remove owned temporary sandboxes, run real Cargo/hash subprocesses and an intentionally refusing operator command. These facts describe the inspected local code, not the hidden behavior or authenticity of operator binaries. New source must be reviewed and rebound before it receives the same scope of admission.

The policy records what each local package depends on: `fa-reference` on `sha2`, `fa-journal` on `fa-reference`, `xtask` on nothing. Their build-dependency, build-script, proc-macro and native-link sets are empty, and the metadata checker enforces that independently. xtask's operator tools are named rather than calling its runtime closure empty. The fields a row for an outside package must have are checked too, and a missing one refuses. Foundation admissions remain empty, and donor feature audits remain pending.


The admission evaluator compares exact `(source, name, version)` identities, target scopes, resolved edges and activated features. The live metadata path supplies the actual observed graph; missing collection or unreadable graph data remains Unknown and refuses. Hypothetical reviewed rows in compiler unit tests exercise allowed and forbidden target/source cases through this same evaluator. They are not real donor admissions. The tests in `xtask/src/external_rows_tests.rs` use the real rows and the real graph of both targets, and change one thing at a time.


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
