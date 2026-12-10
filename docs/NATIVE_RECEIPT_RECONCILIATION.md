# Reconcile original native publication receipts

An original source-bound native Message or Finish can retain a charged
`Dispatching` or `Unknown` liability after its endpoint has already recorded the
effect. The explicit `reconcile-receipts` command reconstructs that original
history and queries its endpoint receipts. It returns the selected original
actor outcome and retains the acknowledged history. A topology-bound history
also retains its exactly paired topology checkpoint. Both plain and independently
accounted histories use the original complete guarded numerical reconstruction.

This implements the existing Resolve contract in plan sections 8.2–8.5 and
16.4. It preserves the external-control boundary and the separation between
recovered computation and external effects described by FI-A02 and FI-I03.
Numerical replay verifies the original history; it does not start a new
generation, review, approval or publication.

## Select the original request and custody

For a native history without topology, supply its complete independent recovery
requirements and one new history output:

```sh
supervise_publication reconcile-receipts CONFIG REQUEST_ID \
  --native-text ORIGINAL_RECIPE \
  --recovery-requirements ORIGINAL_REQUIREMENTS \
  --history-anchor history-before.bin \
  --retain-history-anchor history-after.bin
```

The requirements document is mandatory on this route, including for a history
whose effective policy still equals its bootstrap policy. It pins the exact
effective policy, campaign guard or explicit absence, other native guard
absences, and all three independent recovery floors. The command does not
derive these requirements from whatever is on disk or silently choose zero
floors. `CONFIG` and the original recipe separately pin the source identity,
decoder, tokenizer, stream, reserve and selected publication contract.

Use `fa.native-receipt-requirements/1` with `guards.campaigns: null` when no
campaign guard was installed. Select `fa.native-recovery-requirements/1` and
the original campaign limits when it was. Both require explicit
`decoder_stop`, `identity` and `credential` absences in this command's supported
native profile. A topology or prediction history cannot be reinterpreted as a
plain history, and omitting `--andon` from an accounted history refuses before
any recovery mutation. The evidence source need not exist for reconciliation.

For a topology-bound history, select its original paired source custody:

```sh
supervise_publication reconcile-receipts CONFIG REQUEST_ID \
  --native-text ORIGINAL_RECIPE \
  --topology-profile RECOVER_TOPOLOGY_V2 \
  --history-anchor history-before.bin \
  --retain-history-anchor history-after.bin
```

The topology profile uses the existing `fa.mediated-submit/2` format. Its input
source checkpoint must match the independently retained input history anchor;
its checkpoint destination is the new paired source output. Both output paths
must be independently retained, new paths. Archive, authority-store, recipe,
asset and evidence paths retain the original canonical-path and inode checks.
The live source and next-topology files need not be available for historical
receipt reconciliation.

`REQUEST_ID` selects an already recorded actor request. The complete native
recipe must match its original generation, generation revision and completed
text intent. An explicit Finish additionally selects its exact preceding
confirmed Message:

```sh
supervise_publication reconcile-receipts CONFIG FINISH_REQUEST_ID \
  --native-text ORIGINAL_RECIPE --finish-after-message MESSAGE_REQUEST_ID \
  --topology-profile RECOVER_TOPOLOGY_V2 \
  --history-anchor history-before.bin \
  --retain-history-anchor history-after.bin
```

Without topology, replace `--topology-profile` in the Finish command with the
mandatory `--recovery-requirements`. The original Finish validator checks the predecessor's executed receipt, target
version and cumulative published prefix. An absent request, changed recipe or
incorrect predecessor cannot create a replacement request.

Select every original publication and recovery requirement explicitly:

| Option | Contract retained |
| --- | --- |
| `--publication-profile PROFILE` | Original witnesses, producer feed, bounded freshness, snapshot fallback and eligible held-out joint publication selection. |
| `--andon PROFILE --evaluation-recovery FLOORS` | Original marginal or joint Andon protocol, windows, policy and independently selected evaluation floors. |
| `--recovery-requirements REQUIREMENTS` | Exact effective policy, campaign inventory when present, other guard requirements and monotone recovery floors. Mandatory without topology; may also independently strengthen the topology route. |

A governed history uses `fa.native-recovery-requirements/1`. A history with a
direct policy replacement and explicitly absent campaign governance uses
`fa.native-receipt-requirements/1`, with `guards.campaigns` set to `null` and the
complete effective policy and floors. Omitting or weakening a recorded guard
does not select a different recovery path. The bootstrap policy stays in
`CONFIG`; the independent requirements select the effective recovered policy.

## One original settlement transaction

The sealed native cursor verifies the same original numerical, source,
publication, policy, guard and optional accounting history. Before the clock
or any mutation, its finalizer validates the exact recorded request and requires
the independently retained anchor to cover the entire selected cut. A
topology-bound finalizer also prepares the matching source checkpoint. It then moves the original reconstructed
machine and locked store into the existing fixed transaction:

1. **Fence** withdraws old authority and source eligibility, including current topology eligibility when installed.
2. **Time** records the one supplied trusted elapsed tick.
3. **Sweep** queries original endpoint receipts and eligible expiry seals.

