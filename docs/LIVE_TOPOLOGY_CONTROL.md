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
  contents against the current independently selected expectation. Changed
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
