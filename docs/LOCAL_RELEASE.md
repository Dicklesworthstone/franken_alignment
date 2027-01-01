# Local gates and DSR release contract

## Current status

The project is a design/reference package. There is no production executable to release. The complete check last passed on 2027-01-01 UTC at `78b49d02`, with 11,835 tests ([receipt](../artifacts/execution/2027-01-01-official-check-receipt.json)). An earlier batch passed on 2026-09-08 ([epoch9](../artifacts/execution/2026-09-08-epoch9-receipt.json)). Compilation, rustfmt, Clippy and tests were **not run** in the revision 0.2 preparation environment; on 2026-09-06 the complete gate passed on one operator host under `nightly-2026-08-31` after the documented `cargo fmt --all` step (logs under `artifacts/execution/`), and failed under that host's rolling `nightly` because its toolchain directory lacks the rustfmt and clippy binaries. `cargo xtask release-check` deliberately returns failure. No fake public key, release target, host credential or GitHub ruleset ID is committed.

## Local development commands

From a clean, committed workspace, on an operator machine with rustup and configured RCH workers:

```bash
rustup show
# Format and review source before refreshing its reviewed manifest and committing:
rustup run nightly-2026-09-08 rustfmt --edition 2024 xtask/src/main.rs
# Run the frozen committed source remotely; local fallback is forbidden:
RCH_REQUIRE_REMOTE=1 rch exec --base HEAD --clean-overlay --no-overlay -- \
  cargo +nightly-2026-09-08 run --locked -p xtask -- check
```

The formatting command is an explicit preparation mutation because rustfmt was unavailable when this source was generated; it was applied and committed on 2026-09-06 (18 formatting diffs, no semantic change). Review/commit any formatting changes before freezing the release source. The current driver first checks the initial lockfile inventory, then source hygiene and the qualified compiler identity before source-snapshot, full dependency-admission, registry and concordance validation. The lockfile must be exactly the approved one, with three local packages and nine from outside. See [IMPLEMENTATION_STATUS](../IMPLEMENTATION_STATUS.md) for current source-bound results; the dated receipts above are historical. Concordance logs each bound input and emits `CONCORDANCE_JSON`; missing/dangling references stop the gate. The gate then uses `fmt --check`, `check`, `clippy` and `test`, and never fixes source while claiming it was unchanged. The owned std-only JSON reader is already qualified, so there is no serde wait or SKIP path. DSR must execute the same gate against a frozen, clean source snapshot. The source inventory command alone does not run tests.

## Do two build machines have the same compiler?

The version text does not tell. A `cargo` that was replaced by a script still prints the right version, and a flag in one
machine's own Cargo settings changes the code without a trace in this repository. So each machine writes down what it has:

```bash
# On every build machine, from the frozen commit, with the log kept outside the source folder:
cargo +nightly-2026-09-08 run --locked -p xtask -- toolchain-record > machine-1.log
# Then anywhere, with the logs of two or more machines:
cargo +nightly-2026-09-08 run --locked -p xtask -- toolchain-agree machine-1.log machine-2.log
```

The record is one line of JSON (`fa.toolchain_identity/1`). It holds the versions of rustc, Cargo, rustfmt and Clippy, the
SHA-256 of every file of these components and of the standard library, every Cargo setting and environment variable that can
change what is built, and the SHA-256 of the assembly that rustc makes of one small program. A log of a whole build may be
given as well, if it holds exactly one record.

`toolchain-agree` names every difference and refuses:

- a compiler other than the one in `registry/dependency_policy.json` (`operator_qualification`), even if all machines have it;
- parts of different nightlies on one machine;
- two records of the same machine, because one machine cannot confirm itself;
- a record that lacks a part, even if every machine lacks it.

It does not look at the linker or the system libraries, and it does not know whether the Rust project made the files. It
also cannot see a program that stands in front of the toolchain, such as a wrapper named `cargo` earlier in `PATH`. Only
Linux machines can be compared, since only there does the command know how to tell two machines apart. The record contains a
SHA-256 made from the machine's number, not the number itself. It can contain values of flags and paths from that machine's
Cargo settings, so read it before you publish it.

## Register the local quality gate

