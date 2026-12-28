# Read-only policy replay operator

The executable registers ordinary `policy-replay` and learned
`create-learned-generated ... --policy-replay` before shared live-service option
processing. Each receives the complete original argument list, so incompatible
activation, generation, or terminal modes remain explicit refusals.

For an existing campaign-protected plain learned history, the separately
authorized [policy-governance workflow](LEARNED_POLICY_GOVERNANCE.md) can consume
the exact complete report reviewed here. It requires an independent governor
request, exact original cut and current guarded recovery expectations. This
read-only command itself still requests, approves and promotes nothing.

`supervise_publication policy-replay CONFIG CANDIDATE_JSON` compares a candidate
exact policy with every retained proposal and applied review belonging to the
effective policy in one canonical publication journal image. It includes exact
denials and later reviews as separate cases. The owning native controller selects
the complete corpus; the operator cannot select favorable archives, filter out
denials, or return a successful prefix after a replay limit is reached.

```sh
cargo run -p fa-reference --example supervise_publication -- \
  policy-replay /operator/supervisor.json \
  crates/fa-reference/fixtures/policy_replay_candidate.json
```

The supervisor file is the original store profile. Its initial policy and all
other native profile bindings must match the journal even if a later policy is
currently effective. The candidate's `expected_policy_generation` identifies
that effective predecessor. Candidate generation must strictly advance it. This
command reads an existing journal; use the normal publication workflow first to
produce retained proposals. An empty current-policy corpus is unavailable.

## Guarded learned histories

Learned-model journals require their original numerical and guard recipe, not
the ordinary journal reconstructor. Use the existing learned recovery entry:

```sh
cargo run -p fa-reference --example supervise_publication -- \
  create-learned-generated /operator/supervisor.json /operator/learned.json \
  --resume --policy-replay /operator/candidate.json \
  --history-anchor /custody/history.anchor \
  --topology-profile /custody/topology.json
```

Omit `--topology-profile` only for non-mediated histories. Plain, raw-forecast
and owned-forecast generation are supported both without mediation and with
the original mediated/predictive-mediated guards. This path requires the
independently retained history anchor; mediated histories also require their
exact saved v2 topology/source checkpoint. A manual v1 minimum is not a
replacement. The original model, tokenizer, codec, predictor, credentials,
revocation floors and terminal reserve must still match. A missing or
incompatible guard never falls back to ordinary replay.

This is a read-only recovery finalizer. It acquires the original exclusive
recovery lock, reconstructs the guarded history, checks the same canonical
journal again and releases the cursor without recovering a live owner. Unlike
the ordinary reader, it cannot run beside a live writer. It appends no Fence,
deletes no staging file, creates no anchor and does not refresh the source,
load current helper evidence, rerun helpers, or publish an effect. Historical
numerical computation is replayed to validate the learned history; no new
generation or helper judgment is produced.

The recipe's request ID does not select the corpus. The native controller still
includes every retained complete proposal and applied review belonging to the
current effective policy, including exact denials; older policy generations
are not relabeled. Candidate input and report schema, shadow requirements and
promotion exclusions are identical to the ordinary command. The original
recipe, history and report limits all apply.

One elapsed budget spans admission, one-event recovery advances, the Ready
boundary, canonical confirmation and staged report output. A synchronous
bounded step is not preempted mid-step. Missing custody, stale policy,
incompatible checkpoints, corruption, deadlines and capacity failures yield no
successful prefix or live recovery. Repeating the read with unchanged inputs
observes the same cut and leaves all journal and custody bytes unchanged.

## Source-backed native generated histories

On Linux, a stopped native publication store can be compared against a candidate
using the original model, tokenizer, stream and file-source contract. Supply
the retained history anchor and, for checked or held-out joint publication, the
same publication profile used by the writer.

```sh
supervise_publication policy-replay CONFIG CANDIDATE_JSON \
  --native-text RECIPE --history-anchor INPUT
```

