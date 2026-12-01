# Durable full-input congress replay

`FileOversight::review_anchor(round)` exposes the original immutable session basis for independent retention before votes. `review_replay(round)` exports one explicitly selected completed round from the last acknowledged journal without touching its live owner. `read_review_replay(directory, profile, round)` reads a canonical image without acquiring the writer lock, appending a recovery fence, cleaning staging files, invoking providers or refreshing clocks. Both return `persistent::observed::replay::FileReviewReplay`.

The export reconstructs the pre-vote anchor, exact ObservedDecisionArchive and the ORIGINAL broker's application result. The exact inputs and policy snapshot supplied at completion are retained separately from the reviewed inputs, so a replayable Continue that was refused as stale is not rewritten as an applied approval. It includes the state immediately after completion and the state at the end of the selected image, keeping a review's meaning separate from later policy updates, cancellation, publication and reconciliation. Missing rounds return Missing; rounds without a committed completion return Incomplete rather than a fabricated vote.

The file reader validates the entire bounded canonical image, including its suffix and independent bootstrap profile, before extracting a prefix. The original Machine replays only in memory, and the original OversightBroker still owns policy, consequence, source checks and accounting. Selected round extraction retains all preceding cross-round/control events; it does not selectively replay just that round's votes. No alternate ledger, event format or decoder is introduced. The ordinary current owner rejects export after a storage fault; separate read-only inspection may expose whichever canonical image actually became visible, never a recovered live key.

An archive reconstructed from the same journal as its anchor establishes internal consistency, not independent provenance. Retain the live pre-vote anchor separately and use ObservedDecisionArchive::verify or verify_receipt against it. No signature, clock authenticity, complete machine inventory or anti-rollback claim follows. The enclosing journal snapshot is a historical original-model outcome, not an independently authenticated external receipt. Export contains supervisor-only input and policy evidence, not an actor-wire projection or automatically redacted interchange.

Eight public integration tests cover review-to-two-key-publication linkage, unchanged live keys and bytes, read-only inspection beside a locked owner with staged data, committed stale application, unfinished rounds, whole-process reopen, later policy changes, wrong profiles/foreign anchors/corrupt suffixes, and missing votes through actual Unix helper sockets. Two unit regressions cover every existing replacement fault barrier and a syntactically valid but semantically invalid suffix. One compile-fail doctest rejects export-to-FilePermit conversion. They are source tests, not passing execution evidence.

Work is bounded by the existing journal, snapshot, transcript and whole-input caps. File inspection uses a full semantic replay and selected-prefix reconstruction, not a constant-time indexed query. No allocation or latency measurement is claimed. This serves plan §§7.3, 9.2, 11.1 and 16.4 / the G2 decision-replay path. Portable authenticated receipt interchange and production qualification remain separate obligations.

Rust compilation, rustfmt, Clippy, unit/integration tests and doctests remain unexecuted because RCH is unavailable in the editing environment. No Beads, qualified test counts, shared integration-owned status documents or production gate states were promoted.

## Native learned-sidecar review records

Ordinary Finish and the original learned-sidecar Finish share the same extraction
and effect-attribution path. The native `Applied` transition supplies the actual
archive and application result; the exporter does not manufacture a receipt from
its reviewed decision. Both in-memory export and file cursors retain the original
application inputs, completion snapshot, whole-suffix checks and no-authority
boundary.

A selected native `Refined` completion returns `Incomplete`: its Congress completed
without attempting policy application, which the current application result type
cannot express. Earlier refinements remain part of full replay before a later
applied review. No failed application is fabricated for an unattempted one.

## Compare thresholds on a completed review

A caller that retained an independent pre-vote `ObservedReviewAnchor` can use
the existing read-only journal export to compare two threshold tables. The
comparison includes the original full helper views and accepted phase times.

```rust
let replay = FileOversight::read_review_replay(directory, &profile, round)?;
let (historical, candidate_decision) = replay.archive()
    .replay_congress_thresholds(&retained_anchor, &candidate)?;
let original_application = replay.application();
```

Use `historical.decision()` and `candidate_decision` for the paired comparison.
Inspect `original_application` separately to determine what the controller
actually applied. A review that reached Continue and then failed its application
check still records that historical refusal under every candidate. The same
comparison method accepts an observed archive from a live original review.
