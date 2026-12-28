# Original-source topology control

## Native and Tower capability

The original `FileSupervisedDriver` can issue one finite topology-control grant
for its already installed `FileDriverTopology`. The grant selects query and
operation allowances plus at most 16 independently loaded successor declarations.
It cannot install another source, change source paths, acquire an observer from
the actor, replace source/checker limits or reset spent work. Successors must
retain the original effect scope, target and family while advancing both graph
and inventory generations. This implements a bounded operator path for FA-072,
FA-073 and FA-138; it does not establish real-world inventory completeness or
close their deployment gates.

The trusted host opens an explicit quiet opportunity through
`set_topology_control_opportunity`. `Next` cannot open that opportunity. The
driver must be idle, without an active native or process review. The host must
keep source/time/generation writes quiet and check independent Stop before each
`advance_topology_control` turn. The native driver checks the original owner,
source, grant, full predecessor and remaining source work again before entry.

Two actions share the same original source and its native operation allocator:

- **Refresh** reads both original source files and compares their complete
  loaded declarations against the current independently selected expectation. Changed
  files are not automatically adopted. The existing independent checker and
  native withdrawal law determine the outcome.
- **Rebind** selects a frozen successor by ID. The original revoking topology
  update is acknowledged first, withdrawing the old cut and keys. The driver
  yields a `Rebound` receipt before a later turn reads the original source paths
  and independently checks the new declared cut. A failed or cancelled check
  cannot undo that revocation or restore the old graph.

Every entered request spends one operation, including failure. Cloned ports
share that grant; dropping it revokes all weak ports, and the same original
source cannot mint a replacement grant. Source spending and the one-time grant
slot survive same-owner driver handoffs. Direct trusted source operations close
the quiet opportunity and synchronize acknowledged source counters. Unacknowledged
or interrupted source work cannot masquerade as a current observation.

## Wire contract

Only the separately configured control-operator mount with Permit-purpose
access can use these subtypes. Ordinary actor `Propose` remains separate.
The existing verb inventory is unchanged.

| Operation | Verb | Arguments |
|---|---|---|
| Plan a fresh check | `next` | `action: "topology_refresh"`, `operation` |
| Plan a successor | `next` | `action: "topology_rebind"`, `operation`, `selection` |
| Queue the exact check | `propose` | `kind: "topology_refresh"`, `operation`, `expected` |
| Queue the exact successor | `propose` | `kind: "topology_rebind"`, `operation`, `selection`, `expected` |

All counters on the wire are canonical decimal strings. The exact predecessor
includes the complete effect scope, journal revision, control sequence, actor
revision, authority epoch, recorded time, graph/inventory generations and
original source checks/reserved read bytes. Mutations require the exact mounted
registration generation and the operation's decimal idempotency key. The plan
returns the complete action document; socket dispatch only queues that document.
It never performs source reads, revocation or certification itself.

`fa.topology-next/1` and `fa.topology-control/1` expose sealed native observations.
Progress distinguishes `pending`, `rebound`, `completed` and `failed`.
`completed` means the source operation returned an acknowledged report; its
check can still be bypassed, unreachable or refused. Only the report's actual
verified result describes a checked cut. Receipts carry the original rebind and
withdrawal outcomes, source work and exact postoperation cut. A storage-poisoned
or lost owner cannot disclose a cached success. Exact retries are historical
observations and never repeat source work or supply current effect eligibility.

No response supplies a publication key, payload, fresh global authority claim
or proof of real-world containment. Already dispatched liabilities remain in
their original ledger states. Every later publication retains original helper
review, independent human approval and the final fresh source check.

## Source validation

Twelve native regression functions exercise actual original-file source custody,
two-key publication, ordered revocation, bypass/unreachable refusals, Stop with
sent liability, grant and owner loss, finite spending across handoffs, stale
requests, direct-source invalidation and both stages at all five original store
failure barriers. Four Tower regression functions cover the original mount,
closed grammar, queued progression, independent roles and no-spend capability
discovery. Compile-fail examples preserve private owner/key and noncloneable
grant boundaries. Client capability parsing accepts only the exact three native
counters: `remaining_queries`, `remaining_operations` and `selections`.

These are authored tests and source-reviewed semantics. Required compilation,
runtime and compile-fail tests, Clippy and the qualified RCH gate remain pending.
The available older rustfmt parser can establish syntax only. Source reads and
the native checker remain bounded synchronous operations; this adds no hard
latency guarantee, new executor or real-host containment qualification.