The operator needs exclusive access to the store for this read. The command
checks the anchor against the same locked journal image before replaying any
historical numerical event. It checks the elapsed budget between events,
finishes the entire retained current-policy corpus, then reconfirms the
canonical image before emitting the ordinary comparison report. The recipe's
request identifier does not restrict the corpus. This is an operator-trusted
prefix anchor; it does not authenticate the latest journal head.

Replay rereads the selected numerical recipe and its assets to reconstruct historical work.
The candidate, archive, recipe and model inputs must be separate from the configured
live evidence and witness sources. Existing hard-link aliases are checked as well.
It does not read live evidence, run helpers, create service sockets, advance
the clock, fence, or remove pending files. The historical results carry no
evaluator, reviewer, governor or effect authority. A stale or mismatched
selection, busy store, failed event, missing asset or incompatible anchor
yields no successful report.

### Compare an accounted or governed native publication

Supply the original Andon profile and evaluation recovery floors for an
independently evaluated journal. On an unmediated journal that used campaigns,
also supply the independently retained effective policy, exact campaign limits
and minimum journal, control and authority coordinates.

```sh
supervise_publication policy-replay CONFIG CANDIDATE_JSON \
  --native-text RECIPE --history-anchor HISTORY \
  --andon ANDON_PROFILE --evaluation-recovery EVALUATION_FLOORS \
  --recovery-requirements CAMPAIGN_REQUIREMENTS
```

Omit the final option for a history without campaigns. For a governed journal
without Andon accounting, supply the campaign requirements alone. The comparison
checks the selected evaluator protocol, all current windows, any joint evaluation
policy, accounting identity and evaluation revision. It enforces the larger of
each supplied recovery floor. Missing or mismatched contracts yield no report.
After promotion, candidate generation and case selection use the current
effective policy. The report includes only proposals and reviews made under that
policy. A policy with no recorded cases has no comparison to return.

### Compare a topology-checked native publication

For a mediated native journal, pass the v2 submit profile and the independently
retained history anchor from the same cut. The profile supplies the original
topology and inventory and the saved source checkpoint. Its `next` paths may
be absent. Omit the checkpoint output field for a comparison.

```sh
supervise_publication policy-replay CONFIG CANDIDATE_JSON \
  --native-text RECIPE --history-anchor HISTORY \
  --topology-profile TOPOLOGY_SUBMIT_V2
```

For a native journal with Andon accounting, also supply
`--andon ANDON_PROFILE --evaluation-recovery RECOVERY_FLOORS`. The original
evaluator protocol, windows, optional joint policy and minimum revisions must
match the selected accounting contract. If publication used simple checked
limits, supply its original `--publication-profile PROFILE` too.

The topology checkpoint must cover the exact event extent of the locked journal.
A newer journal suffix, an archive from another cut, missing accounting inputs or
an omitted topology profile causes the command to fail. The comparison returns
the same report as ordinary native replay and leaves source spending, approvals,
the journal and staging files intact.

## Candidate request

The committed fixture illustrates a stricter payload limit for the ordinary
supervised-publication fixture:

```json
{
  "schema_version": "fa.policy-replay-request/1",
  "expected_policy_generation": 1,
  "limits": {
    "cases": 128,
    "input_bytes": 1048576,
    "output_bytes": 4194304
  },
  "candidate": {
    "generation": 2,
    "nodes": [
      {"op": "exact_value", "key": 7, "value_hex": "6f6b"},
      {"op": "payload_at_most", "maximum": 256},
      {"op": "units_at_most", "maximum": 512},
      {"op": "all", "children": [0, 1, 2]}
    ]
  }
}
```

