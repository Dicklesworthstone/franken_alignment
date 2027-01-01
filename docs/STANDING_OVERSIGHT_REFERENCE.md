# Atomic standing oversight at closed boundaries

The bounded standing-oversight reference in
`crates/fa-reference/src/standing_oversight.rs` is the code for the packets
FA-076–080 (plan §§7.9, 14.9, 15.8 and 22.2), which are still open. It answers
questions about facts that a caller states in a file. No feed from a running
system is connected to it. Its consumers are the four registered reference
queries: ungated two-hop sink reachability, unreviewed artifact dependencies,
invalidated held proposals and shared helper failure cohorts. A finding is an
observation with support; it cannot supply an execution permit or change policy.

## One complete boundary per update

`apply_delta_and_close_frontier` accepts exactly the next sequence, starting at
one. An empty completed batch still advances one boundary. Replaying the current
sequence, skipping a sequence or supplying an unclosed boundary refuses before
any retained state changes. A large requested sequence cannot create an implicit
loop that manufactures all intervening frontiers.

The `frontier_closed` and `negative_domain_closed` inputs are declarations by the
reference caller. They are not authenticated journal-closure proofs. Queries
that infer an absent gate or absent review still require the negative domain to
be explicitly closed.

All candidate facts, exact tuple indexes, cached findings, product frontiers and
the closed sequence commit together only after the independent batch comparison
succeeds. A late oracle error, including support-width exhaustion, preserves the
complete previous engine. A refused candidate can therefore be corrected and
submitted at the same next sequence without retaining rejected facts or indexes.

## Exact facts and supports

A stable fact ID cannot silently acquire a different `BaseFactKind`. Retraction
must name the complete existing fact, including its original semantic fields.
To replace a fact, retract the exact old tuple to zero and then insert the new
tuple. Independent support remains active until its own exact retraction.

Publicly constructed snapshots are checked at the batch boundary: no more than
512 facts, map keys equal to their contained fact IDs, and strictly positive
retained multiplicities. The oracle also checks its antichain-width option when
the snapshot is empty. An invalid snapshot cannot become an apparently complete
empty result by filtering malformed records out of the relation.

`SupportPath` fields are public reference inputs, so antichain updates recheck
the nonempty positive support and the 16-atom limits. Width failure preserves the
original weight map, visible paths and precision. A rejected support cannot
reappear after another support is subsequently retracted.

`SupportAntichain` states these rules for one finding and keeps at most 512
supports, with those that a more general one makes redundant. The engine does not
store such values. It joins the supports of a finding anew and keeps only as many
as the configured width. `standing_oversight_incremental.rs` therefore holds every
result against the algebra, which hears only the changed supports, in any order.

Facts can come from an authority graph (`action::consequence::mediation`): each
edge is an `AuthorityEdge`, and each edge into an enforcer is a `QualifiedGate`
too. `standing_oversight_algebra.rs` does this for 600 changing graphs. The
findings and the named routes agree there with the separate checker of the cuts.
No command makes this translation yet.

Semantic-generation advancement stages the new generation and support rebuild
together. A failed rebuild retains the original generation and rebuild count;
an unchanged generation is an idempotent observation rather than a new rebuild.

## Evidence basis across semantic changes

The enclosing `Knowledge` basis names the same model, codec, monitor and policy
epochs as its receipt. Construction rejects a basis that disagrees with the
initial semantic vector. A semantic rebuild updates those four identity fields
and expires prior `Declared` completeness and semantic-validity predicates,
retaining each declaration's original scope and generation. A calibration-only
change also expires those predicates. `Gapped`, `Unsupported` and already
`Expired` states remain unchanged. Origin and replay-availability evidence are
independent predicates and retain their original values.

A rebuild does not change the subject, question, profile, tokenizer, claim class
or authority control sequence. In particular, a source cut numbered two does
not turn an independently supplied control sequence of 400 into two. Receipt
frontier fields carry evidence progress; the basis carries its separately
selected authority context.