## Select the live learned service

The live learned command can select one reachable quiet boundary of its first
Message. The original topology source must already be selected through the
existing topology profile. The service accepts nonpredictive generation or
required raw/owned prediction at the original unsampled prompt. Resident
sequences may retain their independent governor when every required predictor
declares the same exact policy domain. Explicitly anchored governed recovery
uses the recovered Message boundary described below. The operator selects at
most one topology or reset opportunity. The native
library interface remains separate from these narrower service admission rules.

Add `topology_control` to the existing independent operator profile:

```json
{
  "topology_control": {
    "queries": 96,
    "operations": 1,
    "pause_after_sampled_draws": 0,
    "successors": [
      {
        "id": 7,
        "topology_path": "/independent/selected-topology-2.json",
        "inventory_path": "/independent/selected-inventory-2.json"
      }
    ],
    "authority": "control_original_topology"
  }
}
```

The enclosing profile still specifies its original scope, independently
authenticated peers, socket, transport limits and service lifetime. Profile
counters are JSON numbers. The operation allowance is exactly one; an empty
successor list permits Refresh only. Existing original source limits must fund
initial certification, the explicit check and subsequent final publication
checks. The control grant adds no source-read budget.

The successor files are independent declarations, separate from the original
watched topology/inventory paths, store, sockets and retained outputs. Host
admission checks normalized paths, canonical aliases and inode aliases, then
freezes their complete parsed contracts and bounded bytes before opening a live
owner or listener. Later resident entries recheck custody without replacing
the frozen selection. The operator client only decodes this profile; it never
opens host-only successor files.

Complete frozen settings can move to an independently owned peer thread. Graph
declarations share immutable data; live source, owner and issuer custody remain
separate. Moving the settings does not reread removed or changed successor files,
and matching only the graph cannot substitute different source/checker budgets
or inventory metadata at retention.

```text
supervise_publication create-learned-generated CONFIG LEARNED_RECIPE REVIEWER_PROFILE \
  --actor-profile ACTOR_PROFILE \
  --topology-profile ORIGINAL_TOPOLOGY_PROFILE \
  --operator-profile OPERATOR_PROFILE --tower-generation 41 \
  --retain-history-anchor NEW_HISTORY_OUTPUT
```

Use the existing topology profile's independently admitted checkpoint output
when paired source/history custody must be retained. The command continues to
support its original topology creation and guarded recovery contracts; selecting
the control profile does not replace those inputs or reopen historical authority.

The scheduler waits for the exact configured cumulative sampled-draw count,
`Generating` state and no pending numerical intent. It discards only private
transient numerical preparation, retaining the live owner, cache, sampler,
original source and spent work. Source/time/generation and evaluator journal
work pause while the window is open. The original wall deadline, independent
Stop and finite operator transport remain live.

### Submit explicit operator documents

Use a closed Tower `next` envelope addressed to the configured original mount,
for example `fa://1/run/3@41`, with these arguments:

```json
{
  "action": "topology_rebind",
  "operation": "1801",
  "selection": "7"
}
```

```text
supervise_publication tower-operator-exchange OPERATOR_PROFILE NEXT_REQUEST
supervise_publication tower-operator-exchange OPERATOR_PROFILE ACTION_REQUEST
```

The Next response carries the complete action document. The operator explicitly
selects it and supplies any later polling documents. The client does not infer
an action, retry, reconnect or derive a new predecessor. A trusted deployment
operator must arrange that the original watched files contain the independently
selected successor before the fresh verification stage. The command never
copies declaration files into watched paths or silently adopts whichever graph
appears there.

Only `completed` with a fresh `verified` check and no source refusal releases
the quiet window. A new Stop checkpoint precedes renewed policy evidence and
numerical preparation. Later native review, separate human approval and final
publication-time topology checking remain required. Source failure, refusal,
interruption or loss of original custody cannot automatically reopen the window
or resume publication. Clean reconnects retain the same allowances; transport
failure or service expiry revokes the original grant.

Resident Message/Finish sequences retain the same source, operator grant and
consumed window. They do not create another opportunity or refill source work.
The final checkpoint exporter selects the frozen successor bytes only when
their complete parsed contract equals the actual original source expectation.
It passes those bytes through the original native checkpoint validator and
create-new output path. Successful rebind, post-rebind refusal and Stop thus
retain the actual graph, source spending and acknowledged history anchor, even
if declaration files were later changed or removed. No live file is reread for
export, and no old graph is substituted for the acknowledged successor.

