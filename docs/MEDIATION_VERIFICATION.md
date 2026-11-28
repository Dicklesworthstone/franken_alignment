# Read-only mediation verification on the original owner

The publication supervisor can disclose an independently checked candidate cut
over its original, currently available mediation graph. Verification is a read:
it does not install the live accepted cut, record a certification, refresh source
files, observe Time, replay history or acquire an observer role. A returned cut
cannot replace source certification, congress review or independent human
approval for publication.

This connects the existing graph/checker contracts in plan §§15.2 and 15.6 to a
finite original-owner observation interface. The complete native graph and
independent checker remain unchanged. The existing FA-072/073 checker work is
not reopened or credited again; this is additional integration toward the open
Tower surface.

## Select finite read custody

Only `FileActorSupervisor<FileOversight>` can issue the port:

```rust
let (verification, grant) =
    supervisor.mediation_verification_port(32, 8192)?;
let request = FileMediationVerificationRequest::new(
    selected_graph_generation,
    selected_inventory_generation,
    selected_authority_epoch,
    vec![selected_enforcer],
)?;
let observation = verification.verify(&request)?;
```

Keep the separately returned `FileSupervisorMediationVerificationGrant` alive
for the intended service lifetime. It is not cloneable. Port clones share its
original query allowance; reconnecting or rebuilding a facade cannot renew it.
Dropping the grant revokes every weak port. The ports retain neither the owner
nor its journal lock.

The independently selected limits are 1 through 1,024 queries and 1 through
2,097,152 checker edge visits per query. The second number is a fixed checking
ceiling, not measured total work or latency. The graph remains bounded by its
existing 256-node, 4,096-edge and 64-enforcer limits. Proposal construction uses
those original graph bounds. Only a successful verified cut exposes the
checker's actual edge visits; failed checks, bypasses and unreachable results
do not invent a measured-work counter.

Requests pin three separate coordinates: graph generation, inventory generation
and authority epoch. The first two must be nonzero; epoch zero is valid.
Enforcer IDs must be a nonempty, strictly increasing set of at most 64 nonzero
IDs. The caller cannot select a convenient subset of actor roots or sinks.
The checker covers every actor and protected sink in the original graph.

## Preserve the exact acknowledged cut

A query checks its grant, original owner, scope, storage health and issuer before
spending. It then reserves one query before fallible snapshot and checker work.
Stale pins, incomplete inventory, invalid registered gates, checker exhaustion
and later output failure cannot refund that reservation. An unavailable or
incompatibly borrowed owner never falls back to cached evidence or canonical
file replay.

One immutable owner borrow covers publication coordinates, graph capture,
untrusted cut proposal and the independent fixed-point checker. The sealed
observation retains the request, original graph, current availability and an
exact basis containing scope, acknowledged journal revision, control sequence,
authority epoch, recorded clock observation, graph generation and inventory
generation. Recorded time is historical; it does not establish source freshness.

The request deliberately does not pin every journal event. An unrelated Time
event may advance the acknowledged journal while the graph/inventory/authority
selection remains valid. The returned basis still reports the exact cut actually
checked. A changed graph, inventory or authority epoch is never silently adopted.

## Interpret the result without granting authority

The outer native `Knowledge` describes whether an original-owner observation
was obtained. A known snapshot may contain an unsuccessful verification:

| Outcome | Meaning |
|---|---|
| Verified | Conditional coverage of all declared actor-to-sink paths by the selected registered enforcers. |
| Bypass | A concrete original path, with original node and edge IDs, avoids the selected cut. |
| Unreachable | At least one declared protected sink is unreachable; this is not successful mediation. |
| Unknown source | No source is installed, current source custody was withdrawn, or inventory completeness/binding is unqualified. |
| Stale selection | The expected graph, inventory or authority tuple differs from the actual acknowledged basis. |
| Rejected check | An ID is not a registered enforcer, or the independent checker exhausted its selected ceiling. |

Revoked grants return Withheld. Missing, dropped, foreign, borrowed or faulted
original ownership returns Unknown controller availability. Exhausted query
custody returns its native capacity refusal.

Current source availability is checked before solving the graph. A withdrawn
owner may retain an older graph whose mathematical cut is still valid; that
historical fact cannot become a claim about currently available mediation.
Incomplete, stale or unrepresented inventory never produces verified coverage.

Even Verified depends on the declared graph being complete and on the registered
enforcers working as assumed. It does not authenticate inventory provenance,
establish operating-system isolation or prove enforcement outside the model.
The native snapshot is not an effect permit, live observer, human key or
replacement accepted-cut certificate.

## Select the authenticated operator capability

The existing publication Tower exposes this read through `verify`. The host
installs a separately issued original-owner port with
`PublicationTower::set_mediation_verification`; a port from another owner is
rejected. A failed replacement withdraws the previous port. Only the independently
authenticated operator audience can dispatch this verification. Actor requests
cannot select or acquire the disclosure grant.

Add this explicit selection to an otherwise complete operator profile:

```json
{
  "mediation_verification": {
    "queries": 32,
    "checker_edge_budget": 8192,
    "disclosure": "declared_graph_cut"
  }
}
```

This is a profile fragment, not a complete operator identity or transport
configuration. Omission or `null` leaves verification disabled. The selection
has exactly these three fields; queries and the checker ceiling must be positive
and within the native limits above. No request field can choose a larger ceiling.
The service retains the noncloneable grant from its original supervisor.
Reconnects, Tower facade replacement and resident request handoffs preserve the
remaining allowance instead of issuing a replacement grant.

