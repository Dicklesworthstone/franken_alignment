# Bounded exact witness refinement

Source addition: September 15, 2026. Plan sections 7.6–7.8 and 18.7; FA-060; FA-INV-021. This is reference-model functionality, not a production cache or dispatch integration.

`WitnessJudgment::begin_refinement` creates an allocation-free validation cursor over immutable borrowed judgment, snapshot and product-frontier inputs. `advance(RefinementBudget)` reports `StillValid`, `Invalidated` with the original dependency index, `NeedsRefinement`, or `Refused`. The eager `reuse_at` compares everything at once and supplies the differential oracle.

The budget independently caps logical steps and value bytes compared. Work is charged before operations. A step is one basis check, witness dispatch, frontier check, point lookup, range advance, or comparison chunk; it is not a hardware-instruction or wall-time bound. Range iterators survive pauses. Byte comparisons can advance one byte at a time, so a small budget need not restart an entire large-value comparison. `NeedsRefinement` names two budgets. `minimum` is what the NEXT atomic step needs. `bound` is the most that finishing can still cost: a next call that may spend it ends the check, and a judgment that is still valid needs all of it. So whoever pays can decide at every pause whether to go on or to judge again. Working out the bound adds up at most 320 lengths and reads no value; it is not charged.

Per-call and cumulative work remain available on budget exhaustion, incomplete frontiers, stale snapshots, and arithmetic refusal. Terminal observations are idempotent for the same borrowed inputs. No partial result can be converted to a permit. Immutably borrowing the whole input set prevents a paused cursor from resuming on a changed snapshot; the compile-fail example exercises that boundary.

Exact positive witnesses do not acquire a spurious negative-closure requirement. Absence and complete-range witnesses retain the original authenticated-prefix and exact closing-marker checks. A completed prefix is not a completed range: the cursor advances once beyond the last expected member to catch suffix phantoms. Domain, projection, semantic-epoch, revision and control-cut checks retain the eager validator's order.

The source includes nine unit tests: mixed witness mutation differentials under three budgets; zero/byte exhaustion; a last-byte change in an 8 KiB value; paused range suffix checks; incomplete/summary closure cost retention; exact maximum-key reads; stale/basis priorities; empty values/ranges; and checked-work overflow. A compile-fail doctest covers mutation while a session remains live.

A summary of what has changed may tell the check what to skip. It may report too much, never too little. Only the [change index](WITNESS_CHANGE_INDEX.md) can install one, because it has compared every pair of snapshots itself. A test takes its place with three summaries: an exact one, one with so few bits that untouched keys seem changed, and one that misses the change. The first two give the answers of the full scan for every change of every key. The third confirms a judgment that no longer holds each time, and the comparison with the full scan shows it each time.

## Values outside the judgments

A judgment copies every value it rests on. `spill` moves values longer than 32 bytes into `WitnessChunks`, a bounded store that many judgments can share. There each value is kept once, under the SHA-256 of its bytes, and never changes. What stays in the judgment says which keys there were, in which version, how long each value was, and which chunk holds it.

- **Most changes are seen without a chunk:** a key that is gone or new, another version, another length, another meaning of the data. Only equal versions and lengths need the bytes.
- **A missing chunk is a refusal, never a yes.** So is a damaged one: `load` takes back only the bytes the chunk was made from. That matters most when the value has changed and the chunk that comes back holds the new one, since the comparison alone would then confirm the old judgment.
- **A full store loses nothing.** What does not fit stays in the judgment.

The store does no file work. Whoever wants the chunks on a disk writes what `iter` gives and hands it back to `load`. It only grows; to make room, begin a new one. A check of a final publication takes no chunks yet and refuses a judgment whose values are outside.

## What it saves, and what it costs

`tests/witness_refinement_costs.rs` compares it with judging everything again. 256 values of 1 KiB are judged and one of them changes. *Read* counts value bytes, also those of judging again; *kept* is what is retained for the check, with 32 bytes for each value that a judgment has outside.

| 64 judgments, each on 64 values, overlapping | Read | Runs of a judge | Kept |
|---|---:|---:|---:|
| Judge everything again | 4,096 KiB | 64 | 0 |
| Compare what each judgment rests on | 4,747 KiB | 21 | 4,096 KiB |
| Find the changed values first (index), then compare | 2,250 KiB | 21 | 4,096 KiB |
| The same index right after a restart | 4,747 KiB | 21 | 4,096 KiB |
| Compare, but at most half of a judgment | 5,968 KiB | 64 | 4,096 KiB |
| Index, with the values kept once and outside | 2,250 KiB | 21 | 381 KiB |

Only to find out which judgments rest on a changed value, no value is read at all. For the same 64 judgments and one changed value:

| Ask who rests on it | Looked at | Records |
|---|---:|---:|
| `PrefixV1` | 12,272 bytes | 178 |
| `SubtreeV2` | 12,904 bytes | 206 |

After a restart that index is built again from the kept judgments. Each registration writes it anew, here 2,080 dependencies for 64 judgments.

- **It saves judges, not reading.** Comparing reads about as much as judging again. 64 judgments on four separate values each need 256 KiB either way, but one run of a judge instead of 64.
- **The index pays off when judgments share values.** It reads the whole snapshot once for every change. For a single judgment on 4 KiB that is 255 KiB.
- **A limit below the size of a judgment is wasted.** An untouched judgment can never finish within it, so it is judged again after the limit is spent. That is the price of never taking an unfinished check for a valid one.
- **Memory grows with the judgments, not with the data,** as long as each keeps its own copy of what it rests on: here 16 times the snapshot. Kept outside, the 253 different values are there once, and the judgments hold 128 KiB of identities.
- **That is paid for with hashing.** Each of the 4,096 values is hashed once when it is moved out. To read the store back, its 253 KiB are hashed again.

These are logical bytes. Time, resident memory and allocator overhead are not measured, and a run of a judge is counted as one, whatever the model behind it costs.

## Verification and remaining boundary

The nine unit tests, the doctest and the cost test above pass in the official check at `48e318b0`. A production reuse or publication integration is not part of it, and caller-provided adapter-domain assertions remain assumptions; this module adds no authentication claim.
