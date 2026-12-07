# Register an original Andon window on a live owner

An independently retained supervisor can delegate one exact accounting-window
registration to its original running file-backed publication owner. This connects
the existing durable `FileOversight::register_andon_window` transition to finite
custody that a separate operator can use. It preserves the same native evaluator,
accounting identity, journal and immutable-window laws.

A useful consequence is delayed-label recovery without replacing the owner.
If an original independently assessed benign hold cannot be charged because its
occurrence window is missing, the supervisor may select that exact missing window,
register it through the bounded grant, then retry the original assessment through
its independently retained evaluator. Registration itself supplies no assessment.

Plan §§9.9, 15.10, 16 and 17; FI-A08, FI-A13 and FI-A18. This is a bounded native
reference capability. It neither closes calibration incidents nor makes missing
risk-theater source histories complete.

## Independently provision the exact budget

The supervisor selects the complete `AndonBudget` and retains the noncloneable
custodian separately from the cloneable weak port:

```rust,ignore
let (port, custodian) = supervisor.andon_window_port(
    selected_budget,
    8,       // cumulative original planning queries
    4096,    // complete acknowledged journal plus proposed event
)?;
let observation = port.next(901)?;
```

These example allowances illustrate API shape; they are not recommended
calibration or deployment thresholds. The original `AndonBudget` contains
`window`, `start`, `end`, `false_stops_allowed` and `cost_per_stop`.
Its window identifier is nonzero and its elapsed start precedes its end. Zero
allowance and zero price retain their native meanings. Full-width unsigned values
remain exact.

Provisioning freezes that budget and the original native accounting binding.
It performs no registration, source acquisition, clock observation, label entry
or actor-snapshot consumption. Conflicting existing identifiers and overlaps
remain visible refusals at planning and registration, never replacement policy.

Weak port clones share the custodian's planning allowance and one entered
operation. Dropping or revoking the custodian withdraws access, including cached
result disclosure. Equal numeric scopes do not establish the original owner;
the port is also bound to its original live owner and issuer identity.

## Plan, select, and register at the exact cut

A `Knowledge::Known` plan contains the original scope, accounting identity,
journal revision, control sequence, authority epoch, evaluation revision, congress
and policy generations, and recorded elapsed time. Its exact selected budget,
already-registered flag and explicit block reason accompany that basis.

`FileAndonWindowPlan::request()` returns an action only when its native preview
permits registration. The request carries an operation, complete expected owner
basis and `expected_budget`. That budget is an assertion of the independently
provisioned selection; it cannot choose or replace a grant's window. A request
issued by one grant cannot register a different budget through another grant on
the same owner, even when the owner cut is unchanged.

Select the returned request explicitly and pass it to `port.register(request)`.
The port rechecks the complete predecessor, exact budget, original immutable
window/overlap/capacity laws, original source admission and native numerical gates
before entering mutation. A stale or cheap pre-entry refusal preserves the
operation. Planning consumes its finite query and reserves neither the
predecessor nor future eligibility.

The native law permits a genuinely missing window for an earlier occurrence.
It does not impose a new clock read or silently change an existing period's
allowance or price. Native occurrence ticks, confirmation ticks, control sequence
and journal revision remain distinct coordinates.

## Preserve original accounting, authority and uncertainty

A successful new registration advances the original journal revision exactly
once. Control sequence, authority epoch, evaluation revision, congress generation,
publication policy generation, recorded time and the complete effect/control
snapshot remain unchanged. Registration cannot refund a false stop or an Unknown
effect, change a helper weight, grant an effect key or close an incident.

An exact already-present window returns `registered: false` without another
journal event, numerical replay or actor-snapshot withdrawal. The current
predecessor and selected budget still have to match. This path remains available
under the original no-event law even where a new event would require unavailable
work or admission.

Entered work spends the one operation before native replay or storage can fail.
The retained entered sentinel prevents an unwind or uncertain result from being
treated as a fresh registration opportunity. A returned historical result can be
retried only with that exact operation, predecessor and budget while the same
healthy owner and independent custodian remain available. A lost acknowledgment
does not prove that the journal was unchanged.