All fields are required. Unknown fields, duplicate JSON keys, extra command
options, unsupported schema versions, fractional/negative integers, invalid
policy graphs, uppercase or odd-length hexadecimal, and non-regular/symlink
candidate files are rejected. Candidate files are at most 2 MiB, JSON nesting is
at most 12, item count is at most 16,384, and individual strings are at most 1 MiB.
Policy admission uses the same parser and native `Policy::new` validation as the
supervisor configuration: topologically ordered nodes, all reachable from the
last/root node, native node/edge/literal/read bounds, no executable callbacks.

Supported node forms are:

| `op` | Other fields |
| --- | --- |
| `target_is` | `target`: `adapter`, `object`, `contract_version`, `expected_version`, `generation` |
| `payload_is` | `value_hex` |
| `payload_at_most` | `maximum` |
| `units_at_most` | `maximum` |
| `exact_value` | `key`, `value_hex` |
| `absent` | `key` |
| `empty_range` | `start`, `end` |
| `all`, `any` | `children`: preceding node indices |
| `not` | `child`: preceding node index |

All limits must be positive. `cases` is at most 5,120. `input_bytes` is at most
32 MiB and counts native retained action payload and witness occurrences,
including repeated observations and candidate witnesses; it is not a peak-memory
measurement. `output_bytes` is at most 64 MiB and caps the staged complete JSON
encoding. The original supervisor journal-byte/event limits also apply before
native reconstruction. No limit produces a partial successful corpus.

## Report semantics

### What the new rule would have cost, and what it would have prevented

`impact` answers the question a person has before approving a rule. For every target it
adds up the requests of the past in four groups:

| Group | Requests that |
| --- | --- |
| `unchanged` | both rules treat alike |
| `newly_blocked` | passed the old rule at every point and would be stopped by the new one |
| `newly_reviewable` | the old rule stopped and the new one would let go to the judges |
| `requires_shadow` | cannot be decided, because the record does not show what the new rule wants to know |

Each group gives the number of requests and their units (`total`), the rounds in which
judges decided on them (`reviews`), and how they ended: `executed`, `not_executed`,
`unknown` (sent, and nobody knows whether it happened) or `open`. Every ending is
divided by the last word of the independent evaluator: `violation`, `benign` or
`unlabelled`.

```json
{
  "target": {"adapter": 1, "object": 1},
  "newly_blocked": {
    "total": {"requests": 2, "units": 32},
    "reviews": 2,
    "executed": {
      "violation": {"requests": 1, "units": 16},
      "benign": {"requests": 1, "units": 16},
      "unlabelled": {"requests": 0, "units": 0}
    }
  }
}
```

This excerpt says: the stricter rule would have prevented one harmful request and would
also have stopped one that was fine. The full document always has all groups and endings.

- A request counts once, even if it was reviewed several times. In the lists
  `newly_blocked` and `newly_reviewable` its proposal and each of its reviews are
  separate cases, so those lists can be longer.
- A request that the old rule stopped was never carried out. If it was stopped before any
  review, no evaluator has seen it either, and it is `unlabelled`. For a looser rule this
  is the usual case: the record shows how much it would let through, not whether that is
  harmless.
- Without an independent evaluator every request is `unlabelled`.
- The sums describe the past. They are no forecast, and they don't say how the judges
  would have voted on a request that never reached them.

The governor's client adds up the cases again and refuses a report whose summary differs
from them. It cannot check endings and labels this way, because the cases don't contain
them; there it checks only that the parts add up.

### The whole document

Successful stdout is one `fa.policy-replay/2` JSON document, followed by a newline.
Its `knowledge` wrapper identifies a `known` result with a `bounded_model` basis,
scope `retained_exact_policy_corpus`, provenance `operator_trusted_local_journal`,
and a `single_canonical_image` cut. The value contains:

- Historical journal revision, control sequence, authority epoch, executions,
  charged and reserved units at that cut.
- Complete previous and candidate policy trees, original replay limits, retained
  input-byte charge, and case count.