The fragment in [release/dsr-quality.fragment.yaml](../release/dsr-quality.fragment.yaml) belongs under the real DSR quality registry, normally `~/.config/dsr/repos.yaml`. Merge it into the existing registry; do not overwrite other projects. It uses the observed `tools`, `checks` and `required_checks` schema. The four required checks reject a dirty checkout, run the dedicated concordance and system-map commands, and run the complete gate. All Cargo invocations use the dated qualified nightly through RCH, with local fallback forbidden and no working-tree overlay. Run from the frozen Git toplevel; `--no-overlay` intentionally checks its committed revision. Keep logs outside that source root. Then:

```bash
dsr --json quality --tool franken_alignment --work-dir "$PWD"
```

`required_checks` are still executed when ordinary checks are skipped. Missing configuration, empty checks and dry runs cannot establish success. DSR's outer receipt captures command logs and source context; it does not turn the reference gate into production-readiness evidence.

On 2026-09-08 UTC, all three required checks passed on clean unchanged revision `2e60924598f5283b8eeab5482087db87f154f106`; both Cargo invocations ran remotely on `hz3`, and the complete gate passed 270 tests. [The integration record](../artifacts/execution/2026-09-08-epoch8-gate-integration.json) retains raw-log SHA-256 values, the DSR source fence and a fresh full-gate injected-defect refusal. The earlier failed DSR run remains retained as the trigger for the runtime-checkout repair. Configuration was supplied through an isolated `DSR_REPOS_FILE`; the global operator registry was not overwritten. New source still requires new execution.

DSR build/release reads a separate per-tool configuration under `~/.config/dsr/repos.d/`. Registering quality checks is not configuring native builds. No production build configuration is supplied here because the accepted binary/target/signing/host profile does not yet exist. This is a deliberate blocked gate, not an example with misleading placeholder secrets.

## Required production build contract

The future profile must name the repository/clean source root; exact release/tag identity; native/local-act hosts and target triples; feature sets; fully resolved nightly and toolchain identity; dependency closure; commands; private output directory; and exact primary asset names. DSR strict release configuration supports `release_contract`, `checksum_sidecar`, `exact_primary_assets`, `exact_additional_assets` and `minisign_public_key_file`; use them only with actual reviewed values. GitHub ruleset binding is an optional distribution governance control, not a hosted-runner dependency.

A strict build requires the complete target set, immutable clean sources and consistent resumed campaign identity. All build outputs/logs go outside the source closure. One failed target means no complete release manifest. A path-list hash is not a content commitment for an already dirty tree: require clean immutable roots or separately hash all relevant file contents. The compiler and dependency identities must be checked on every native host, not merely recorded on the controller.

## Required release ordering

`local source freeze -> dependency/toolchain admission -> required tests -> all-target build -> installation/upgrade checks -> exact signed manifest and proof closure -> explicit draft staging -> full remote verification -> final revalidation -> publish`.

When a production profile is qualified, the observed DSR command family is:

```text
dsr build franken_alignment --version <qualified-version> --parallel=2
dsr release franken_alignment <qualified-version> --draft --artifacts <sealed-output-dir> --no-dispatch
dsr release verify franken_alignment <qualified-version>
```

These are **future operational forms**, not runnable release instructions for revision 0.3. Do not use a generic hosted-CI fallback path, partial targets, or a broad ordinary checksum spot-check as the release proof. Build resume requires the exact original source/target/output identity; do not assume a similarly named release-resume path has equivalent implementation.

## Proof closure

The signed primary archive should contain the accepted source/dependency/toolchain identities, gate inventory, raw-log digests, benchmark manifests, feature readiness, artifact hashes and verification scope. Keeping the closure inside a signed primary simplifies exact upload/signature-set verification. Never sign a claim that a dry run executed, that a missing target passed, or that a prototype is a production broker.

The publication adapter verifies exact asset inventory, immutable remote asset identities and downloaded digest/signature bytes for every required target. Ambiguous publication yields an explicit unknown/exposure incident. Returning a release to draft can mitigate exposure but cannot prove it was never observable.

All checks run on operator machines. Optional GitHub workflow wrappers may be added for local act/native execution, but no hosted Actions status is a required input. This package intentionally contains no workflow until it can be tested in the actual local host profile.

Source basis: the fixed DSR ref and exact inspected files are listed in [SOURCE_REVIEW](SOURCE_REVIEW.md#doodlestein_self_releaser) and [foundation_audit.json](../registry/foundation_audit.json).