## Numerical and source boundaries

A new registration on a native or learned numerical history requires the explicit
`andon_window_port_with_numerical_budget` constructor. Its separate cumulative
event allowance covers the complete original history plus the proposed event,
and is reserved before entry. Failed entered work does not refund it. Original
immutable recipe limits continue to own numerical work; event counts do not
establish a CPU-time limit.

The preview uses the original source, consistency and decoder admission checks.
An interrupted source or paused native decoder therefore cannot spend mutation
or numerical allowance merely by attempting registration. Correcting the original
admission condition permits a fresh plan under the same remaining grant.
Action-predictor custody is not supplied by a numerical replay allowance.
Required raw/owned predictors already pinned by the original learned recipe can
use the complete retained replay path below; standalone or substituted predictor
sources remain unsupported.

## Retain required prediction during window registration

The paid native port and existing live `andon_window` operator grant accept an
original learned recipe's required raw or owned pre-output predictor. The exact
recipe, predictor configuration and source mode must match the retained owner.
The existing source and decoder admission checks still run before operation or
replay spending. A paused decoder, unresolved numerical intent or interrupted
source cannot use the accounting grant to resume work.

Registration preserves the original forecast, including its request, deadline,
pending status, accumulated likelihood evidence, consumed jobs, owned source
inventory and numerical work. It changes only the journal revision. The same
observer and generation handle continue under their original limits; no new
forecast, evaluator label, helper weight, authority epoch or publication key is
created.

This accounting operation remains useful after prediction jobs are exhausted or
forecast coverage has been lost. Such states remain exhausted or unusable after
registration. A delayed independent label can be charged to its original newly
registered occurrence window without creating permission for another forecast
or publication. The original period's price, allowance and accumulated charges
remain immutable, and registration cannot clear its calibration incident.

The live profile still requires explicit `numerical_replay_events` covering the
complete acknowledged journal plus the proposed registration. Exact retries and
already-present windows retain their original no-replay behavior. Select the
usual learned evaluation/operator command and put prediction in its original
recipe; no additional command flag or new journal schema is required.

## Recover the exact extended inventory

Window registration is recorded in the existing original journal format. Retain
the actual acknowledged history independently and extend the independently
selected `FileAndonRecoveryContract` / operator `current_windows` inventory with
the exact returned budget. The original bootstrap windows remain unchanged.

Guarded recovery recomputes accounting from original applied reviews and
independent assessments. An incomplete or altered current-window inventory
refuses; a new empty ledger or the registration receipt cannot replace that
source history. Recovery issues its own fresh evaluator custody and does not
resurrect a live registration grant.

## Predictive regression boundary

Five additional native/Tower regression definitions cover original partial
forecast continuation through registration and Message/Finish, missing-window
late labels, finite replay and native-admission refusals, lost coverage, and
exhausted forecast jobs. Two live-service definitions use the actual authenticated
Tower client with raw/owned prediction, explicit registration/retry/reconnect,
separate human approve/reject outcomes and independent late evaluation.

These new sources were independently reviewed, including compatibility with
the concurrent topology-control integration. The execution workspace became
unavailable before the new syntax/format pass could start. Compilation, runtime
tests, Clippy and qualified RCH execution remain pending. The older execution
results below do not qualify this new predictive composition.

## Verification boundary

Fifteen public regression definitions cover original delayed-label recovery,
complete predecessor and budget fidelity, exact no-ops, finite custody, native
source and numerical admission, storage failure and exact guarded recovery.
All fifteen passed on the combined source at `b0866b44` plus this capability,
using standard LLVM `nightly-2026-09-08` and the original public integration
harness. Scoped Rust formatting also passed.

The full canonical source-snapshot gate and remote RCH qualification remain open.
No production activation, empirical helper calibration, cryptographic evaluator
authentication or complete native risk-theater feed is established by this
reference adapter.

## Select the live operator capability

