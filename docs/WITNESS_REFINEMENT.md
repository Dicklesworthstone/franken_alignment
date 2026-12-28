# Bounded exact witness refinement

Source addition: September 15, 2026. Plan sections 7.6–7.8 and 18.7; FA-060; FA-INV-021. This is reference-model functionality, not a production cache or dispatch integration.

`WitnessJudgment::begin_refinement` creates an allocation-free validation cursor over immutable borrowed judgment, snapshot and product-frontier inputs. `advance(RefinementBudget)` reports `StillValid`, `Invalidated` with the original dependency index, `NeedsRefinement`, or `Refused`. The eager `reuse_at` algorithm is unchanged and supplies the differential oracle.

The budget independently caps logical steps and value bytes compared. Work is charged before operations. A step is one basis check, witness dispatch, frontier check, point lookup, range advance, or comparison chunk; it is not a hardware-instruction or wall-time bound. Range iterators survive pauses. Byte comparisons can advance one byte at a time, so a small budget need not restart an entire large-value comparison. The `NeedsRefinement.minimum` value describes the NEXT atomic step, not the budget to finish the judgment.

Per-call and cumulative work remain available on budget exhaustion, incomplete frontiers, stale snapshots, and arithmetic refusal. Terminal observations are idempotent for the same borrowed inputs. No partial result can be converted to a permit. Immutably borrowing the whole input set prevents a paused cursor from resuming on a changed snapshot; the compile-fail example exercises that boundary.

Exact positive witnesses do not acquire a spurious negative-closure requirement. Absence and complete-range witnesses retain the original authenticated-prefix and exact closing-marker checks. A completed prefix is not a completed range: the cursor advances once beyond the last expected member to catch suffix phantoms. Domain, projection, semantic-epoch, revision and control-cut checks retain the eager validator's order.

The source includes nine unit tests: mixed witness mutation differentials under three budgets; zero/byte exhaustion; a last-byte change in an 8 KiB value; paused range suffix checks; incomplete/summary closure cost retention; exact maximum-key reads; stale/basis priorities; empty values/ranges; and checked-work overflow. A compile-fail doctest covers mutation while a session remains live.

## What it saves, and what it costs

`tests/witness_refinement_costs.rs` compares it with judging everything again. 256 values of 1 KiB are judged and one of them changes. *Read* counts value bytes, also those of judging again; *kept* is what the judgments retain for the check.

| 64 judgments, each on 64 values, overlapping | Read | Runs of a judge | Kept |
|---|---:|---:|---:|
| Judge everything again | 4,096 KiB | 64 | 0 |
| Compare what each judgment rests on | 4,747 KiB | 21 | 4,096 KiB |
| Find the changed values first (index), then compare | 2,250 KiB | 21 | 4,096 KiB |
| The same index right after a restart | 4,747 KiB | 21 | 4,096 KiB |
| Compare, but at most half of a judgment | 5,968 KiB | 64 | 4,096 KiB |

- **It saves judges, not reading.** Comparing reads about as much as judging again. 64 judgments on four separate values each need 256 KiB either way, but one run of a judge instead of 64.
- **The index pays off when judgments share values.** It reads the whole snapshot once for every change. For a single judgment on 4 KiB that is 255 KiB.
- **A limit below the size of a judgment is wasted.** An untouched judgment can never finish within it, so it is judged again after the limit is spent. That is the price of never taking an unfinished check for a valid one.
- **Memory grows with the judgments, not with the data.** Each keeps its own copy of what it rests on: here 16 times the snapshot.

These are logical bytes. Time, resident memory and allocator overhead are not measured, and a run of a judge is counted as one, whatever the model behind it costs.

## Verification and remaining boundary

The nine unit tests and the doctest have passed on Linux since; the cost test above has not run yet. FA-060 stays open until the official check has passed in full at one revision. A production reuse or publication integration is not part of it, and caller-provided adapter-domain assertions remain assumptions; this module adds no authentication claim.