These three events are acknowledged in one canonical replacement. They require
ordinary remaining journal capacity; terminal-only Stop reserve cannot fund
them. The complete native history is not replayed again to perform these steps.
The clock is called once after complete replay and admission. Canonical bytes
are checked before that clock and again before staging cleanup and replacement.

The returned result contains the original `Knowledge<ActorOutcome>` and its
immutable acknowledged custody. It exposes no live owner, source reader, helper,
human reviewer, evaluator or publication permit. For topology histories, the successor checkpoint retains
the same source documents, checks, reserved bytes and last source operation. Its
graph is unavailable following Fence. A later live service must satisfy its
own recovery and fresh-certification requirements.

| Original endpoint evidence | Result of the existing settlement rules |
| --- | --- |
| Retained executed receipt | The original request may become confirmed executed; the effect is not sent again. |
| Retained nonexecution receipt or eligible atomic expiry seal | The original request may become confirmed not executed, with only the original settlement's permitted budget release. |
| No receipt before the execution deadline | The liability remains Unknown and charged. |
| Receipt retention has expired | Uncertainty remains; an expired receipt is not evidence that the effect did not happen. |

The sweep can inspect other pending liabilities in the same original journal.
The command reports the selected request's outcome and lists remaining
Dispatching, Unknown and IrrecoverablyUnknown attempt IDs; it does not assert
that all other requests settled. Numerical position, sampled draws, acknowledged work,
source expenditure and previous helper work retain their original histories.
Physical historical replay can consume computation again; no exactly-once CPU
claim is made.

The plain JSON report uses `fa.native-reconciled-history-result/1`; the topology
report retains `fa.native-reconciled-receipt-result/1`. Each outer
`knowledge` describes the acknowledged reference transaction, with
`authentic_origin: unknown` and `source_truth: not_established`. The nested
`actor_response` uses the original actor wire encoder and preserves the
selected receipt's own Known or Unknown basis. Revision, epoch, charged units,
execution count and unresolved attempt IDs describe that same acknowledged cut.
`history_anchor_retained` reports the original history export. Topology reports
add `topology_checkpoint_retained` and `source_available`; one successful export does not count as a complete
pair. An unresolved selected receipt produces the report and an unsuccessful
command result. The report supplies no authority.

## Recover custody after an interrupted export

An acknowledged replacement survives a later deadline, archive-export failure
or response-write failure. The command attempts the history export, and both paired archive exports when topology is selected,
before reporting those late failures. It never retries the effect to obtain a
cleaner response.

When the old independently retained history is still available, a plain receipt
can repair custody with the same complete requirements and a fresh output:

```sh
supervise_publication reconcile-receipts CONFIG REQUEST_ID \
  --native-text ORIGINAL_RECIPE --recover-receipt-checkpoint \
  --recovery-requirements ORIGINAL_REQUIREMENTS \
  --history-anchor history-before.bin \
  --retain-history-anchor repaired-history.bin
```

Accounted histories must also select the original `--andon` and
`--evaluation-recovery` documents during repair. Their exact windows, joint
policy when present, and all counter floors remain enforced. No evaluator or
other live role is released to repair export.

When topology is installed, retain the old independently selected pair and
choose fresh output destinations:

```sh
supervise_publication reconcile-receipts CONFIG REQUEST_ID \
  --native-text ORIGINAL_RECIPE --recover-receipt-checkpoint \
  --topology-profile RECOVER_TOPOLOGY_WITH_FRESH_OUTPUT \
  --history-anchor history-before.bin \
  --retain-history-anchor repaired-history.bin
```

This restricted mode accepts the unchanged original cut or exactly one
`Fence → Time → Sweep` suffix. At an unchanged cut it performs the original
single settlement. At the exact visible successor it confirms canonical
storage and exports the history, plus the paired source checkpoint when selected,
without another clock, event or replacement.
An unrelated suffix, changed source work or divergent history refuses.

The suffix proves exact history custody through that transaction and, for
topology histories, the paired source custody. Sweep records no
triggering request identity, so confirmation reports the selected original
request at the acknowledged cut without claiming that request initiated the
earlier sweep. The selected native request and full recovery requirements are
still verified. Neither an archive nor its import authenticates its external
origin or protects against joint rollback of all independently retained copies.

## Failure and verification boundaries

One monotonic invocation budget covers intake, every original replay event and
the Ready boundary. Deadline expiry before finalization changes no history. A
late deadline reports the acknowledged cut and retains available outputs. A
single synchronous replay event or storage barrier can exceed that budget; the
command makes no hard latency guarantee.

Incomplete replay, changed canonical bytes, wrong original request, mismatched
source/history custody, insufficient ordinary capacity and failed persistence
return no acknowledged receipt candidate or live authority. A storage error can
leave a complete replacement visible; only subsequent exact recovery can
confirm it. The existing `serve-open` path keeps its conservative refusal for
uncertain native topology receipts; this separate command supplies explicit
settlement without broadening live operator grants.

Regression definitions cover plain and accounted native endpoint outcomes,
atomic expiry seals, retention loss, retained charges and numerical work,
full guard and current-policy selection, paired export and exact repair,
canonical substitution, and uncertain replacement barriers. These
are source definitions, not execution evidence. Required RCH formatting,
compilation, runtime tests, Clippy and complete qualification remain pending
because the required runner is unavailable. FA-014 and FA-073 remain open.