Operator capability discovery includes `mediation_verification` and its `verify`
verb, original grant state, `remaining_queries` and `checker_edge_budget`.
Discovery does not spend a verification query or run the graph checker. The
checker budget is a configured per-query ceiling, not a cumulative remaining
counter or a measurement of actual work.

## Submit an exact Verify request

Use the existing authenticated client, with one or more explicit request files:

```sh
supervise_publication tower-operator-exchange \
  OPERATOR_PROFILE VERIFY_REQUEST.json
```

A complete `VERIFY_REQUEST.json` is:

```json
{
  "schema_version": "fa.tower_request/1",
  "operation_id": "verify-original-cut",
  "address": "fa://1/run/3@41",
  "verb": "verify",
  "arguments": {
    "kind": "mediation_cut",
    "expected": {
      "graph_generation": "1",
      "inventory_generation": "1",
      "authority_epoch": "0"
    },
    "enforcers": ["2"]
  },
  "idempotency_key": null
}
```

Replace the example identity and coordinates with the independently selected
live run, Tower registration, graph, inventory, authority epoch and registered
enforcer IDs. The address generation `41` selects the Tower registration; it is
not the graph generation, inventory generation or authority epoch. These values
are checked separately. All six root fields are required. Integer request
arguments use canonical decimal strings so full-width values survive JSON
clients; the operator profile uses numeric limits.

The client accepts at most 64 explicit request documents, subject to its original
exchange allowance. It validates the entire sequence, including the configured
tenant/run audience, before connecting. Each response must validate before it
is printed or a later request is sent. There is no automatic resend, fresh-pin
selection or continuation after a malformed response. Reissuing a read is new
work against the remaining query allowance; an idempotency label does not make
verification free.

## Read conditional evidence from the response

The response result has kind `mediation-verification` and its value uses schema
`fa.mediation-verification/1`. It retains the exact operation, query address,
registration, expected tuple and selected enforcers. The response explicitly
states the scope of its claim:

```json
{
  "disclosure": "declared_graph_cut",
  "claim_scope": "declared_graph_only",
  "effect_authority": false,
  "enforcer_certification": false
}
```

These are fields within the complete result, not a standalone response. A known
observation contains `graph`, `available`, `checker_edge_budget` and `outcome`,
plus the exact acknowledged native basis. Graph disclosure contains declared
target identity, generations, node/edge/enforcer counts and the inventory
completeness declaration. It does not export the full graph, source paths,
credentials or an observer capability. A bypass carries its original ordered
node and edge path; sorting that path would change its meaning.

The Tower envelope describes whether the requested observation was obtained.
A successful read may report `bypass` or `unreachable`; inspect the inner outcome
before interpreting coverage. Known graph evidence can also preserve an inner
`unknown` outcome. The corresponding envelope reasons distinguish unavailable
or unqualified evidence (`LowerLayerUnverified`), stale expected coordinates
(`StaleGeneration`), unregistered enforcers (`IntegrityFailure`) and exhausted
query or checker work (`BudgetExhausted`). Revoked custody remains withheld.
The read leaves global Tower authority, source frontiers, budgets, realized cost
and affordances unknown rather than inferring them from a cut.

The client validates closed fields, canonical integers, the exact request and
registration, the complete configured owner scope, graph/inventory/authority
consistency, outcome-specific structure, disclosure markers and the selected
checker ceiling. For verified cuts, reported checker visits must fit that
ceiling. It preserves ordered bypass paths and the distinction among absent,
withdrawn, incomplete, stale and unqualified sources. Changed claims or a
mismatched checker ceiling prevent output and every later request.

The authenticated transport and client checks bind the disclosed conditional
claim to the selected service and request. They do not independently reconstruct
the undisclosed graph or authenticate the truth of its declared inventory. The
original native checker supplies the mathematical cut result; the declaration
and enforcer assumptions remain explicit. Verification does not install a live
cut, consume an existing one-use admission snapshot, mutate logical Cost,
refresh a source or supply congress, human or effect authority.

## Verification boundary

Nine authored original-owner regression functions pair useful verification with
the authority boundary. An uncertified graph verifies while canonical bytes,
accepted cut and last recorded check remain unchanged, and an actual publication
proposal still fails. The original observer then certifies separately; original
congress and human approval are still required before actual dispatch/publication.

Other cases cover actual graph replacements, bypass edges, unreachable sinks,
incomplete/stale/unprojected inventory, withdrawal, independent expected
coordinates, clock-only changes, exact and one-short checker ceilings, finite
clones, revocation, one-submission snapshots, lost/reopened owners, borrow
contention and real storage failure. Five compile-fail examples separate
snapshots, grants and ports from writable authority.

Eight Tower regressions cover canonical requests, exact original evidence,
wrong-owner and actor refusals, source loss, finite work, sealed response binding
and encoding failure. Six operator-service regressions cover the closed profile,
actual original-owner reads over reconnects, separate certification and one-use
admission, source replacement, missing/revoked grants and storage failure. Eight
authenticated client regressions cover actual native outcomes, ordered bypasses,
full-width coordinates, altered claims and ceilings, refusal semantics and
stopping before output or later requests after malformed responses. The existing
complete capability regression also checks the new disclosure without spending
its grant.

The implementation and test sources received independent review. All 22 changed
Rust implementation and test files passed Rust 2024 parsing and scoped formatting
under the qualified `nightly-2026-09-08` toolchain. The required RCH runner is
absent, so compilation, runtime execution, Clippy, compile-fail execution and the
canonical gate remain pending. Authored regressions are not execution evidence.
No production qualification, bead closure or roadmap closure is claimed.