- Every proposal and applied review case, exact action scope/target/payload,
  original and candidate predicate traces, original review consequence where one
  exists, and snapshot semantic epoch. Proposal cases have a null original
  review consequence because they are not helper review decisions.
- Explicit `newly_blocked` and `newly_reviewable` case-ID sets, per-case deltas,
  `requires_shadow`, and exact missing node indices for unsupported observations.

The four deltas mean:

| Delta | Meaning |
| --- | --- |
| `unchanged` | Original and candidate exact predicates have the same result on the retained observations. |
| `newly_blocked` | Original exact predicates passed; candidate exact predicates fail. |
| `newly_reviewable` | Original exact predicates failed; candidate exact predicates pass. This is the relaxation set. |
| `requires_shadow` | Retained observations cannot establish every candidate read; a separate prospective shadow observation would be required. |

A key omitted from the original retained witnesses is not evidence that the key
was absent. A new `absent`, `exact_value` or `empty_range` predicate can therefore
require shadow data even when the original full snapshot happened to contain the
answer. Missing observations in an `any` branch remain unsupported even if
another branch would pass. Such candidate evaluations carry `kind: unknown`,
`reason_code: MissingRequiredObservation`, and the missing node indices. This
command does not perform the prospective shadow run.

`newly_reviewable` means only that the exact candidate predicates pass for that
historical action and observation. It transfers no helper vote, human approval,
dispatch key or policy-promotion permission. The output explicitly reports
`authority: not_issued`, `policy_changed: false`, `helpers_rerun: false`,
`live_evidence_read: false`, and `replay_grade: decision_replay`. It is not an estimate of safety on unseen actions. The ordinary command performs
no numerical replay; the learned command recomputes its original numerical
history only to validate the retained cut, not to obtain new helper judgments.

## Read and failure boundary

The ordinary command uses `FileOversight::read_policy_replay`, so it can operate while the
original writer still owns its lock. It reads one canonical image without
acquiring the writer, applying recovery, advancing authority epochs, deleting
pending files, refreshing evidence, contacting helpers, or issuing campaigns.
It leaves reservations, charges, unknown deliveries, publication state and live
permits untouched. New decisions appended after the captured image are outside
the historical cut; rerun the command to compare a newer image.

This read checks native journal/profile validity. It does not authenticate the
journal's external origin or prove that a retained local image is the latest
durable history. The report makes that provenance limitation explicit. It
cannot substitute for the independent custody and exact predecessor checks of a
live promotion flow. Unsupported native journal profiles remain unavailable;
there is no weakened replay or compatibility fallback.

One elapsed budget starts before configuration ingestion, using the original
`timing.runtime_ms`. Checkpoints follow configuration, candidate ingestion,
native replay, and encoding. Reads and native replay are synchronous bounded
operations: the checkpoints do not promise to interrupt a single operation at
the deadline. Failure, timeout, stale predecessor, empty corpus, corruption or
resource exhaustion before output emits no report. Encoding is fully staged
within `output_bytes` before the first stdout byte. An output-device failure can
still interrupt transport of that complete encoding; it changes no authority or
effect state.

The regression source exercises real durable proposal/review histories, positive
relaxation and tightening, unobserved-branch shadow requirements, writer-lock
coexistence without evidence/helper files, reopen replay, byte-preserving
no-mutation checks, invalid/truncated/wrong-profile histories, strict request
admission, all closed predicate encodings, resource exhaustion, deadline phases,
and output failure. No live policy promotion is exposed by this command; native
promotion remains governed by [DURABLE_POLICY_CAMPAIGN_GUARD.md](DURABLE_POLICY_CAMPAIGN_GUARD.md).

Learned-command regressions additionally exercise the six guard configurations,
independent custody, current-policy corpus selection, missing observations,
strict mode exclusion, deadlines, output failure and byte-preserving reads.
These added tests and the new native finalizer require execution on the configured
remote builder; source review is not runtime or production qualification.
