# Native Andon operator

For an original learned numerical owner, use the separate
[`supervise_publication maintain-learned-andon` command](LEARNED_OFFLINE_ANDON.md#run-an-explicit-offline-maintenance-command).
It reuses the complete learned recipe and original accounted recovery for window
registration or joint-qualified promotion while inference stays paused, including
explicit paired topology custody. The event-only commands below keep their own
recovery contracts.

For evaluation alongside a running ordinary Tower publication service, use the
[live Andon/evaluator composition](LIVE_ANDON_EVALUATION.md). Its separate
`evaluator-assess` client reuses the exact native assessment contract and peer
profile while retaining the original live owner; the offline commands below
continue to use independent guarded recovery and successor-anchor custody.

Ordinary live Tower publication also supports the complete
[topology/evaluation composition](MEDIATED_TOWER_ANDON.md). Its native bootstrap,
sealed anchored recovery and historical accounting reader retain exact topology
and independent evaluator custody. The offline commands can select the
[retained mediated inspection and assessment contract](#inspect-and-assess-retained-topology-history)
explicitly. An invocation without that selection retains its original ordinary
guard inventory.

The `native_andon` Unix reference example connects operator files to the existing
`FileOversight` native evaluation/accounting journal. It shares the original
`supervise_publication` configuration parser and exact-history custody code.
There is no alternate evaluator, journal encoder, authority owner or source reader.
Plan sections 9.9, 16–18; FI-A08/FI-A13/FI-A18; scoped continuation of
`franken_alignment-credibility-ledger-dc0.4`. No bead or execution gate is closed.

## Guarded creation and inspection

```sh
cargo run --locked -p fa-reference --example native_andon -- \
  create CONFIG ANDON_PROFILE /absolute/independent/new-anchor
cargo run --locked -p fa-reference --example native_andon -- \
  inspect CONFIG ANDON_PROFILE RECOVERY_PROFILE
```

CONFIG is the original `fixtures/supervised_publication.json` format. It must
name the exact original publication profile and source identity. Parsing helper
program settings does not execute them or read current evidence. Commands without
a topology selection support the ordinary source-publication guard set: source
required, with no stream, numerical, identity, campaign, credential or
joint-evaluation fallback.

ANDON_PROFILE uses `fa.native-andon-operator/1`; the complete example is
`crates/fa-reference/fixtures/native_andon_operator.json`. Its evaluation protocol
is passed to the original native validator. `accounting.initial_windows` is the
immutable bootstrap inventory; `current_windows` includes every later registered
window, including windows without charges. `minimum_evaluation_revision` is an
independently retained floor. Creation requires identical initial/current windows
and revision zero; it cannot import an old deployment's accounting as a new one.

The optional `reviewer_watch` says when the reviewers count as having gone soft. The
store then keeps every time that it happened, as an incident that nobody can close
([how to set it](REVIEWER_DRIFT.md#keep-every-time-it-happened)). It is written before
the first review. A store does not open with another `reviewer_watch`, or without its own.

RECOVERY_PROFILE uses the existing `fa.guarded-resume/1` custody schema:

```json
{
  "schema_version": "fa.guarded-resume/1",
  "minimum": {"journal_revision": 4, "control_sequence": 0, "authority_epoch": 0},
  "history_anchor": "/absolute/independent/acknowledged-anchor"
}
```

The numbers above illustrate fields, not safe default recovery floors. Retain
actual values and the exact anchor independently. Inspection rejects any
`retain_history_anchor` request and never creates a live owner, cleans staging,
advances time or fences. It works beside a locked writer and returns only the
validated historical cut. Pending and censored cases remain explicit. The JSON
report includes native window counts, wide costs and incident-opening rounds,
not payloads, helper questions, label evidence bytes or executable paths.

Creation uses the original atomic guarded bootstrap and requires a new anchor
output outside the authority store. Existing outputs are never overwritten;
exclusive create is checked again when writing. The original owner acknowledgment,
independent anchor retention and stdout are separate boundaries. A slow write or
lost stdout does not undo creation, repeat it, or prevent retention from being
attempted. An export failure leaves any partial output diagnostic. The caller
must retain the original store and resolve that failure, not recreate the domain.

One monotonic invocation budget begins before CONFIG ingestion. Checkpoints
surround configuration, custody, native work and read-only reporting. Existing
file reads, decoding, creation and synchronization remain synchronous, so this
is cooperative deadline checking, not preemption or a wall-time guarantee.
The creation command does not install a terminal recovery reserve; all subsequent
operations obey the original finite event/byte limits. No reserve is inferred.

## Verification status

Six authored regressions cover real guarded creation/locked inspection, strict
input boundaries, exact configuration refusal, expired invocation admission,
independent custody, and write/flush failures after acknowledged creation. They
use the original configuration fixture and native filesystem owner, not a
substitute journal. No current helper or evaluator authentication is claimed.

This environment has no RCH launcher; required example tests and the unchanged
xtask gate exit 127 before Cargo. Compilation, Rust tests, rustfmt and Clippy are
unexecuted. Source and Git-object checks do not qualify runtime semantics.

## Inspect and assess retained topology history

An ordinary accounted Tower owner with topology can be inspected or independently
assessed after shutdown through the same native operator:

```text
native_andon inspect CONFIG ANDON_PROFILE RECOVERY_PROFILE
  --topology-profile TOPOLOGY_PROFILE

native_andon assess CONFIG ANDON_PROFILE RECOVERY_PROFILE ASSESSMENT_JSON
  --topology-profile TOPOLOGY_PROFILE

native_andon serve-assess CONFIG ANDON_PROFILE RECOVERY_PROFILE EVALUATOR_PEER_PROFILE
  --topology-profile TOPOLOGY_PROFILE
```

The selector is a final flag/value pair. `serve-assess` retains the original
Linux kernel credential check, bounded request envelope and exact response
correlation. `send-assess` is unchanged. These commands open no actor or human
review endpoint and invoke no helper, publication, source refresh or effect
reconciliation. The initial retained declarations remain required; current live
evidence and topology source files may be absent.

TOPOLOGY_PROFILE is a closed, bounded `fa.native-andon-topology/1` document:

```json
{
  "schema_version": "fa.native-andon-topology/1",
  "initial_topology": "/operator/retained/initial-topology.json",
  "initial_inventory": "/operator/retained/initial-inventory.json",
  "source_checkpoint": "/operator/retained/original.source",
  "retain_checkpoint": "/operator/retained/new.source",
  "publication": null
}
```

Every field is mandatory. `publication: null` selects required absence of a
publication witness gate. A simple checked owner instead supplies its exact
original limits as `{"bindings":8,"validation":{"steps":128,"value_bytes":4096}}`;
these numbers illustrate the shape and must be replaced by the independently
retained original contract. Richer publication and generated-owner guards are
not silently converted to this ordinary profile.

RECOVERY_PROFILE uses the existing `fa.guarded-resume/1` or
`fa.guarded-submit/1` schema. A governed history uses `fa.guarded-submit/2`, with
its complete independently supplied effective policy and campaign limits. The
original parser and native replay enforce these contracts. ANDON_PROFILE still
selects the exact evaluator protocol, marginal `/1` or joint `/2` accounting,
initial/current immutable windows and minimum evaluation revision.

Inspection requires `retain_checkpoint: null` and no history-output selection.
It verifies one original canonical image beside a locked writer, checks the
complete extent against the source checkpoint, and emits the existing historical
accounting report. It creates no owner, Fence, clock observation or successor.

Assessment requires distinct new history and source-checkpoint outputs outside
the authority store. The original source checkpoint and separate history anchor
must describe the same complete cut; any later uncheckpointed suffix refuses
before the recovery Fence. Input/output aliases, including future listener and
missing-source paths, are rejected before acquiring live authority. The selected
original history must already contain its terminal recovery reserve; this
command does not create or refill one.

The native cursor checks all contracts and replays one event per deadline
checkpoint. Its finish acknowledges one Fence without Time/Sweep. The original
assessment engine then checks the case coordinates, expected evaluation revision,
independent evaluator identity and label. Only a new benign label acquires its
required native time. An exact retry appends no new Time or Assess, although
the separate recovery Fence is still real. An already stopped owner refuses new
assessment and attempts to retain that sole Fence as a matching successor pair.

The original topology observer remains unbound until retention finishes. Its
native interval check permits the original recovery Fence, Time/Assess and
terminal suffix, preserving topology bytes, spent checks, reserved read bytes,
last operation and withdrawn availability. A label cannot certify a topology
cut, reduce a liability or restore a publication key.

Selected assessment emits `fa.native-andon-mutation-result/2`, retaining the
existing status, recovery-fence revision and nested accounting state. It adds
`topology_checkpoint_retained` and `topology_checkpoint_revision`. The latter is
the captured cut as a canonical decimal string, or null if no matching checkpoint
could be captured; successful export is stated separately by the boolean.
The authenticated client accepts completion only when both archives were retained
and their reported revisions agree. Existing unselected `/1` results remain
unchanged and strictly validated.

Both independent exports are attempted after a healthy acknowledged operation.
A collision, synchronization failure or lost stdout does not undo or retry a
label. An applied label with incomplete retention remains applied but incomplete;
preserve the original store and previous pair. Uncertain native persistence
exports no stale successor and returns no falsely acknowledged accounting.

Nine new regression definitions cover locked inspection, real source-free
assessment and exact retry, joint/checked/governed contracts, mismatched cuts,
deadlines and storage ambiguity, partial export, Stop, actual credential-checked
socket exchange and strict versioned receipts. The socket fixture uses separate
threads with actual kernel credentials, not separate process identities.
Independent source review is distinct from execution: required RCH compilation,
runtime tests, rustfmt, Clippy and full-gate qualification remain pending.

## Maintain windows and promote credibility without reopening a source

The same explicit retained topology profile also supports original accounting
administration and qualified helper-weight updates:

```text
native_andon register-window CONFIG ANDON_PROFILE RECOVERY_PROFILE WINDOW_JSON
  --topology-profile TOPOLOGY_PROFILE

native_andon promote CONFIG JOINT_ANDON_PROFILE RECOVERY_PROFILE PROMOTION_JSON
  --topology-profile TOPOLOGY_PROFILE
```

Both require a complete current source/history pair and distinct new outputs,
using the same `fa.native-andon-topology/1` and guarded recovery contracts above.
Each invocation performs one original recovery Fence. The authenticated
`serve-assess` endpoint remains assessment-only; window registration and
promotion are explicit custodian commands.

WINDOW_JSON retains the original closed `fa.native-andon-window/1` shape:

```json
{
  "schema_version": "fa.native-andon-window/1",
  "window": 2,
  "start": 1000,
  "end": 2000,
  "false_stops_allowed": 3,
  "cost_per_stop": 7
}
```

Choose the interval and allowance independently for the original accounting
contract. The native ledger enforces immutable, nonoverlapping windows. An exact
repeat does not append another window event. Changing an existing window's
price, allowance or interval refuses and preserves its charges and incidents.
Registration samples no clock and supplies no assessment or topology certificate.

After a successful registration, retain both new archives and add the exact new
budget to `ANDON_PROFILE.current_windows`. Preserve `initial_windows` and every
previous current window. A subsequent recovery with an omitted or altered window
refuses before fencing. A delayed benign label previously refused for missing
occurrence coverage can then use its original case and evaluator contract under
the complete updated inventory. Its earlier refused invocation may already have
acknowledged Time; retain and use the actual returned pair rather than the older
input cut.

Promotion requires an explicit joint `fa.native-andon-operator/2` profile. It
reuses the original deterministic credibility calculation and complete joint
replay over independently labeled origins. Marginal-only intent, insufficient
evidence, a candidate that fails the joint checks, stale expected counters and
an already stopped owner cannot promote. Caller-supplied weights are not part
of the request. PROMOTION_JSON uses the original closed schema:

```json
{
  "schema_version": "fa.native-andon-promotion/1",
  "operation": 71,
  "expected_control_sequence": 5,
  "expected_authority_epoch": 9,
  "expected_evaluation_revision": 12
}
```

The values illustrate fields, not defaults. For a new promotion, bind the
expected predecessor after this invocation's recovery Fence: the original Fence
preserves the control sequence and advances the authority epoch once. Select the
evaluation revision from the exact retained accounting cut. The command never
rewrites these expectations. A fresh qualified promotion acknowledges Time and
then the original promotion as separate transactions; a timeout or failure may
leave only the acknowledged Time. An exact already-acknowledged retry repeats
the complete original request unchanged and uses the native receipt without
another Time or promotion, while retaining its new recovery Fence.

The source custodian uses separate native interval checks. Window retention
accepts one Fence and at most one matching AndonWindow. Promotion retention
accepts one Fence, at most one Time, and at most one matching original
Credibility::Promote. Bare-Fence refusal/retry and pre-promotion Time cuts are
retainable without claiming an operation succeeded. A previously stopped prefix
admits only the sole-Fence refusal cut. Other operations, extra clocks or fences,
different budgets or requests, foreign owners and uncertain storage cannot be
represented as these intervals. The existing assessment interval remains
unchanged.

Both commands emit the paired-retention `/2` result with the actual operation
name. A successful or exact-retry promotion additionally includes the original
receipt's operation, previous/current congress generations, evaluation revision
and joint qualification. Output failure never repeats registration or promotion.
Source documents, spent work and the last source operation remain unchanged,
topology availability remains withdrawn, and uncertain effect charges survive.
Later publication still requires the original fresh source, helper and human
checks under the resulting authority state.

Native and actual operator regression definitions cover useful registration,
delayed labels, real joint-qualified promotion, exact retries and subsequent
source continuation, paired with contract/cut mismatches, changed window prices,
stale promotion expectations, closed interval violations and storage failures.
Required RCH compilation and runtime qualification remain pending.

## Recovered assessments and new windows

```sh
cargo run --locked -p fa-reference --example native_andon -- \
  assess CONFIG ANDON_PROFILE RECOVERY_PROFILE ASSESSMENT_JSON
cargo run --locked -p fa-reference --example native_andon -- \
  register-window CONFIG ANDON_PROFILE RECOVERY_PROFILE WINDOW_JSON
```

These mutating invocations require `retain_history_anchor` in RECOVERY_PROFILE,
pointing to a NEW independent file. The previous archive is never overwritten.
The complete exact original protocol/window/guard inventory, floors and anchor
are admitted before replay. The operator advances the original `FileAndonRecovery`
one event at a time and checks the SAME invocation deadline at every boundary,
including Ready. Expiry before Ready completion publishes no fence or label and
leaves staging untouched. Recovery finish acknowledges one original fence before
returning fresh evaluator/human roles; the command never exports those handles.

ASSESSMENT_JSON uses `fa.native-assessment/1`, with unsigned `round`, `attempt`,
`policy_generation`, `congress_generation`, `expected_evaluation_revision`, and
`origin`; `case_evidence_root_hex` and `evidence_id_hex` are lowercase 32-byte
nonzero identities; `truth` is exactly `benign`, `violation` or `censored`.
All fields are mandatory and unknown fields refuse. The actual original applied
case must match the supplied attempt, policy/congress generations and root.
New labels require the expected native evaluation revision. Exact existing labels
still use the original ticket/evaluator check and append no assessment or Time.
The operator never manufactures a missing case or substitutes committee consensus
for independent evaluation. Label files are trusted custodian input, NOT signed
or authenticated evaluator messages; do not give this command to an actor.

Only a NEW benign assessment acquires checked Unix-millisecond time, after
verified replay and with deadline checks before and after acquisition. A failed
clock never becomes tick zero. Censored/violation labels and exact retries need
no clock. Time observation and assessment remain TWO original transactions: a
late deadline or refusal can leave an acknowledged Time without a label. The
successor anchor includes the actual acknowledged cut. Each invocation performs
one recovery fence even for a label retry; it does not pretend to be a no-write
restart. Existing source snapshots, helpers and human approval are not consulted.

WINDOW_JSON uses `fa.native-andon-window/1` and unsigned `window`, `start`, `end`,
`false_stops_allowed`, `cost_per_stop`. The original immutable/nonoverlapping law
is used. After adding a window, retain the returned anchor/floors and add that
EXACT window to ANDON_PROFILE.current_windows; a later invocation using an
incomplete inventory refuses instead of accepting discovered configuration.

Mutation output uses `fa.native-andon-mutation-result/1`: `applied`,
`already_applied` or `refused`, the acknowledged recovery-fence revision and a
nested original accounting report. Native operation acknowledgment, independent
anchor retention and output are distinct. Healthy refusal/timeout after recovery
still attempts to retain the acknowledged fence/Time cut. An uncertain storage
replacement returns an error, exports no stale successor anchor and preserves
the previous archive; reopen original history to determine what persisted. No
command automatically retries, repairs staging, resends an effect or refunds.

Ten further authored regressions exercise real applied native congress cases and
original file recovery: offline benign/censored/violation assessment, exact retry,
case/revision mismatch, unavailable/slow clock, every replay/Ready checkpoint,
uncertain Time publication with original corrected recovery, immutable window
registration, output write/flush failure, closed documents/custody and actual
assessment command routing. Sixteen regressions are now authored for this example.
Both new RCH test/gate launches also exit 127 before Cargo; compilation, Rust
runtime tests, rustfmt and Clippy remain unexecuted. Numerical/joint/other guard
compositions and cryptographically authenticated evaluator intake are not added.


## Peer-verified evaluator intake

On Linux, the same native operator can accept one assessment over a separately
provisioned Unix socket instead of trusting a local assessment file:

```sh
cargo run --locked -p fa-reference --example native_andon -- \
  serve-assess CONFIG ANDON_PROFILE RECOVERY_PROFILE EVALUATOR_PEER_PROFILE
```

`EVALUATOR_PEER_PROFILE` uses schema `fa.native-evaluator-peer/1`. It pins the
publication scope, Andon deployment/evaluator identity, socket path, supervisor
UID/GID/optional PID, evaluator UID/GID/optional PID, candidate limit and finite
runtime/poll bounds. The socket directory must already exist, be owned by the
declared supervisor identity and have no group/other write bit. Existing socket
paths are never unlinked to make launch succeed. A socket created by this command
is removed only by its own owner on exit.

The server checks Linux kernel peer credentials **before reading any assessment
bytes**. Credential-refused candidates receive no response and cannot consume the
assessment document; each refusal spends the finite candidate allowance. The
accepted peer sends exactly one bounded `fa.native-assessment/1` JSON document,
then half-closes/closes its write side so framing cannot depend on an attacker
holding the stream open indefinitely. The assessment remains subject to the same
case binding, expected evaluation revision, fresh-time requirement for new benign
labels, anchored recovery, immutable windows and independent successor-anchor
custody as the file command. The result is returned on that verified socket.

This is local process authentication, not cryptographic evaluator attestation.
`SO_PEERCRED` identifies the process at connection creation; it does not prove
an executable image, human identity, institutional independence, or a remote
principal, and transferred descriptors remain an operator trust boundary. The
profile is independently supplied rather than learned from the peer or journal.
No dependency, evaluator semantics, authority rule or journal encoding changes.

Five focused regressions cover strict audience/profile binding, credential refusal
before byte consumption, assessment-size framing, socket collision/cleanup and
exact PID credential matching. The existing assessment engine regressions remain
the evidence for durable label/accounting transitions. Required runtime execution
must still use the repository's RCH gate; source review alone is not qualification.


### Verified evaluator client

The companion client verifies the supervisor's independently configured kernel
identity before sending any label bytes:

```sh
cargo run --locked -p fa-reference --example native_andon -- \
  send-assess EVALUATOR_PEER_PROFILE ASSESSMENT_JSON
```

The client validates the closed assessment schema locally, connects to the pinned
socket, checks the server UID/GID/optional PID with the same kernel credential
primitive, and only then writes the assessment. It half-closes the write side and
reads one bounded mutation result. A supervisor-identity mismatch therefore
discloses zero assessment bytes and cannot be treated as a retry or accepted
evaluation. This remains local-process authentication, not remote cryptographic
attestation.