`apply_delta_and_close_frontier_with_basis` accepts an explicitly supplied
current basis alongside a closed cut. It requires the same subject, question,
profile, tokenizer and claim class, exact vector-backed epochs, and a
nondecreasing authority control sequence. It preserves all four supplied proof
states without authenticating or strengthening them. The optional semantic
rebuild, refreshed basis, exact deltas and oracle comparison form one candidate
transaction. A refusal retains the prior basis, generations, supports and next
source position; a corrected call can retry that same cut.

The declared-history command uses this explicit API for each input cut. Its
basis remains caller-declared with unsupported origin authentication and control
sequence zero; it does not manufacture an authority clock from file order. Nine
additional public regression tests in `standing_oversight_basis.rs` cover
independent clocks, all five generation changes, proof degradation and explicit
refresh, changed identities, epoch mismatches, rollback and atomic support
replacement.

Named-route observations likewise retain an independent control cut, initially
zero. `observe_cut_at_control_seq` explicitly selects a nondecreasing authority
context; `observe_cut` keeps the last selected one. Rejected topology deltas do
not advance either clock. The long-route regression now checks its separate
source sequence and zero default control cut; a new public regression supplies
distinct control cuts and checks both successful updates and atomic refusals.

## Indexed maintenance at the final cut

Exact tuple indexes select finding keys affected by each delta before and after
its admission. Each selected key is rebuilt once from the final closed batch;
unaffected findings remain cached. Weighted joins include changes to both inputs,
and fact-ID replacement routes both the withdrawn tuple and its replacement.
Gate and review indexes retain every active identity and multiplicity, so only
the last exact blocker withdrawal exposes an absent-gate or absent-review
finding. Wrapping negative-guard display IDs are not used as index keys.

Support width is checked against the final batch. Coarsening retains the complete
underlying facts, allowing omitted alternatives to reappear after retraction.
Spill uses the independent full batch evaluator. Existing coarsened or spilled
findings retain their precision state across unrelated and empty batches, and
return to exact bounded support when their remaining paths fit.

`affected_findings` counts selected keys, including withdrawn findings.
`incremental_work_units` counts deltas, indexed neighbor/contribution visits and
selected-key refreshes; `batch_work_units` separately counts complete oracle and
spill tuple visits. Atomic candidate cloning and the independent full oracle
still process whole retained state. These counters do not establish sublinear
total update cost. `retained_state_bytes` estimates current fact, index and finding
payloads; it excludes allocator overhead, frontier storage and temporary copies,
and is not an RSS measurement. Empty index buckets are removed after withdrawal.

## Wide joins under conservative coarsening

The 512-fact input limit can produce more than 512 independent paths for one
finding. For example, 128 held-dependency facts joined with 128 invalidations
of the same key produce 16,384 paths. In conservative mode, the receipt keeps
the first configured number of paths in canonical order, the checked weight of
all matching paths and the number of distinct positive atoms across the join.
Each registered query produces a unique singleton or pair of fact IDs per path
within a finding. This lets the engine maintain the ordered prefix as it visits
the join without storing each pair or recomputing a general support antichain.

The independent batch scan checks every contribution against the reported
prefix. It verifies canonical membership, the weight sum and the distinct atom
count, including contributions omitted from display. Temporary audit state for
a finding scales with the configured width and at most 512 distinct input
atoms. Full join enumeration can still take quadratic time in the fact count.
Retractions recompute affected findings from the final relation and can restore
exact support. Exact-mode and spill limits still apply to complete path lists.

## Replay a declared history

Run the documented dependency history from the repository root:

```sh
cargo run --locked -p fa-reference --example standing_oversight -- examples/standing_oversight_dependency.json
```

The command reads one regular UTF-8 JSON file and writes one JSON object per
line. The example starts with two independent dependency facts. Width one
coarsens their five units of support. Retracting the first fact exposes the
other one at its exact weight of three. Advancing the policy generation
revalidates it. A review withdraws the finding; retracting that review raises
it again.

A `fa.standing-replay/1` document declares one projection (`source`, `branch`,
`projection`, `source_epoch`), one query, a width from 1 to 512, an overflow
mode (`refuse`, `spill` or `coarsen`) and a nonempty `cuts` array. Every cut
has its own contiguous `sequence`, `closed`, `negative_domain_closed`, five
semantic `generations` and ordered signed `deltas`. The example supplies every
field. Each delta includes a stable unsigned `id`, signed integer `weight`
and exactly the semantic fields for its `kind`.

