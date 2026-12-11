# Native resident publication with retained topology

`supervise_publication serve-native-generated` accepts a topology profile alongside a finite native Message and Finish sequence. Each release checks the selected source before numerical work, and the driver's existing publication gate checks it again after human approval. The sequence keeps one source allowance and one Stop listener across its handoffs. Each successful Message still needs a confirmed execution before the next entry starts.

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin

supervise_publication serve-native-generated CONFIG SUFFIX REVIEWER \
  --after-message 92 --topology-profile RECOVER_TOPOLOGY \
  --history-anchor history-1.bin --retain-history-anchor history-2.bin
```

Use the same [native topology profile formats](NATIVE_GENERATED_TOPOLOGY.md) as the single-request service. Creation requires a `fa.mediated-create/2` profile specifying a new source-checkpoint destination. For recovery the `fa.mediated-submit/2` profile names the matching source checkpoint, original topology, successor source and a new checkpoint destination. An interrupted unsubmitted generation uses `--continue-generation` with the same pair of input archives and both new outputs. Recovery validates the exact history cut and retained source expenditure before the next source can bind.

The service preflights all scheduled endpoints and recipe/asset paths against archive destinations. A source failure after the recovery Fence retains the acknowledged history and source checkpoint for a corrected invocation. Terminal Stop takes the same sealed recovery path. Healthy completion or refusal retains the pair after the last action. Uncertain storage cannot export a stale checkpoint.

When an original release remains `Dispatching` or `Unknown`, use
[explicit native receipt reconciliation](NATIVE_RECEIPT_RECONCILIATION.md) with
its exact recipe and independently retained history/source pair. It can confirm
the original endpoint result without another generation or publication. A
missing receipt retains uncertainty. The resulting pair preserves source
spending and withdraws topology eligibility; a subsequent resident invocation
still needs its independently selected recovery and certification contract.

## Scheduled prechecks and independent supervision

A version-two native sequence can independently select an exact
`precheck_profile` for each Message or Finish, using the
[existing sequence schema](RESIDENT_NATIVE_PUBLICATION.md#exact-policy-prechecks-for-selected-releases).
The topology service also accepts an operator/profile-generation pair without
selecting a policy governor:

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE_V2 REVIEWER \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin \
  --operator-profile OPERATOR --tower-generation 41
```