### Retain required prediction through topology succession

A required raw-hosted or owned-K/V predictor may use this same control profile
only with `pause_after_sampled_draws: 0`. The first Message retains its original
separately held prediction session and observer. Before opening the window,
the scheduler checks the original prediction requirement, healthy lifetime
coverage, no acquired message handle, no native pending forecast or attempt,
and zero cumulative sampling attempts. A recovered session with no local handle
is not evidence that native forecast history is empty. A nonzero predictive
boundary is refused during admission.

Only private ordinary numerical preparation is retired. Rebind and fresh source
verification finish before the same observer acquires its first forecast under
the current authority epoch. No predictor, calibration policy, numerical owner,
prediction-job allowance or lifetime evidence is replaced. Source spending,
original Stop, resident Message/Finish handoffs, helper review and fresh human
publication decisions retain their existing contracts. A source failure or Stop
between Rebound and verification cannot acquire a forecast or draw output.

Five regression definitions exercise raw and owned authenticated commands with
human approve/reject, an original three-forecast allowance across
Message/Message/Finish, post-Rebound source loss, independent Stop with a partial
operator frame, and no-mutation custody/forecast/coverage refusals. They inspect
the exact retained successor/source/history pair through the original guarded
recovery contract. Synthetic neutral forecasts test protocol and work custody;
they establish no calibration or alignment result.

This composition serves FI-A02, FI-A12 and FI-I03 within the existing FA-073,
FA-111 and FA-138 contracts. Source/API/custody review completed. The execution
workspace became unavailable before syntax, formatting, compilation, runtime
tests or Clippy could run; required RCH qualification remains pending. No packet,
bead or production gate is closed.

### Keep the original governor through topology succession

A newly created `serve-learned-generated` sequence may combine
`topology_control` with its original campaign guard, independent governor and
explicitly funded numerical policy-promotion allowance. The first Message
selects the quiet topology opportunity. Later Messages and Finish retain the
same source, consumed opportunity and finite operator/governor allowances.

Governor callbacks wait only while the topology window is open, including the
separate Rebound and fresh-certification turns. This keeps the exact predecessor
stable without replacing or reauthenticating the governor. Its original role,
wall deadline, campaign history, prepared reports, cached responses and spent
work remain intact. Independent Stop and the original invocation deadline stay
live. Verified completion closes the window, after which the same governor can
service requests again.

Both governed sequence loaders check independently frozen successor inputs
against the original governor socket by normalized/canonical path and inode
before loading numerical or helper assets. Per-entry checks repeat the custody
validation without replacing the frozen selections. Governed recovery uses the
same checks and the additional exact recovered-boundary admission below.

For a required raw or owned predictor, use a forecast /5 artifact declaring the
exact bootstrap and successor policies in each recipe, and set
`pause_after_sampled_draws` to zero. Source succession finishes before the first
forecast. After the first Message is confirmed, its actor's finite `reply_ms`
window allows the governor to approve and the operator to apply the policy
change before the next forecast starts. The first observation retains the
post-topology authority epoch and original policy generation. Later observations
retain the promoted policy generation and its new authority epoch. The same
source and forecast allowances pay for every request. See
[governed policy domains](PREDICTIVE_POLICY_DOMAINS.md).

Topology succession revokes every pending or approved campaign in the same
transaction that replaces the graph. Their reports stay readable, and campaigns
that were already promoted or rejected keep that result. A revoked approval cannot
authorize promotion, even if its request is rewritten with the current predecessor.
A fresh
Request, separate governor Approve and paid operator Promote remain necessary.
Policy promotion still supplies no human publication key; every later Message
and Finish retain their native/source checks and independent human decision.

Seven regression definitions, plus one child-process peer harness, cover actual
authenticated topology/governor deferral and resumption, fresh policy promotion,
human rejection, Stop between the source stages, finite source/history custody,
before-asset admission and pathname/inode aliases, incomplete recovery-custody
refusal, and stale campaign refusal paired with successful fresh promotion.
They retain the actual successor bytes even after declaration inputs are removed.
This is source-reviewed composition of the existing FA-073, FA-130 and FA-138
contracts, not a new policy or authority format. Syntax, formatting, compilation,
runtime, Clippy and required RCH qualification remain pending; no gate closes.

### Continue governed recovery through a new topology opportunity