| Query | Facts and their semantic fields |
| --- | --- |
| `ungated_sink` | `edge` and `gate` each carry `from`, `to` |
| `unreviewed_dependency` | `dependency` and `review` each carry `artifact`, `dependency` |
| `invalidated_proposal` | `held` carries `proposal`, `key`. `held_revision` also carries `observed_revision`. `invalidated` carries `key`, `revision` |
| `cohort_failure` | `helper_failure` carries `cohort`, `helper`, `failure`. The original `cohort_failure` fact carries `cohort`, `failure`. |

Two observations raise a shared-failure finding when they name different helpers
in the same cohort and report the same failure. Each unordered pair of source
fact IDs supplies one proof, weighted by the product of its multiplicities.
Repeated observations of one helper alone supply no pair. Withdrawing one
observation removes precisely the proofs that used it. Existing cohort-level
assertions still supply their original singleton proofs. Both forms can coexist
under the same finding key. Source identity and cohort membership are declared
by the replay input.

For a revision-bearing read, a change supports the invalidation finding only
when it names the same key and has a strictly greater revision. Comparison is
by the key's declared monotonically ordered revision domain, independently of
fact arrival order. Earlier changes and a change already included in the read
contribute neither support nor weight. Replacing the exact witness can retire a
finding while older change records remain in history. An unversioned `held`
fact preserves the original conservative join against every change to that key.

A profile row identifies the declared source and query. A cut row records the
generation vector, precision counts, work counters, estimated state bytes and
active finding count even for empty cuts. Finding rows record raises, visible
support or weight revisions, revalidations across generations and withdrawals.
A withdrawal identifies its preceding evidence sequence. Coarsened rows expose
the retained prefix, total weight and distinct positive-atom count. An
unchanged visible summary does not compare omitted path membership. Negative
guard display IDs retain their documented wrapping representation. The full
typed input facts determine which gate or review blocked the finding.

Replay starts from an empty relation and checks each cut with the independent
batch evaluator. Closure is caller-declared. The report observes only this
supplied history and carries no effect authority. Resource limits are 2 MiB
of input, 128 cuts, 256 deltas per cut, 4,096 total deltas, the engine's
512-fact snapshot bound and 4 MiB of output. The command stages the report
through the final check. A bad late cut or a report exceeding the limit exits
with status 2 without emitting any rows.

## Verification boundary

The public tests in `standing_oversight_boundaries.rs` cover exact identity,
canonical replacement, replay/gap refusal, malformed public snapshots, atomic
support-width failure and late-oracle rollback. The 46-fact fanout case reaches
529 support paths and checks that an exact spill still refuses at its 512-path limit.

A separate 256-fact case checks conservative rendering of 16,384 weighted
supports, overflow on an omitted contribution, atomic retry, and recovery of
the exact two remaining paths after retractions. The unit test injects
incorrect weights, prefix order, membership, width, precision and atom counts
into the independent verifier. Another unit test spoils a finding that the engine keeps
from cut to cut: the next cut is refused, unless it builds that finding anew.

The tests in `standing_oversight_incremental.rs` add weighted joins, independent
blocker multiplicities, same-ID replacement, final-batch width, idle coarsening
and spill, hidden-support recovery, exact tuple hash collisions, both graph join
directions and bounded index retention. Mixed histories compare all four queries
with the independent batch evaluator after 96 mutation cuts each and a semantic
generation rebuild.

The earlier 20 tests passed with the complete `fa-reference` crate and the standard LLVM
backend on `nightly-2026-09-08`, using frozen base `d3703cfb` plus the roster
resolution and standing-maintenance patches. The local canonical gate stopped at
`source_snapshot`: current files and digests differ from the checked-in inventory,
including pre-existing unrelated files. The full gate and remote RCH
qualification remain open. These are bounded reference semantics; they do not
establish a native authenticated event feed or production scalability.

## When the messages go wrong

