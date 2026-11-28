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

The implementation and test sources received independent review and passed
Rust 2024 parsing and scoped formatting with the qualified nightly formatter.
The required RCH runner is absent; compilation, runtime execution, Clippy and
the canonical gate remain pending. No production qualification or roadmap
closure is claimed.