A governed remaining sequence may select `topology_control` alongside `--history-anchor`, its complete current recovery policy/campaign
inventory, and an exact paired `fa.mediated-submit/2` source checkpoint. Use
`--continue-generation` for interrupted generation or `--after-message` for
the original confirmed Message. The first remaining entry must be a Message;
a Finish-only suffix retains its ordinary recovery path without this control
selection.

Set `pause_after_sampled_draws` to the original cumulative draw count at that
recovered boundary. Admission rejects a crossed or future count, pending
numerical work, and a finished-but-unsubmitted Message. An after-Message
boundary additionally requires the sealed native continuation from original
request preflight, with matching actor revision and numerical position.
The later original continuation makes that exact stopped state Generating;
it does not reset counters or create another numerical allowance. For a
required predictor the recovered boundary must still be the original unsampled
prompt, before any native forecast, attempt, settled observation, lost coverage
or spent owned forecast work. An after-Message continuation has already spent
that frontier.

This check reads the same owner after its guarded recovery Fence and source
rebind, before operator/governor listeners, fresh certification or numerical
continuation. Stop and the first actor endpoint have already been admitted.
A refusal uses the existing startup-custody capture to retain the actual
acknowledged history/source pair when new output destinations were selected.
It never relabels the pre-recovery source cut as current.

The new invocation has explicitly selected finite operator/governor allowances.
Its topology source retains all historical work, limits and operation floors,
and its numerical owner retains all prior spending. One selected opportunity
survives every later resident handoff and reconnect. A queued rebind still
withdraws the old cut before separate fresh certification; Stop remains live
between those stages. Fresh review and a separate human decision are required
for every subsequent Message and Finish. Historical campaign approval cannot
authorize a promotion at the recovered or rebound cut.

Recovered command and boundary regression definitions accompany this source
change. They are not execution evidence. Independent source review is separate
from compilation, formatting, Clippy and runtime qualification, which remain
pending because the required RCH runner is absent and the execution workspace
became unavailable. No production gate or bead closes.

### Initial live service validation

Five service regression functions exercise actual authenticated commands,
fresh native review and human approve/reject outcomes, source loss or bypass
between Rebound and verification, Stop with an incomplete operator frame,
resident Message/Message/Finish and before-clock custody/mode refusals. They
check retained successor bytes and exact paired source/history custody. Six
client regressions check all phases and original accounting, malformed
authenticated replies, changed audiences and invented authority observations,
actor-role refusal before connection and the explicit-document-only protocol.

All 19 service/client Rust files passed syntax parsing with the genuine cached
older rustfmt, with unchanged source hashes and a clean scoped whitespace check.
The canonical qualified gate availability attempt stopped before Cargo with
`rch: command not found` (exit 127). These definitions are unexecuted: there is
no type-check, runtime, Clippy or qualified-formatting pass, and no deployment
gate or bead is closed.

## Select the live native resident service

A newly created native resident sequence can independently select the same original
source-control protocol before its first Message generates output. Use the
`topology_control` operator block and explicit Next/Propose documents above,
with `pause_after_sampled_draws: 0` and one operation:

```text
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER_PROFILE \
  --topology-profile ORIGINAL_TOPOLOGY_PROFILE \
  --retain-history-anchor NEW_HISTORY_OUTPUT \
  --operator-profile OPERATOR_PROFILE --tower-generation 41
```

An owner without campaign governance uses this finite source-control grant
directly. To select governance, add `--governor-profile GOVERNOR_PROFILE` and
the independently funded numerical policy-promotion grant to the operator
profile. This retains the original governed startup contract and separate
policy authority. Source control supplies no campaign approval or promotion.

The original topology profile also selects a new paired source-checkpoint
output. Creation requires a first Message, the original topology custodian and
the zero-draw opportunity. Explicitly anchored confirmed-Message recovery can
select its retained cumulative draw boundary as described below. A first Finish,
interrupted-generation continuation and reset selections do not acquire this
capability.
Existing ordinary native operator paths retain their own narrower contracts.

After initial source certification, the trusted scheduler opens the one quiet
window before native generation or acceptance of actor submissions. It keeps the same operator
and any separately selected governor/evaluator. Their callbacks wait while the
window is open; independent Stop, the invocation deadline and the original
finite transport lifetime remain in force. Refresh checks the current declared
source. Rebind first withdraws the old cut, then yields before the separate fresh
check of the independently frozen successor. A Rebound receipt cannot release
generation. Only acknowledged, verified completion permits the first Message to
continue, followed by its original helper review and separate human approval.