That standalone operator may select original observations, explicitly paid
receipt resolution, undispatched cancellation, Unknown abandonment, target
narrowing and admission Stop, and finite held-review convening. The original
convening grant
can request fresh review of an actually held Message or Finish without starting
the next generation. Its finite allowance spans the whole sequence; every new
review needs current topology, fresh helper evidence and independent human
approval, followed by the original final topology check. An original paid Andon-window grant additionally requires the
independently selected accounting and evaluator. The same authenticated operator
listener, disclosure allowances, connection counters and invocation deadline
remain in force across every release. A new actor precheck does not renew them.
An explicitly funded credibility-promotion grant additionally requires the
original joint Andon policy and live independent evaluator. It uses the same
paid numerical replay and one-use promotion port as the native supervisor;
missing joint evidence cannot be replaced by marginal helper scores. The same
operator/evaluator and original source custodian survive the sequence, while a
new release still needs fresh source evidence, helper review and human approval.
Exact promotion retries preserve the original receipt and spent allowance. See
[the native promotion contract](NATIVE_GENERATED_TOPOLOGY.md#inspect-stop-and-precheck-the-original-topology-supervised-owner).
Policy promotion retains the separate governor and paid operator contract below;
other unsupported mutation grants refuse before startup.

Live receipt resolution uses the same original owner and finite operator grant
across resident releases and reconnects. The `resolution` profile must fund its
separate cumulative numerical replay allowance. Next supplies the exact current
predecessor; Resolve checks the original endpoint receipt without another send,
generation or source refresh. Missing receipt evidence remains charged Unknown.
An acknowledged result appears in the retained history/source pair with the
original source expenditure. See [live native receipt resolution](NATIVE_GENERATED_TOPOLOGY.md#inspect-stop-and-precheck-the-original-topology-supervised-owner).

A separately funded `narrowing` grant restricts the original resident owner
without requiring a campaign governor. One original query, mutation and numerical
replay allowance spans reconnects, renewed human offers and every scheduled
release. A retained completed Continue review can proceed through the native
driver's explicit continuation check, with the same generated action and input
but a fresh independent human request and decision. The original final topology
check remains mandatory, and the paired archives retain the actual narrowed
ceiling and cumulative source work.

Target permissions include the exact expected resource version. A sequence that
needs later Message or Finish versions must include those exact targets in its
restriction. A later larger selection cannot restore an omitted version. Neither
restriction nor a handoff refunds dispatched/Unknown work or renews the grant.
See [native topology narrowing](SCOPED_AUTHORITY_NARROWING.md#native-topology-services).

The resident narrowing regression definitions exercise Message/Message/Finish
through the same listener and original finite grant. An exact retry at later
handoffs returns the cached original acknowledgment; neither a new action nor
Finish replenishes query or mutation allowances. A paired negative case retains
only the first exact target version and requires an explicit refusal of the
successor, keeping the confirmed first Message and its original charge. These
are source scenarios awaiting required RCH compilation and execution.

Only confirmation of the selected current request's own Executed receipt can
satisfy the resident handoff. An unrelated settlement cannot advance it. A
resolution accepted during terminal reply grace is retained even if the service
is already finishing; it does not automatically restart the sequence. A later
invocation uses the newly retained pair and its explicit continuation contract.

The operator can also select independently funded
[cancellation and Unknown abandonment](NATIVE_GENERATED_TOPOLOGY.md#cancel-pending-work-or-retain-an-unresolved-liability).
Cancellation releases only an original undispatched reservation. Abandonment
retains charged liability and the pending stream obstruction, even when an
endpoint executed without an accepted receipt. Both use the original owner and
grant across reconnects, preserve source work, and retain the actual acknowledged
history/source pair. Neither supplies the current request's Executed receipt
required for the next resident entry. The native callbacks retire forward work
on an acknowledged IrrecoverablyUnknown disposition; actor observation remains
Unknown and the sequence cannot treat that liability as a confirmed prefix.

The standalone operator may also select one independently paid
[topology-control opportunity](LIVE_TOPOLOGY_CONTROL.md#select-the-live-native-resident-service)
before the first Message on creation or at an exact recovered confirmed-Message
boundary. Refresh and Rebind operate on the original source custodian and its
remaining budget. This selection requires no campaign governor; an originally
governed owner retains its complete governor and recovery contract.

Each actor precheck starts after its original generated Message or prepared
Finish is available, and retires before helper/human review. Queries inspect the
exact original intent without sampling, refreshing evidence or changing history.
Passing the precheck still requires the actor's original Submit, helper review,
independent human approval and final topology validation. Independent Stop remains
available during disclosure and every later handoff.

For recovery, each profile must select the actual epoch at its release boundary.
The first recovered disclosure is checked after original topology rebinding and
certification, before qualification or numerical continuation. It must also
account for a separately selected qualification's checked successor epoch. The
service never rewrites an expected epoch. A stale selection can leave an already
acknowledged recovery/source transition, whose actual terminal history and
checkpoint are retained; it cannot start another generation or emit a new actor
reference.

When a creation profile explicitly selects that topology-control opportunity,
its first precheck may select the expected epoch after Rebind. The service
defers only the early creation epoch-zero check, then compares the profile with
the actual original owner after the quiet window and before inference. A stale
epoch fails there even if the source transition succeeded. Ordinary creation
without this explicit opportunity retains the early epoch-zero requirement.

Admission reserves every future precheck profile and endpoint against the
complete schedule, operator/evaluator/governor contracts, original and current
topology files, source checkpoints and history archives. This includes canonical
ancestors, future absent paths and existing hard-link aliases. Conflicts refuse
before numerical assets or live custody are opened. Direct typed callers receive
the same custody checks before clocks or owner work.

Regression definitions cover full Message/Message/Finish publication, retained
operator and per-entry disclosure limits, correct and stale recovered epochs,
human rejection, Stop, deadline expiry, late topology loss and future custody
conflicts. These additions have independent source review; RCH compilation and
runtime qualification remain pending.

## Independent policy governance

The same resident service can retain its independent policy governor alongside
the original topology custodian. Select both the governor and its separately
budgeted promotion operator:

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin \
  --governor-profile GOVERNOR --operator-profile OPERATOR --tower-generation 41
```

The governor's exact campaign requirement is installed with the source, decoder
and topology in the first acknowledged image. The operator does not supply
campaign approval, and neither role supplies the human publication key. A paid
policy promotion retains the source allowance and original numerical work.
Successful replacement withdraws the previous topology certificate. Before the
resident service emits a reference under the promoted policy, the same custodian
pays for a fresh check of its original source under the existing Stop and deadline
boundaries. The original source allowance must cover this additional check;
policy replacement does not replenish it. Exact historical promotion retries
preserve a subsequently acquired certificate.
Every later release still needs fresh source evidence, helper review, a separate
human decision and the original final topology check after that decision.

Recovery also requires the complete independently selected current policy,
campaign inventory and history floors:

```sh
supervise_publication serve-native-generated CONFIG SUFFIX REVIEWER \
  --after-message 92 --topology-profile RECOVER_TOPOLOGY \
  --history-anchor history-1.bin --retain-history-anchor history-2.bin \
  --governor-profile GOVERNOR --operator-profile OPERATOR --tower-generation 42 \
  --recovery-requirements RECOVERY_REQUIREMENTS
```

Use `--continue-generation` instead of `--after-message` for an original
unsubmitted generation. The existing
[`fa.native-recovery-requirements/1` format](RESIDENT_NATIVE_PUBLICATION.md#independently-retained-recovery-requirements)
must match the selected governor and exact effective policy. The original
bootstrap policy remains in `CONFIG`. Recovery checks this inventory and the
paired source/history checkpoint before its sole Fence returns fresh governor,
human and topology roles. Missing or changed requirements cannot select an
unguarded opener. Confirmed output, numerical work, source spending and
uncertain effects remain retained.

Governance can also retain the independent evaluator described below. Creation
installs all selected contracts together; recovery additionally requires its
original `--evaluation-recovery` floors. Evaluator, governor, operator and
publication credentials remain independently checked. All selected contract,
archive and scheduled service paths are checked for overlap before live startup.
Authenticated Stop retains priority during recovery and throughout the sequence.

Validation uses the topology custodian's own frozen history anchor. Another
supplied history selection cannot replace it. A recovery inventory is accepted
exactly with explicitly selected governed recovery; creation and ungoverned
opening refuse an unselected inventory before any clock or replay. Requirements
files need independent custody from every future listener path, including a
readable file beneath an existing directory selected as a future socket.

For a previously promoted owner, independently select the full effective policy
and original campaign limits while keeping the bootstrap policy in `CONFIG`.
Matching only the policy generation is insufficient. When Andon is selected,
retain its exact original protocol, windows, joint selection and current floors.
Contract refusals before the Fence preserve the canonical and staging bytes and
old source/history pair, so corrected requirements can retry that same cut.
After an acknowledged Fence or Stop, the existing successor-pair rules apply.
Fresh governor, evaluator and human roles do not renew numerical, source or
effect spending. A recovered Finish confirms the original published prefix
without sampling again.

The new service regression definitions cover governed topology creation,
promotion and recovery. Dedicated evaluator regressions cover both marginal
and joint accounting, original-listener retention across promotion, labels for
old and current policy cases, source withdrawal before publication and refusal
of overlapping evaluator/governor credentials. Independent source review and
syntax parsing are complete; compilation and execution remain pending.

Additional regression definitions recover an actually promoted prefix with a
live independent governor and marginal/joint evaluators, exercise complete
policy/campaign/floor refusals followed by exact correction, and acknowledge Stop
with future source files unavailable. These additions have source review;
compilation, syntax/format qualification and execution remain pending.

### Control the original source before generation

A newly created sequence may select one zero-draw `topology_control`
opportunity in its original operator profile. After initial certification and
before the first Message starts generation, the same operator can request a
Refresh or select an independently frozen successor. Rebind and fresh
certification occur on separate turns with independent Stop between them.
Only verified completion releases generation. Later Message/Finish entries
retain the consumed opportunity, numerical owner and original source spending.
The independently selected grant is available with or without campaign
governance. Governed owners retain their separate promotion payment and governor.

The paired checkpoint retains the actual frozen successor after success,
refusal or Stop. Optional evaluator and governor callbacks wait during the quiet
window, retaining their original finite services. Every later publication still
needs its own helper/human review and final source check. See the
[native live-control command and contract](LIVE_TOPOLOGY_CONTROL.md#select-the-live-native-resident-service).

### Independent evaluation and Andon accounting

Select the evaluator when creating the original store. The following invocation
opens a single authenticated evaluator endpoint for the entire resident sequence.

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin \
  --andon ANDON_PROFILE --evaluator-profile EVALUATOR
```

For a remaining suffix, supply the original protocol and accounting windows,
the current evaluation recovery floors and a new independently authenticated
evaluator session. For a pending numerical generation, use
`--continue-generation` in place of `--after-message 92`.

```sh
supervise_publication serve-native-generated CONFIG SUFFIX REVIEWER \
  --after-message 92 --topology-profile RECOVER_TOPOLOGY \
  --history-anchor history-1.bin --retain-history-anchor history-2.bin \
  --andon ANDON_PROFILE --evaluator-profile NEW_EVALUATOR \
  --evaluation-recovery EVALUATION_REQUIREMENTS
```

The sealed recovery cursor verifies the selected accounting requirements and
the source checkpoint against the same history before the recovery Fence. At
that boundary, authenticated Stop can retain the terminal archive pair. A live
successor continues with its spent source allowance, original numerical
progress and retained evaluator cases. The new evaluator can assess an earlier
undecided case while a later Message or Finish still requires human approval.

The independently evaluated modes support ordinary streams and complete checked
publication, including producer change feeds, freshness and explicit
exact-snapshot fallback and explicitly bounded producer catch-up. Recovery pins
every original field before replay; there is no downgrade to simple witnesses.
The live evaluator excludes held-out publication qualification. Original and
campaign-governed publication additionally retain the held-out joint contracts
described below. Governance
requires its paired governor and promotion operator selections. Scheduled exact
prechecks and the independently selected observation/admission-Stop operator
compose under the complete custody and finite-budget rules above.

The service regressions exercise three real actor/reviewer exchanges, loss of the topology source during the second review, retained-prefix Finish recovery, missing next source, a future socket collision, the evaluated prefix and Finish, continued pending generation and authenticated Stop during evaluated recovery. They use fixture weights and helper programs. Required remote execution remains pending.

## Refresh or rebind topology after a confirmed Message

A recovered suffix can independently select one original-source
control opportunity at its first remaining Message. The configured cumulative
sampled-draw boundary must exactly match the paused original decoder after its
confirmed predecessor. Paired v2 source/history custody remains mandatory;
originally governed owners additionally retain the complete policy/campaign
recovery requirements and fresh independent governor. Creation still selects draw zero;
Finish-only suffixes and interrupted-generation continuation do not select this
window. See [the recovered native topology command](LIVE_TOPOLOGY_CONTROL.md#recover-a-native-message-boundary)
for admission, retained spending and Stop behavior. Fresh source certification
never replaces the separate human effect key.

## Recover with held-out joint qualification

An original native resident sequence can retain its complete publication profile
alongside topology and optional independent policy governance. This includes the
producer change feed, freshness policy, exact-snapshot fallback and the full
`fa.supervised-joint-publication/1` envelope:

```sh
supervise_publication serve-native-generated CONFIG SEQUENCE REVIEWER_PROFILE \
  --publication-profile JOINT_PUBLICATION \
  --topology-profile CREATE_TOPOLOGY --retain-history-anchor history-1.bin \
  --governor-profile GOVERNOR --operator-profile OPERATOR --tower-generation 61
```

Creation installs the joint guard in the same acknowledged image as the original
source, decoder, optional campaign inventory and uncertified graph. It retains
the lawful baseline committee. Fresh held-out activation requires real prior
history and remains an explicit recovery operation.

After confirmed Messages, a remaining suffix can consume one independently
selected capsule through the original bounded qualification reader:

```sh
supervise_publication serve-native-generated CONFIG SUFFIX REVIEWER_PROFILE \
  --after-message 92 --publication-profile JOINT_PUBLICATION \
  --topology-profile RECOVER_TOPOLOGY \
  --history-anchor history-1.bin --retain-history-anchor history-2.bin \
  --governor-profile GOVERNOR --operator-profile OPERATOR --tower-generation 62 \
  --recovery-requirements RECOVERY_REQUIREMENTS \
  --credibility-activation QUALIFICATION_CAPSULE
```

The governor, operator and recovery-inventory flags are required together when
the original owner selected campaigns. The ungoverned route omits that group.
Both routes require the exact original publication profile and paired topology
and history custody. A changed or omitted joint policy, feed policy, fallback or
witness limit refuses before the recovery Fence. The existing
[qualification format and independent evidence rules](RESIDENT_NATIVE_PUBLICATION.md#requalify-the-original-helper-congress-after-recovery)
apply without importing scores, authority or new spending allowances.

The original recovered owner consumes the capsule once before the first new
release. Successful activation advances authority once and withdraws the old
topology certificate. The service then pays for fresh certification of the same
retained source before generating or emitting a reference. Independent Stop and
the original deadline cover the read, activation and source check. The final
topology check after fresh human approval remains separately required. Source
limits must fund the additional check; activation does not replenish them.

Later handoffs use the retained qualification without reopening the capsule.
Finish confirms the original published prefix without sampling new text.
Human rejection, stale or insufficient evidence, and source loss after
activation cannot publish. An acknowledged activation or recovery Fence remains
in history when later work refuses, and the retained successor source/history
pair describes that actual state. Existing numerical work and effect charges
survive every branch.

Capsule paths must be independent of the current store, evidence source,
topology inputs/outputs, history archives, publication inputs and all future
service endpoints. These checks apply in either governor/capsule selection order
and before live startup. Fresh activation during creation or
`--continue-generation` remains refused. Independent live evaluation and Andon
retain their separate supported composition and cannot be selected with this
held-out activation route.

Additional regression definitions cover actual joint/feed Message prefixes,
qualified Finish with independent governor inspection and fresh human approval
or rejection, source loss after activation or after the human decision, exact
contract recovery, insufficient/stale capsules and custody conflicts. Source
review and syntax parsing are distinct from execution; required RCH compilation
and runtime qualification remain pending.
