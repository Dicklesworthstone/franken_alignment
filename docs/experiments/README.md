# Experiment Preregistration Convention and Freeze Procedure

## Scope and Founding Basis

This directory holds frozen experimental protocols for the 21 research hypotheses (`H1`–`H21`) registered in `registry/claims.json` and tracked by the preregistration ledger `registry/experiments.json` (plan §§2.4, 20, 25.7; invariant `FA-INV-019`; founding idea `FI-A18`: no risk theater, including in the science).

A protocol file documents the exact experimental design before confirmatory data collection begins. Exploratory pilots and harness smoke checks must be explicitly labeled as exploratory and separated from confirmatory runs. Any result whose protocol digest was recorded after confirmatory data collection began (`frozen_on > result_collected_on`) is exploratory and cannot be promoted in `registry/claims.json`.

## File Naming Convention

- Every preregistered hypothesis `H<n>` (`n` in `1..=21`) has one canonical protocol document at `docs/experiments/H<n>.md`.
- A corrected protocol is a new file, `docs/experiments/H<n>.v2.md`, then `H<n>.v3.md`. The earlier file stays as it was frozen.
- A version that is still being written says `draft, not frozen` and is not listed in the ledger. No run may cite it.
- `docs/experiments/TEMPLATE.md` defines the canonical structure and required headings.

## Required Sections

Every `docs/experiments/H<n>.md` file must include the following second-level Markdown headings (`## <Heading>`) in order:

1. `## Question` — The falsifiable scientific question, founding root (`FI-*`), and exact scope boundary.
2. `## Treatments` — The experimental arms, ladder rungs, or policy configurations under comparison.
3. `## Outcomes` — Primary and secondary metrics, exact denominators (both unconditional and attack-conditioned), and countermetrics fixed in advance (`FA-INV-019`).
4. `## Controls` — Matched-cost baselines, negative/contaminated controls, holdout strata, and invariant checks required on every trial.
5. `## Sample Size` — Planned trial counts, stratum minimums, and stopping rules fixed before confirmatory execution.
6. `## Confidence Method` — Statistical estimator, uncertainty interval construction, multiple-comparison handling, and handling of delayed or censored labels.
7. `## Kill Criterion` — Exact quantitative or structural falsification condition and the mandatory architectural consequence if falsified.
8. `## Bound Identities` — Exact model, tokenizer, codec, policy, dataset/split, and harness identities pinned by the protocol.

## Freeze Procedure

To preregister hypothesis `H<n>` before confirmatory data collection:

1. Author `docs/experiments/H<n>.md` from `docs/experiments/TEMPLATE.md` with all eight required sections populated and all denominators, countermetrics, and kill criteria fixed.
2. Compute the lowercase hexadecimal SHA-256 digest of `docs/experiments/H<n>.md`:
   ```bash
   sha256sum docs/experiments/H<n>.md
   ```
3. Update the `H<n>` entry in `registry/experiments.json`:
   - Set `"protocol_path": "docs/experiments/H<n>.md"`.
   - Set `"protocol_digest"` to the 64-character lowercase hex SHA-256 digest.
   - Set `"frozen_on"` to the UTC freeze date (`YYYY-MM-DD`).
   - Populate `"bound_identities"` with the non-empty list of bound identity keys/pins declared in `## Bound Identities`.
   - Keep `"result_artifact": null` and `"result_digest": null`.
   - Set `"status": "preregistered"`.
4. Verify the ledger with `cargo run --locked -p xtask -- check` (or `cargo run --locked -p xtask -- experiments-check`).

## Correcting a Frozen Protocol

A frozen file is never edited, and a mistake in it must not be permanent either. Write the next version, freeze it like the first, and list every earlier version in the hypothesis's row under `"supersedes"`, oldest first:

```json
"supersedes": [{
  "protocol_path": "docs/experiments/H<n>.md",
  "protocol_digest": "<its digest, unchanged>",
  "frozen_on": "<its date, unchanged>",
  "reason": "<why it was replaced>"
}]
```

The validator still checks the earlier files. It refuses a changed file (`superseded_protocol_changed`), a missing one (`missing_superseded_protocol`), a skipped number (`protocol_version_gap`), dates out of order (`superseded_freeze_order`) and an entry without a reason (`invalid_supersedes`).

## Measuring a Part

Some measurements answer part of an experiment before it can be run, such as what gives a rewind away. List them in the row under `"component_results"`, each with `"measures"`, `"result_artifact"`, `"result_digest"` and `"result_collected_on"`. The validator binds each file by its digest. A measured part never changes the status of the row, and `registry/claims.json` may not cite it as a result.

## Closing a Task That Asks for a Measurement

`registry/experiments.json` also names the tracker tasks that ask for a measured result, under `"measurement_tasks"`. Add a row when you create such a task:

```json
{
  "task": "franken_alignment-rewind-evaluation-sip.2",
  "asks_for": "the four arms under the frozen protocol",
  "scope": "whole",
  "hypotheses": ["H17"],
  "result_artifact": null,
  "result_digest": null
}
```

Use `whole` when closing the task says that the hypothesis was tested, and `part` when it says only that something about it was measured. Before you close the task, fill in the file and its SHA-256. The file must also be recorded in the row of one of the task's hypotheses, as its result or under `"component_results"`. A `whole` task also needs every one of its hypotheses to be `executed`.

`xtask check` refuses a named result that is missing, has changed or belongs to another hypothesis, and a listed task that the tracker shows as closed without a result. `xtask readiness-report` refuses the same. It also shows closing sentences that several tasks share, and closed tasks whose roadmap packet is unfinished, but refuses nothing for those: one test run can finish several coding tasks.

The report also says what can be started. `br ready` decides that. `bv` only recommends, and the exported file may be behind the tracker's database. So give the report what the tools say, as saved files. It changes nothing in the tracker:

```sh
br ready --json --limit 0 > ready.json
br sync --status --json > database.json
bv --robot-triage > recommended.json
xtask readiness-report --ready ready.json --database database.json --recommended recommended.json
```

It names every task about which they differ. Without an answer the state is `unknown`, never good. For a started task it shows the last change and `worked_on=unknown`, because a quiet task is not an abandoned one. It refuses a roadmap packet without a task, two tasks for one whole packet, and tasks that do not keep the order of the roadmap.

The rule cannot tell whether a result is right, and it does not find a measuring task that nobody listed.

## Result Recording and Claim Promotion Rule

When confirmatory execution completes under a frozen protocol:

1. Retain the raw result artifact outside frozen source roots (for example under `artifacts/experiments/`) and compute its SHA-256 digest.
2. Record `"result_artifact"`, `"result_digest"`, and `"result_collected_on"` (`YYYY-MM-DD`) in `registry/experiments.json`, and transition `"status"` to `"executed"` (or `"exploratory"` if `frozen_on > result_collected_on` or if any bound identity drifted without a new preregistration).
3. The xtask experiments-ledger validator enforces that:
   - No hypothesis in `registry/claims.json` (`class == "hypothesis"`) may leave `"status": "unmeasured"` or attach `"result_artifacts"` unless its `registry/experiments.json` row has `"status": "executed"`, a verified `protocol_digest`, a verified `result_digest`, and `frozen_on <= result_collected_on`.
   - Any modification to a frozen `docs/experiments/H<n>.md` file invalidates its recorded `protocol_digest` and fails static validation unless re-frozen prior to confirmatory data collection.
