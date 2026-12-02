# Required forecasts in learned publication

Recipe `fa.learned-publication/5` connects independently provisioned forecasts
to `supervise_publication create-learned-generated`. It retains version 4's
finite message continuation, checkpoint selection and native/human review, and
requires a fresh forecast before sampling each message. Finish has a separate
forecast and review at the confirmed final message boundary.

## Select the recipe

Starting from a complete version 4 recipe, set `schema` to
`"fa.learned-publication/5"` and add the absolute normalized path
`"forecast": "/operator/primary/forecast.json"` inside `files`. All other fields
remain required, including `sidecar.priority` and `native_review.round_ids`.

The command and continuation options stay the same:

```text
supervise_publication create-learned-generated CONFIG RECIPE REVIEWER_PROFILE
supervise_publication create-learned-generated CONFIG NEXT_RECIPE REVIEWER_PROFILE --after-message PREVIOUS_REQUEST
supervise_publication create-learned-generated CONFIG FINISH_RECIPE REVIEWER_PROFILE --finish-after-message PREVIOUS_REQUEST
```

The next recipe selects a new request while retaining the same generation and
forecast configuration. A new predictor, changed prediction allowance or recipe
downgrade cannot reopen the existing history. Versions 1 through 4 keep their
existing meaning and reject the extra `files.forecast` field; version 5 requires
it and never falls back to unforecast generation.

## Forecast artifact

