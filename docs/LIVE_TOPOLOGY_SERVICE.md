# Topology-supervised live actor creation

`supervise_publication serve-create` can now select the existing
`fa.mediated-create/1` or `fa.mediated-create/2` topology profile:

```sh
RCH_REQUIRE_REMOTE=1 rch exec -- cargo run --locked -p fa-reference --example supervise_publication -- \
  serve-create CONFIG.json ACTOR.json REVIEWER.json --topology-profile TOPOLOGY.json
```

The selected path reuses the native bounded topology/inventory loader, reserved
mediated bootstrap and original `FileSupervisedDriver`. The first canonical
image contains the publication guard, policy-source guard, terminal recovery
reserve and uncertified graph. Before actor intake, the same source custodian is
installed in the driver, a real native source refresh must produce a verified
cut, and a later time observation is committed so a slow topology read cannot
freeze an earlier time boundary.

The normal socket peer checks, fresh policy capture, helper processes, separate
human approval, two-key dispatch, publication, reconciliation, stop/drain, reply
grace and child cleanup remain unchanged. First publication still executes the
driver's mandatory final topology refresh after evidence capture and before the
final publication clock. If that check fails, nothing is released: the service records
the endpoint's receipt, stops, and ends with an error that names the refusal. The actor
learns only that its request was not executed.

Version 2 creation profiles retain their existing `retain_checkpoint` path.
The live service attempts that checkpoint from the actual driver-owned source
after execution, stop/drain and reply-grace processing, including acknowledged
failure. Native validation must establish the exact healthy owner/source cut;
a refusal preserves its actual unavailable state and spent work. Capture does
not reread source files, refresh topology, observe time or resend an effect.
The original work error remains and an independent export error is appended.
Helper cleanup runs afterward
and can still make the command fail. The retained checkpoint acknowledges
source/history custody; it does not attest that all direct children were reaped.
Successful retention preserves real spent checks, operation floor, source
expectation and exact history. Export failure does not undo acknowledged work
and does not trigger an effect retry.

The existing checked form is described in
[live topology and publication witnesses](LIVE_CHECKED_TOPOLOGY_SERVICE.md).
On Linux, both create forms also accept `--tower-generation GENERATION` to use
the common Tower request schema, with an optional separate `--operator-profile`.
The [Tower composition](TOWER_PEER.md#preserve-topology-enforcement-through-tower-admission)
uses this same native bootstrap, source custodian and final publication refresh.
It accepts the option pairs in any order after all positional files. Operator
read custody does not replace topology certification, and its socket cannot
alias a retained checkpoint destination.

Single-request Tower creation also accepts an explicit `--precheck-profile`
alongside the topology profile. The [combined
workflow](TOWER_PEER.md#check-exact-policy-before-a-tower-proposal) exposes the
original uncached, cached or full-policy disclosure only after initial topology
certification. Precheck queries spend their shared disclosure allowance but do
not acquire an effect key or refresh topology. Fresh actual submission, separate
helper/human review, both publication keys and the mandatory final topology cut
remain required. Checked creation uses the existing simple witness profile.
The retained checkpoint and precheck socket must have distinct canonical paths.

Topology-supervised reopening uses the explicit
[guarded Tower recovery path](LIVE_TOWER_RECOVERY.md): select a Tower generation,
`--guarded` history/floors and a `fa.mediated-submit/2` topology profile in either
open mode. It consumes the independently retained source/history checkpoint and
preserves cumulative work through the original recovery and source rebind.
A single genuinely new request in either plain or simple-witness checked guarded
recovery may also select `--precheck-profile`. The existing v1 uncached exact,
v2 cached exact and v3 full-policy profiles retain their original disclosure and
finite work limits. Supply `expected_policy_epoch` for the resulting owner after
recovery fencing and source rebind; the service never rewrites that expectation.
Disclosure starts only after initial topology certification and a fresh timed
policy-source capture. Actual submission still requires fresh evidence,
independent helper/human review and the final topology/witness gates.

A recorded request with precheck selected is rejected before live source loading
or rebind, with selected retention attempted from the exact post-Fence custody.
The original independent Stop listener remains available throughout replay,
source acquisition and live precheck intake. Precheck endpoints must also be
distinct from recovery archives, other endpoints and source inputs, and outside
the authority store, including canonical aliases.

Ordinary unguarded open remains outside this topology composition. Explicit
Tower schedules retain their existing cumulative source contract. Ordinary
Tower creation schedules can additionally select independent per-request
disclosures with `--precheck-schedule PRECHECK_SCHEDULE`; see
[scheduled actor prechecks](SCHEDULED_ACTOR_PRECHECK.md). Their complete manifest
and future endpoint/checkpoint collisions are checked before startup, and each
actual publication still needs fresh evidence and the final topology cut.
The schedule option excludes recovery, governed services and the single
`--precheck-profile` option. Guarded single-new-request recovery retains its
`--precheck-profile` support described above. Creation continues to refuse
credibility activation; guarded reopening applies the original option only to
new work. No continuous watcher, OS-containment proof, new authority, journal
format, effect adapter or executor is added. The recovered-precheck sources and
regressions have been reviewed and syntax-checked; runtime qualification remains
pending because the required RCH runner is unavailable.