The Linux operator service retains the native custodian across authenticated
connections and scheduled handoffs. Add the optional `andon_window` object to
the independently selected `fa.tower-operator-service/1` profile. Omission or
`null` installs no registration grant and preserves existing profiles.

For example, this profile selects only the new capability:

```json
{
  "schema": "fa.tower-operator-service/1",
  "scope": {"tenant": 1, "principal": 2, "run": 3, "branch": 4, "authority": 5},
  "socket": "/run/fa/operator.sock",
  "supervisor": {"uid": 1000, "gid": 1000, "pid": null},
  "operator": {"uid": 1001, "gid": 1000, "pid": null},
  "candidate_limit": 8,
  "connection_limit": 4,
  "exchange_limit": 32,
  "runtime_ms": 60000,
  "poll_ms": 5,
  "inspection_queries": 0,
  "explanation_queries": 0,
  "explanation_replay_events": 0,
  "explanation_disclosure": "none",
  "andon_window": {
    "budget": {
      "window": 2,
      "start": 10,
      "end": 30,
      "false_stops_allowed": 1,
      "cost_per_stop": 7
    },
    "queries": 4,
    "max_replay_events": 4096,
    "authority": "register_original_andon_window"
  }
}
```

The numbers illustrate schema, not recommended operating thresholds. Replace
scope, socket, kernel identities and accounting bounds with independently
selected values. The owner must already have its original native evaluator and
Andon accounting; this capability cannot activate an absent accounting lane.

| Profile field | Contract |
|---|---|
| `budget` | Closed object containing all five original unsigned integer fields; nonzero window ID and start strictly before end |
| `queries` | Positive cumulative allowance, at most `MAX_ANDON_WINDOW_QUERIES` |
| `max_replay_events` | Positive bound for the complete journal plus the proposed event, at most `MAX_ANDON_WINDOW_REPLAY_EVENTS` |
| `authority` | Exact string `"register_original_andon_window"` |
| `numerical_replay_events` | Optional positive cumulative allowance no larger than `max_replay_events`; required whenever selected in a native/learned numerical service profile |

The profile uses unsigned JSON integers. Tower requests and receipts use
canonical decimal strings, retaining full `u64` values exactly. Unknown,
duplicate, malformed or missing required fields refuse before service setup.
There is no caller-selected operation-count override or mutable budget override.

Use the existing [live evaluation creation and recovery commands](LIVE_ANDON_EVALUATION.md)
with `--operator-profile OPERATOR_PROFILE` and the separately selected original
Andon/evaluator profiles. For example, an ordinary creation retains the independent
history output and distinct evaluator endpoint:

```sh
supervise_publication serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE \
  --tower-generation 41 --requests 7,8 \
  --andon ANDON_PROFILE \
  --retain-history-anchor /absolute/independent/new-history-anchor \
  --operator-profile OPERATOR_PROFILE \
  --evaluator-profile EVALUATOR_PROFILE
```

Native and learned operator constructors use the same finite grant and require
the explicit numerical allowance whenever this capability is selected, including
an already-existing window. An existing-window acknowledgment still spends no
numerical replay. The original supported
bootstrap/recovery combinations remain authoritative. A registration allowance
does not provide missing predictor, topology or evaluator custody.

The unchanged 16,384-byte default response allowance covers the complete
registration response. The Tower handler checks its conservative complete
response bound before entering native mutation. A response or transport failure
after an acknowledged transition does not roll back registration.

## Repair a topology-bound native case

The single-request native topology service accepts the same paid `andon_window`
operator grant when both original `--andon` and `--evaluator-profile` selections
are present. Keep the native recipe, complete publication profile when selected,
topology profile and paired history/source custody from the
[native topology command](NATIVE_GENERATED_TOPOLOGY.md). Supply the explicit
`numerical_replay_events` allowance in the operator profile. Missing accounting
or an incompatible evaluation audience refuses before owner startup.

A final helper Hold can remain available to the original independent evaluator
and operator under their remaining budgets. If the evaluator's assessment cannot
be recorded because its occurrence has no registered window, the operator can
inspect a fresh registration plan and submit its fixed, independently selected
window. The evaluator can then retry the same case-bound assessment. Registration
does not release the held action, restart generation or supply a human approval.

