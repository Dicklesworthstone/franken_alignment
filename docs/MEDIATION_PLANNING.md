# Minimum-cost mediation placement

`AuthorityGraph::plan_minimum_cut` supplies the missing selection step before the
existing independent cut checker. It supports the bounded reference portions of
FA-072/073/074 and plan 15.6-15.9; it does not qualify those full packets.

The operator supplies one explicit positive integer cost for every registered
enforcer. All actor nodes are roots and all sink nodes must be covered. Only
registered enforcers can be selected; processes, credentials, unregistered
Enforcer-shaped nodes and individual channels are not removable substitutes.

The planner constructs a sparse vertex-split residual graph and uses augmenting
paths, including reverse residual arcs, to find a minimum-cost candidate. The
uncuttable capacity is checked `sum(costs) + 1`, not a saturating sentinel. Every
parallel, reverse and self-loop channel is represented separately. Ordering is
deterministic by canonical graph IDs, without a lexicographic tie-breaking claim.
No dense vertex-by-vertex capacity matrix is allocated.

The only capacity in this graph is the price of a gate. A channel has none of its own,
because nothing can be put into a channel: it always counts as uncuttable. So there is no
channel capacity that could be unknown, and a gate without a price is refused.

The complete residual layout is bounded before allocation; graph and residual
searches and augmenting arc work share an explicit ceiling. Exhaustion returns no
candidate. Reported counts are not latency or a production SLO.

The ceiling is 8,388,608 visits of an edge or arc. Nobody has shown that every admitted
graph has a plan within it. One of the hardest graphs that we could build sends its flow
through the same 32 gates sixteen times, by turns in both directions. With 172 nodes, 64 gates and
all 4,096 edges it needs 4.6 million visits. The former ceiling of 4,194,304 refused it,
although the graph is admitted.

## Memory

A plan needs the declared edges ordered by the node where they begin (the projection)
and its working memory: the prices, a mark for every node, the two lists of a search and
the residual graph. Each is a flat list that gets its final length at once, so the
numbers of nodes, edges, actors, sinks and gates say how many bytes the plan will hold.
For *V* nodes, *E* edges, *T* actors and sinks and *G* gates that is

- projection: 4 (*V* + 2) + 8 *E*
- working memory: 8 (2 *V* + 2) + *V* + 8 *G* + 4 (2 *V* + 4) + 32 (*V* + *E* + *T*)

`CutPlanningLimits::memory_bytes` limits the sum. A plan that needs more is refused before
the projection is made. `CutPlanningWork` reports `projection_bytes` and `working_bytes`.
The declared graph, which is shared, and the answer are not counted, nor is what an
allocator adds to each list. The largest admitted graph needs less than 200 KB. A full
table of capacities between all vertices would need 4.2 MB there, and 640 GB for a graph
of 100,000 nodes.

`planning/tests/against_dense.rs` compares the gates with those of the solver in
[`perimeter::coverage::synthesis`](PERIMETER_COVERAGE.md), which does keep such a table and
stays for that purpose: 3,000 random graphs directly, and lines, lanes, walls and bundles
of parallel channels with up to 100,000 nodes or edges after a reduction to the ways
between their gates. It checks that the lists have the length that was counted, and that
one byte less is a refusal. `AuthorityGraph::new` still admits 256 nodes and 4,096 edges;
the larger graphs exist only in this test.

A result is either a **plain editable CutProposal**, an actual path avoiding all
registered enforcers, or a list of originally unreachable sinks. Disconnection is
not credited as successful mediation. Missing, stale or incompletely represented
inventory refuses. The original independent fixed-point checker must still turn
a candidate into a VerifiedCut; the optimizer cannot mint one or any effect key.
The checker verifies coverage, not the cost objective or actual OS containment.
Inventory completeness, provenance and functioning enforcers remain assumptions.

## Durable supervisor integration

`FileMediationObserver::plan_and_certify` checks its owner, journal revision and
authority epoch before planning the currently available graph. It passes only an
untrusted partition to the original durable `certify` path. The native checker
has its own budget; inspect the returned `checked` result, not merely whether a
candidate exists. The journal retains the original graph/gates/partition/check
inputs in the unchanged format. Replay independently checks coverage; it does
not re-run the optimizer or turn advisory costs into an optimality certificate.

`update_and_plan` commits a topology update **before** planning. The original
update clears old cuts, advances the revocation floor, withdraws old human keys
and cancels only undispatched work. The subsequent solve/check is a separate
ordered local cut. A solver error, missing inventory, bypass or failed certificate
write cannot retain the old permissive topology. `TopologyPlanningReceipt` keeps
the acknowledged topology receipt separate from the fallible certification.
An exact retry does not repeat its fence; an older operation cannot plan against
a newer graph, and a withdrawn graph cannot be reinstated by optimization.

A bad advisory cost vector on an unchanged immutable graph does not invalidate
its earlier independently checked cut. That is not a topology observation. Use
the update path for actual changed or lost topology evidence. Already dispatched
liability and its original cut remain historical; any later nonexecution refund
still requires the original endpoint's accepted receipt. Storage errors expose
no candidate certificate and quarantine the owner until exclusive recovery.

For guarded recovery, retain the independent requirements for the existing
`open_mediated_guarded` entry point. It returns a fresh topology-observer role for
separate custody only after the original recovery fence, with coverage withdrawn.
That observer may use `update_and_plan` with a newer graph AND inventory generation;
replanning the historical withdrawn graph cannot restore its eligibility.

These are supervisor methods, not actor commands or a new authority ledger. No
additional dependencies, journal tags, effect permits or weakened gates are added.

## Verification status

The planner's tests and a compile-fail example cover serial
and joint cuts, multiple roots/sinks, parallel/reverse/self-loop edges, a flow
requiring reversal of an earlier choice, original-edge bypass witnesses,
incomplete inventory, integer overflow and exact/one-over resource bounds.
The maximum-size positive control retains 256 nodes, 4,096 distinct edge records
and 64 registered enforcers, then verifies the returned cut independently.

Independent subset enumeration checks two specifically bounded families: all
1,023 nonempty five-vertex graphs whose edges follow one fixed topological order
under three cost vectors (3,069 cases), and all 4,095 nonempty loop-free directed
graphs on four fixed vertices under three vectors (12,285 cases). The latter
includes cycles, with one actor, two registered enforcers and one sink. These are
finite oracle comparisons, not exhaustive arbitrary-size graph verification.
Every returned candidate is also submitted to the original independent checker.

Ten durable integration tests use the existing real-file owner and original
two-key review, dispatch, publication and receipt operations. They cover an
allowed publication with the selected cut, fresh work after topology change,
post-dispatch bypass sealing without an early refund, both work ceilings, stale
roles and retries, coverage loss, recovery, and all five deterministic storage
barriers for both certification and topology publication. Injected barriers are
not hardware power-loss tests.

`tests/mediation_planning_costs.rs` plans the largest graphs, each in a process of its own,
so that the first plan is a cold one. It checks the visits and the memory that the process
needed at its peak, and what one visit or one byte less does. With `--nocapture` it prints
one `fa.cut-planning-cost/1` line for each. The graphs of 100,000 nodes are beyond the public
limits. Their lists are counted in the process that the other unit tests share.

No production activation or speedup claim follows from these tests.
