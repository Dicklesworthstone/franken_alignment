# Cooperative learned-stream reset

This scoped FA-108 implementation makes both stages of the existing paired
learned-stream reset available through bounded historical replay. It preserves
the original stream checkpoint, containment policy, incident escalation,
numerical restart audit and canonical journal format. The native reset remains
a two-stage operation: acknowledge its intent, then acknowledge completion.

## Prepare and acknowledge the intent

`FileOversight::prepare_learned_stream_reset_intent` accepts the original
owner-bound checkpoint and immutable reset instruction, including the explicit
first incident control sequence. It fixes the journal cut, authority epoch,
numerical actor revision and position. Construction checks the original
admission rules and available ordinary journal slots; it does not replay the
history or perform the numerical restart audit.

The returned `FileLearnedStreamResetIntentPreparation` exposes the existing
preparation cursor. `advance` verifies at most the selected number of original
journal transitions. A stale cursor, invalid quantum, foreign owner, invalid
history or unwind latches failure instead of restarting replay. `catch_up`
explicitly adopts an appended tail only while the same original intent,
checkpoint, authority and numerical predecessor remain admissible.

`finish` requires the ready cursor at the exact acknowledged owner cut. It
uses that verified candidate to acknowledge the original Begin witness through
the existing persistence boundary. It does not replay history a second time.
Until acknowledgment, no pending reset is returned to the caller. Dropping an
unfinished task leaves the original owner and its accounting intact.

## Prepare and acknowledge completion

`FileOversight::prepare_learned_stream_reset_completion` prepares only the
already acknowledged, still-valid stream reset intent. It reuses
`FileLearnedResetPreparation` and the original event replayer. The selected
intent kind and incident frontier cannot be replaced while adopting a tail.

The ready task's `finish` shares the original stream finalizer with
`complete_learned_stream_reset`. The original poison-before-audit boundary,
restart audit, stream-frontier witness, incident counter and persistence
acknowledgment apply unchanged. A synchronous completion is still supported;
the cooperative route does not add a second reset implementation.

An outer failure returns no acknowledged completion. An inner native refusal
is an acknowledged refusal; it is not successful restoration. A repeated exact
completed-operation lookup returns its historical result without another reset,
incident or charge. Interrupting or dropping a completion preparation preserves
the existing pending-reset barrier and its guarded recovery requirements.

## Authority and resource boundaries

The checkpoint and task remain tied to the original owner. Stop, fencing,
policy/control changes, numerical advancement and invalid source custody
cannot be silently rebased away. Every later effect still requires fresh
evidence and the independent congress and human publication keys. Dispatched
or published liabilities, spent work and revocation do not rewind with the
learned stream.

Historical work is divided into event quanta. The final numerical audit,
encoding, acknowledgment and each individual event remain synchronous. A
quantum is not a wall-clock interruption or memory guarantee. Audit and cache
limits come from the existing explicit restart budget. Ordinary journal
capacity funds the reset; terminal-only reserve does not become reset capacity.

This native preparation API does not install a Tower route, pause a running
generation, supply incident provenance or grant a remote caller reset authority.
Those require a separately held finite supervisor capability and an explicit
live scheduling contract.

## Regression coverage and qualification

Six new regression functions compare cold and cooperative canonical bytes,
actual stream state, lifetime accounting and refusal semantics at multiple
quanta. They also cover foreign owners/checkpoints, stale cursors, invalid
quanta, premature finalization, explicit time-tail adoption, Stop/fence and
policy invalidation, all five original storage barriers at both stages, exact
retries and an acknowledged low-cache audit refusal. Existing synchronous
reset and recovery tests remain unchanged. A compile-fail example preserves
noncloneable preparation custody.

Independent source review is complete. These tests and the compile-fail example
are authored but unexecuted. Compilation, formatting, Clippy and the required
remote RCH gate could not run because the execution workspace and required
runner were unavailable. No bead, production gate or H17 claim is closed.

See [the original stream containment contract](LEARNED_STREAM_CONTAINMENT.md),
[guarded pending-reset recovery](PENDING_LEARNED_RESET_RECOVERY.md), and
[cooperative paired checkpoints](COOPERATIVE_LEARNED_CHECKPOINTS.md).