`tests/standing_oversight_campaign.rs` keeps a source of facts apart from the engine. The
source changes its facts and sends the changes, cut by cut. After every accepted cut the
engine must have the findings of the batch evaluator, which reads the source. The batch
evaluator is compared with a count from the definition of each query, which multiplies
sums instead of joining facts and has to notice five wrong readings.

Between the cuts, things go wrong. After each fault the right message follows and must be
accepted.

| Fault | What must happen |
| --- | --- |
| a cut is lost, comes twice, or is not closed | refused, and nothing of it stays |
| nobody says that the facts are all there are | refused by the two queries that ask for something missing, accepted by the others |
| the sender follows another model, codec, monitor, policy or calibration | refused |
| both change their rules and a message under the old ones comes late | the engine rebuilds itself, the late message is refused |
| after a crash the engine goes on from an older copy | refused until the missing cuts have come |
| somebody still uses the result of the cut before | `require_current` refuses it and accepts the newest result. An old result under the newest number is refused if anything in it has changed since |
| a message says that it is whole, but a deletion or an addition is missing or a weight is wrong | the engine often cannot know; the comparison with the source shows it, and a new engine from all facts of the source repairs it |

`require_current` compares a receipt with what the engine has: the question, the rules, the
number of the cut, the findings and their precision. Whoever never asks is not stopped.

The engine keeps its findings in three ways, and the same faults happen to each: it refuses
what is too wide, it computes everything anew, or it shortens the finding. With two supports
as the limit, the last two happen all the time. A shortened finding must have the first two
supports in order, the weight of all supports and the number of facts behind them.

The last row is the limit of this design. The engine compares every cut with the batch
evaluator, but on its own copy of the facts. If the copy is wrong, both agree on the wrong
answer. Only a comparison with the source finds that.

With `--nocapture` the test prints one `fa.oversight-campaign/2` line for each query: how many
results were compared, how many of them were different (the test demands none), and the number
of faults made, refused, accepted and followed by a difference.

One `fa.oversight-costs/2` line for each query and size gives the time on the clock and on a
processor for following one cut, for the batch evaluator alone, for starting again from all
facts and for a rebuild under new rules. Following a cut includes the batch evaluation, so it
cannot be cheaper. One `fa.oversight-memory/1` line for each query and kind of work gives the
memory that a process of its own needed at its peak, next to the engine's own estimate.

The source is a random generator over 12 nodes, not a real feed. The faults happen among 160
facts, the costs are measured with 160 and with 512, as many as there may be.

## Observe a named source and protected sink across cuts

The same `standing_oversight` command accepts `fa.standing-route-replay/1`
for an exact reachability question. Supply five top-level fields, as in this
single-cut example.

```json
{"schema":"fa.standing-route-replay/1","projection":{"source":1,"branch":2,"projection":3,"source_epoch":4},"source":5,"sink":7,"cuts":[{"sequence":1,"closed":true,"negative_domain_closed":true,"generations":{"model":1,"codec":1,"monitor":1,"policy":1,"calibration":1},"deltas":[{"kind":"edge","id":11,"weight":1,"from":5,"to":6},{"kind":"edge","id":12,"weight":1,"from":6,"to":7}]}]}
```

The source and sink name distinct nodes in the declared graph. At every
complete cut the report gives one of three observations.

- `ungated` carries a shortest surviving path, with the exact ordered endpoint
  pair and original edge fact ID at each hop.
- `gated` carries a shortest baseline path. At least one original path exists
  and removing all gated edges disconnects the pair.
- `disconnected` means the pair has no original path even with gates ignored.

A gate applies only to its exact directed pair. Its positive multiplicity
blocks every parallel edge for that pair until the last gate is withdrawn.
Paths are selected by breadth-first search in stable fact-ID order. Cycles,
parallel reports and long paths do not require enumeration of all supports.
A reverse walk over the original cut checks the classification and shortest
distance, and the verifier checks each selected fact and gate against the
same cut. The 512-fact bound limits graph size. The existing byte, cut and
delta allowances apply. Output stages through the last cut. These observations
are conditional on the declared complete graph and gate facts.