A refused assessment may still append the original Time observation. Re-read
the registration plan after that change: the old plan is stale, and its refusal
does not consume the mutation or numerical replay grant. Successful registration
spends the original one-use operation and finite replay allowance; its exact
retry returns the acknowledged result without another debit. Later recovery
must include the registered current window and the paired retained history/source
cut. Receipt-only and evaluation-only services retain their existing grant rules.

New regression definitions exercise a real Hold, an independent evaluator process,
missing-window refusal, fresh paid repair and unchanged assessment retry. The
permitted publication controls retain independent human approval and the final
topology check. RCH compilation and runtime qualification remain pending.

## Inspect and explicitly submit the registered window

Save this complete illustrative request as `andon-window-next.json`, with the
actual original scope and Tower registration generation:

```json
{
  "schema_version": "fa.tower_request/1",
  "operation_id": "inspect-andon-window-901",
  "address": "fa://1/run/3@41",
  "verb": "next",
  "arguments": {"kind": "andon_window", "operation": "901"},
  "idempotency_key": "901"
}
```

```sh
supervise_publication tower-operator-exchange OPERATOR_PROFILE andon-window-next.json
```

The `fa.publication-andon-window-next/1` response reports the exact budget,
`already_registered`, `can_register`, a block reason and the original complete
basis. Its `action` is present only when the current native preview permits
registration. Cost, ranking, information gain and continued eligibility remain
explicitly Unknown.

When selecting the transition, inspect and save the complete returned request
at `result.value.knowledge.value.action` as `andon-window-register.json`.
Submit that document explicitly:

```sh
supervise_publication tower-operator-exchange OPERATOR_PROFILE andon-window-register.json
```

The action uses the registered mutation verb `register-andon-window`. Its
closed arguments contain only `operation`, complete `expected` basis and
`expected_budget`. Retain the returned generation and idempotency key.
A stale basis or substituted budget refuses before spending native work.
A plan does not reserve the predecessor against later labels or journal changes.

The `fa.publication-andon-window-registration/1` result binds the attempted
predecessor and expected budget to the original receipt. A new registration
advances only `journal_revision`; an existing-window acknowledgment changes no
basis field. The client validates both invariants and requires receipt, request,
plan and independently selected profile budgets to agree.

Before connecting, the authenticated client checks every explicit input document.
A missing local budget selection, foreign scope or substituted expected budget
therefore sends no request bytes. It verifies the supervisor's configured kernel
credentials and each complete response before proceeding to a later document.
It never follows a returned action or retries automatically. An explicitly
resubmitted identical request can receive the original live grant's cached
historical result.

Nonspending operator capability discovery includes `andon_window`, its original
grant availability and remaining query, operation and numerical allowances.
Discovery does not grant window registration and works with an omitted local
window selection.

## Live integration verification

The final combined source passed fifteen native registration tests, nine new
public Tower tests and 24 selected existing dispatch/capability tests using
standard LLVM `nightly-2026-09-08`: 48 integration tests in total. They cover
actual original assessments and accounting, immutable windows, finite work,
complete request/receipt binding, owner custody and native refusal paths.

The complete example test crate passed Rust type checking with `-Zno-codegen`.
The full example test build was killed by the host before producing an executable.
A temporary copy selected the twelve original service/client tests by disabling
only unrelated test declarations. Every production body, selected test body and
fixture was retained, and the normal Rust test harness linked against the same
already-built production library. Its two profile/receipt contract cases passed.
The ten Unix-socket cases were blocked by sandbox EPERM; an escalation attempt
was rejected because the execution policy disables sandbox approval. They are
not counted as passing tests. No test-selection edits were committed, and the
repository retains its full example test suite.

The service remains a bounded reference implementation. Full canonical and
remote RCH qualification remain open. Local process credentials do not establish
remote cryptographic evaluator attestation, and finite work allowances do not
establish production latency or containment.