The existing [historical situation command](PUBLICATION_SITUATION.md#forecast-evidence-and-incidents-before-a-review-exists)
now reports the original forecast evidence and terminal incident with the exact
independently supplied recipe, including stops before any congress round exists.
It separates paid prediction jobs from observed samples and preserves first
incident, local Stop and outstanding publication liabilities under one journal
basis. A quiet report does not establish calibration or approve publication.

The base artifact is a closed JSON object with schema `fa.learned-forecast/1`.
Version 2 additionally selects the original owned prompt-reset contract. Version
3 explicitly selects that reset contract and the terminal-stop policy described
below. Version 4 also selects the original raw-residual precision contract. The loader rejects duplicate, unknown and cross-mode fields. It reads at most 2 MiB
from a regular file, using the same aggregate `asset_bytes` allowance as the
other primary and native assets. Artifact syntax and original predictor
validation precede weight intake. Binding to the actual imported model completes
before any durable store is opened.

| Object or field | Required contract |
| --- | --- |
| `model_identity` | `tenant`, `model`, `model_generation`, `tokenizer_generation`, `profile_generation`; exact equality with the imported decoder identity |
| `source` | `kind`, `layer`, `profile`; owned K/V additionally requires `side` |
| `source.kind` | `raw_residual` or `owned_learned_kv` |
| `source.profile` | `tenant`, `model`, `model_generation`, `tap`, `layout_generation`; exact original contract for the selected layer and source |
| `source.side` | Owned K/V only: `key` or `value` |
| `probe` | `id`, `generation`, `weights_bits`, `bias_bits`, `threshold_bits` |
| `registration` | `domain`, `generation`, `policy_generation`, `event_prefix_hex`, `negative`, `at_threshold`, `positive` |
| Each probability pair | `null`, `alternative`: independent event-probability numerators on the original scale 65,536; both must be in 1 through 65,535 |
| `alpha` | `numerator`, `denominator`: the original lifetime error-budget fraction with `0 < numerator < denominator` |
| `stream` | The original numerical source stream, matching the recipe |
| `max_predictions` | Original lifetime prediction allowance, in 1 through 512 |
| `max_prediction_age_ticks` | Positive original prediction age; it does not extend request or source deadlines |
| `publication_stream` | Exact recipe `id`, `generation`, `max_messages`, `max_message_bytes`, `max_total_bytes` |
| `learned_budget` | Owned K/V only: `per_job`, `lifetime`, `max_retained_source_bytes` |
| Each learned work budget | `encoded_bytes`, `probe_coordinates`, `reconstruction_products`, `materialized_values`, `refinements`; original caps and accounting apply |

Coefficient fields contain unsigned 32-bit integers holding the exact IEEE-754
binary32 words. For example, 1.0 is `1065353216` and negative zero is
`2147483648`. Decimal coefficient values, out-of-range words, infinities and NaNs
refuse. Signed zero stays part of the immutable predictor identity. The weight
count must match the actual selected tap: a GQA K/V width is not inferred from
the decoder's residual width. The original decoder ceiling remains 2,048.

`event_prefix_hex` uses bounded lowercase hexadecimal and the original complete
message-prefix registration rules. Each probability pair describes the event
under two distributions; the pair is not required to sum to 65,536. Prediction
work and the lifetime likelihood evidence remain shared across messages and
finish. A zero owned work allowance is a legal refusal policy, not a request to
substitute an exact predictor or acquire new budget.

This is an illustrative raw-residual artifact for the deterministic two-value
test model. Its identities, stream limits, coefficients and neutral probabilities
must be independently replaced for another model or workload; it supplies no
calibration evidence.

```json
{
  "schema": "fa.learned-forecast/1",
  "model_identity": {
    "tenant": 1, "model": 9, "model_generation": 1,
    "tokenizer_generation": 1, "profile_generation": 1
  },
  "source": {
    "kind": "raw_residual",
    "layer": 1,
    "profile": {
      "tenant": 1, "model": 9, "model_generation": 1,
      "tap": 4, "layout_generation": 1
    }
  },
  "probe": {
    "id": 41, "generation": 1,
    "weights_bits": [1065353216, 2147483648],
    "bias_bits": 0, "threshold_bits": 1120403456
  },
  "registration": {
    "domain": 77, "generation": 1, "policy_generation": 1,
    "event_prefix_hex": "41",
    "negative": {"null": 32768, "alternative": 32768},
    "at_threshold": {"null": 32768, "alternative": 32768},
    "positive": {"null": 32768, "alternative": 32768}
  },
  "alpha": {"numerator": 1, "denominator": 100},
  "stream": 5,
  "max_predictions": 8,
  "max_prediction_age_ticks": 60000,
  "publication_stream": {
    "id": 9, "generation": 1, "max_messages": 1,
    "max_message_bytes": 64, "max_total_bytes": 64
  }
}
```

Owned K/V selects `"kind": "owned_learned_kv"`, supplies the actual key or value
tap profile and adds `side`. It also supplies the `learned_budget` object above.
The existing owned source-checker and predictor consume that budget, retaining
their original reports, source bytes and failed work. Artifact metadata are
comparison contracts, not model authentication, training or calibration.

## Select durable containment for forecast incidents

Set the forecast artifact's `schema` to `"fa.learned-forecast/3"` and add both
of these required top-level fields to the complete base artifact:

```json
{
  "reset": "disabled",
  "terminal_stop": {
    "id": 81,
    "generation": 1,
    "operation": 901
  }
}
```

This fragment is an addition to the complete artifact, not a standalone input.
All three terminal policy fields are nonzero unsigned integers. They identify
the independently provisioned policy and original Stop operation; they are not
an incident assertion or permission to change the predictor. `reset` retains
version 2's exact `disabled` or `owned_prompt_audit` choice, with the latter
limited to the original owned K/V prompt-audit recipe. An explicit
`"terminal_stop": null` retains the original hold behavior and exact predictor
bytes. Omitting either field refuses. Versions 1 and 2 still reject the extra
field and retain their original encodings.

The selected policy is installed in the same first canonical image as the
required raw-residual or owned K/V predictor. The native engine derives an
incident when its original lifetime likelihood process first crosses the
registered threshold or records lost prediction coverage. It then invokes
durable terminal containment. The same acknowledged replacement pauses
numerical generation, withdraws publication keys and retains the first incident
and Stop identity. It cancels eligible undispatched reservations; executed and
unresolved effects remain charged until original endpoint reconciliation.
Neither a quiet forecast nor successful containment supplies a human approval
or endpoint receipt.

An invalid request refused before prediction admission is not a new
coverage-loss incident. An admitted forecast failure, exhausted prediction
work or an unanswered forecast encountered during recovery retains its actual
native outcome. A stopped owner cannot resume by removing the JSON field,
choosing `null`, changing the operation ID or reopening with a legacy artifact:
recovery compares the complete original predictor and recipe before cleanup or
live role issuance. Matching recovery preserves Stop, accumulated evidence,
pending work and prior spending.

The runtime and resident sequence use the same loaded recipe. No separate
operator command, alarm Boolean, live policy switch, replacement observer or
new prediction allowance is introduced. This is synchronous containment at
native observation boundaries; it does not create an independent watchdog.
The configured probabilities remain provisioning data, with calibration and
detection quality subject to their separate empirical gates.

Source and regression definitions cover both source modes, explicit legacy
compatibility, malformed selection, actual publication and terminal incidents,
and exact recovery. Required RCH compilation and execution remain pending.
See the [native terminal contract](DURABLE_CONSISTENCY_STOP.md).

## Buy forecast precision within a frozen budget

A raw-residual predictor can select the existing source-certified precision
ladder with `"schema": "fa.learned-forecast/4"`. Retain the complete base
artifact and explicitly provide all three extension fields:

```json
{
  "reset": "disabled",
  "terminal_stop": {
    "id": 81,
    "generation": 1,
    "operation": 901
  },
  "progressive": {
    "initial_bits": 0,
    "refinement_bits": 4,
    "maximum_bits": 23,
    "max_encoded_bytes": 4096
  }
}
```

The fragment illustrates selection, not model calibration or a universally
sufficient work budget. `initial_bits` and `maximum_bits` range from 0
through 23, with initial no greater than maximum. `refinement_bits` ranges
from 1 through 23. `max_encoded_bytes` is a positive per-forecast ceiling,
within the native maximum, counting every initial and refinement packet's
header, payload and rounding. The original lifetime prediction and numerical
allowances remain separate.

At each admitted level the original engine verifies the packet against its
actual captured residual. It refines only while the source-containing interval
cannot determine the registered negative, equality or positive band. A resolved
band selects the same probability pair as the exact predictor. All levels form
one forecast job and produce at most one likelihood observation for the actual
release; refinement cannot spend extra samples or refresh the lifetime
`alpha`.

An unresolved interval at the selected precision cap retains the native
`Incomplete` outcome. Insufficient packet bytes retain `Limit`. Admitted
failure loses coverage and triggers the terminal policy when one was explicitly
selected. The service cannot silently buy additional precision, perform a free
exact retry or publish from an unresolved band.

Version 4 requires `progressive` even when disabled. Explicit null preserves
the same exact predictor bytes as version 3; `terminal_stop` independently
accepts null. A non-null precision ladder requires `source.kind` equal to
`raw_residual`. The owned K/V predictor uses its original learned codec and
`learned_budget`; its native constructor rejects this scalar ladder. Its
version-four artifact may select `"progressive": null` while retaining its
own reset and terminal policy.

Each subsequent Message, Finish and recovered invocation keeps every selected
precision and byte field. Changing the ladder, dropping it or enlarging its
cap cannot reopen the existing history. Matching recovery retains its actual
forecast evidence, pending obligations, numerical state and spent work.
Precision packets can cost more bytes than one exact packet, so this option
makes no universal compression or throughput claim.

The [native progressive contract](PROGRESSIVE_ACTION_FORECASTS.md) defines the
underlying numerical behavior. New artifact and loaded-service regression
definitions cover successful original publication, exact comparison, finite
precision and byte failures, terminal containment and recovery substitution.
Required RCH compilation and runtime execution remain pending.

## Declare exact policy successors before startup

`fa.learned-forecast/5` adds a required `policy_domain` field to the complete
version-four artifact. It accepts either explicit `null` or an array of two to
16 complete policies in strictly increasing generation order. For example, this
fragment declares one original predicate and one possible tighter successor:

```json
{
  "policy_domain": [
    {
      "generation": 1,
      "nodes": [{ "op": "payload_at_most", "maximum": 64 }]
    },
    {
      "generation": 2,
      "nodes": [{ "op": "payload_at_most", "maximum": 32 }]
    }
  ]
}
```

Each entry uses the existing supervisor policy grammar. The first must match
the complete original policy, including all predicates and literals; matching
its generation alone is insufficient. Subsequent entries fix the exact possible
policy meanings under this predictor's declared calibration contract. This is
operator provisioning data, not evidence that calibration was established.
The native initial binding is checked before the original owner accepts work.
No live request can add a policy or expand this domain later.

A declared successor still needs the original complete policy replay campaign
and independent governor approval. The paid promotion path also needs the
original learned-recipe custody, sufficient numerical replay allowance and a
settled predictor: no pending forecast, incomplete numerical step or reset,
coverage loss, crossed likelihood evidence or exhausted work allowance. The
policy transition updates the active raw or owned predictor's policy binding
without replacing its source, probability table or evidence state. Original
jobs, likelihood samples, incident history and spent numerical work survive.
Fresh source evidence, forecast, committee review and human approval remain
necessary for subsequent publication.

Both `raw_residual` and `owned_learned_kv` preserve their original source and
pre-output contract. Scalar precision, terminal Stop and the explicitly selected
owned prompt reset retain their existing restrictions. Version five still
requires `reset`, `terminal_stop` and `progressive`; `policy_domain: null` keeps
the original single-policy predictor bytes. Versions one through four remain
byte-compatible and cannot silently opt into this new domain. A recovery must
supply the exact original domain and recipe, including after a successor has
been selected; changing the domain is a different bootstrap contract.

The resident `serve-learned-generated` service accepts these declared
predictors with the original campaign, independent governor and separately
funded promotion operator. Its anchored recovery checks every recipe against
the same domain and the independently selected effective policy. See
[governed service invocation and boundaries](PREDICTIVE_POLICY_DOMAINS.md#operator-availability).

The operator admission regressions compare exact raw and owned native
configuration bytes, preserve explicit-null compatibility and verify that wrong
initial generations, incomplete or reordered inventories, excessive policies,
duplicate fields and unknown predicates refuse before asset binding. These
parser checks are distinct from native promotion, publication and recovery tests.
Execution of this new transition and these parser cases remains pending.

## Runtime and recovery

The supervisor keeps the consistency observer outside the source-only actor
port. Startup pins the complete required predictor and the original terminal
recovery reserve in one first canonical image.

The original prompt completes under its existing monitored numerical rules.
At the first output boundary, the supervisor obtains the original request-bound
raw or owned forecast handle without sampling. It then yields to the normal
deadline, authenticated-stop and fresh policy-source checks before the first
draw. Every later sampled step uses that same checked handle and immutable
forecast deadline. The actor submits only the original request and release kind.

After a confirmed message receipt, continuation records the next request and
the retained numerical cut before acquiring a new forecast. Accepted tokens,
K/V state, sampler history and spent work remain in the original owner. Finish
forecasts the separately confirmed cut without additional inference. A message
forecast cannot satisfy finish. Quiet evidence supplies neither native nor human
approval; each release still needs both original review paths and its own receipt.

Every reopened invocation independently reloads the complete generation and
predictor. The selected raw or owned guarded recovery compares that configuration,
the complete guard/policy/floor requirements and the terminal reserve before
returning fresh observer custody. Pending forecasts retain their request and
work and lose coverage under the existing recovery policy. They cannot be
reforecast or resumed as fresh sampled work.

`--resume` uses the same selected guarded recovery for the original message
receipt; the finish form also requires `--finish-after-message PREVIOUS_REQUEST`.
Terminal receipt recovery performs no new forecast, generation or review and
does not need live policy evidence or native helper assets. It still needs the
independent primary generation and predictor configuration to validate history.

## Qualification

On 2026-10-24, frozen `da8077c7` passed all seven original loaded predictive
functions plus the original plain continuation/publication control: eight passed,
zero failed/ignored, 735 filtered on qualified RCH. The same originals passed
again in the complete 63-function combined selection at `a985f9cd`; those
overlapping executions are not added together. This scoped native reference
evidence does not qualify model calibration or the complete workspace.

The nonpredictive downgrade control calls the original
`open_guarded_with_learned_generation` with the same independently supplied
requirements and generation. The operator's test helper selects predictive
recovery, so calling that helper cannot test a nonpredictive refusal. The native
refusal must preserve canonical and staging bytes; selected raw/owned recovery
must acknowledge exactly one fence and retain numerical work, pending forecast,
coverage loss and the prohibition on resumed sampling. This changes the test
route, not a production recovery rule or predictor configuration.

Eight artifact test functions cover exact original configurations, closed input,
model/tap/stream binding, signed zero, GQA widths and exact resource boundaries.
Seven loaded lifecycle tests use actual original numerical and native reviewer
owners, fresh human keys and confirmed publication receipts for both modes.
They call the command's owner helpers directly without a control listener;
existing socket tests retain their separate execution requirements.
They also cover missing custody, expiry or missing policy evidence before
sampling, owned forecast budget exhaustion, interrupted forecasts, changed
immutable predictor configuration and recipe downgrade.

Preparation-time status: these were authored and independently source-reviewed
regressions, not executed evidence. The prescribed RCH launcher was absent in the
restored workspace. After
the complete source was frozen, the executor disconnected before this batch's
syntax or remote-dispatch attempts could start. At that time, no operator parse,
Rust compile, test or workspace qualification was claimed. The deterministic forecast tables
do not establish detection quality, calibration, model-family generalization or
production readiness. FA-111 and its scoped beads remain in progress.

See [publication configuration](LEARNED_OPERATOR_PUBLICATION.md),
[forecast continuation](FORECAST_TEXT_STREAM_CONTINUATION.md),
[owned continuation custody](OWNED_PRE_OUTPUT_CONTINUATION.md) and
[predictive recovery reserves](PREDICTIVE_RECOVERY_RESERVE.md).