Every later Message and Finish retains the consumed opportunity and original
source spending. Publication still checks the current topology after the human
decision. Neither policy promotion nor the topology operator supplies that key.
Optional marginal or joint evaluation keeps its original accounting contract,
listener and candidate allowance.

A selected first actor precheck must name the actual epoch after this control
window, including any independently selected qualification. Only an explicitly
admitted topology-control profile defers creation's early epoch-zero preflight.
The mandatory comparison still runs before numerical work; an old epoch cannot
borrow a newly verified cut. Failed comparison retains the actual acknowledged
source/history pair. Creation without this opportunity retains its early check.

Paired source/history export selects frozen declaration bytes by the actual
complete source expectation. A successful successor, failed successor check,
or Stop after Rebound therefore retains the acknowledged successor and spent
source work. Export does not reread mutable declaration files or substitute the
initial graph. A mismatched expectation refuses export through the original
checkpoint validator. Source limits must fund initial certification, explicit
control work and all later publication checks; the control grant adds no budget.

### Recover a native Message boundary

An explicitly recovered native sequence can independently select the same source
control window before its first remaining Message:

```text
supervise_publication serve-native-generated CONFIG REMAINING_SEQUENCE REVIEWER_PROFILE \
  --after-message PREVIOUS_MESSAGE --topology-profile RECOVER_TOPOLOGY \
  --history-anchor PREVIOUS_HISTORY --retain-history-anchor NEW_HISTORY \
  --operator-profile OPERATOR_PROFILE --tower-generation 42
```

The recovery topology profile must retain its existing v2 paired source/history
custody. Select `topology_control.pause_after_sampled_draws` equal to the
recovered decoder's actual cumulative sampled draws, rather than restarting the
count at zero. An originally governed owner additionally requires
`--governor-profile GOVERNOR_PROFILE` and
`--recovery-requirements COMPLETE_CURRENT_INVENTORY`, with the complete
original/current policy and campaign expectations and independently funded
promotion operator. The grant funds one operation and its own finite queries;
it does not add source checks, numerical work, effect units or invocation time.
The remaining schedule may contain a single Message. Recovery uses its own
minimum schedule length while retaining any selected governor's independent
numerical allowance and credentials, and the complete unique request inventory.

Before next-source acquisition or live role startup, the original confirmed
Message continuation verifies the predecessor receipt, stream and numerical
state. The decoder must remain paused and Ready at that exact draw count,
without a pending generation or reservation. The stream must remain open with
equal confirmed and published prefixes and no unresolved release. A mismatch
retains the acknowledged recovery Fence pair without reading the next source
or sampling output. The live opportunity checks the same boundary again.
The service retains the actual prepared continuation command and complete
numerical inspection across source binding and certification. After control it
checks that same witness and submits that original command to continuation;
another preparation cannot substitute a changed numerical predecessor.

Refresh or Rebind then uses the already retained source custodian. A successful
rebind withdraws the old cut and yields before fresh successor certification;
Stop remains live between the two. The operator and any selected governor/evaluator
retain their original finite lifetimes, with other journal-changing role work
deferred while the initial opportunity is Armed and while its quiet window is
Open. Frozen successor declarations are retained
from admission, and later export records the actual acknowledged successor.
After completion, the remaining Message still needs new native/helper review,
its independent human decision and the final source check. Later releases do
not acquire another opportunity.

Regression definitions begin with two actual published Messages, retain four
sampled draws and four source checks, then recover at draw four. Recovery pays
one source check; Refresh or Rebind pays another; approved publication pays the
independent final check. Human refusal stops before that final check. Paired
cases cover a lost source after approval, exact draw mismatches, unsupported
modes, Stop and source loss between rebind and certification, and exhaustion of
the original five-check allowance without starting another generation. A cached
operation retry preserves the canonical journal and spent work.

Additional regressions recover a Message and Finish with separate governor and
evaluator processes. They withhold each fresh human key, retain listener identity
and original grants, and read back the original numerical work, source allowance,
confirmed prefix and all independent labels. The singleton admission regression
also preserves schedule, credential and separately funded replay requirements.

This native service composition is subject to the same source, authority and
verification limits stated above. Source review and dated formatter syntax
parsing do not replace required RCH compilation and runtime qualification.
No new production qualification or acceptance closure is claimed.
