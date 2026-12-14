# Live native stream reset

The existing supervisor grant and Tower Reset route support the original native
decoder alongside the learned K/V backend. Native reset uses its typed
receipt-confirmed checkpoint and original durable finalizer. It creates no
second ledger, publication authority or replacement actor owner.

## Original custody and finite work

`FileActorSupervisor::decoder_stream_reset_port` takes independent query and
operation limits, maximum history length, cumulative replay allowance and
`DecoderBudget`. It returns the existing weak operator port and nonclone grant
custodian. A selected grant cannot be replaced after exhaustion or revocation.

`FileStreamResetBudget::{Native, Learned}` keeps original native scalar-product
and learned cache/audit budgets distinct. Selection constructors accept either
original budget through `Into`; budget accessors return the tagged type. Backend
mismatch refuses. Native ceilings retain `MAX_DECODER_PRODUCTS`.

Each native operation prepays one complete maximum history prefix and one
operation slot before retaining its key. Learned reset still prepays two prefixes
for Begin and completion. Refusal, partial work, cancellation and lost custody
refund none of these allowances. Actual verified-event counts remain separate.

## Scheduling and acknowledgment

Only the trusted original supervisor opens an opportunity. Next cannot pause
generation. Native reset requires the same complete receipt-confirmed audience,
an unfinished stream, no pending generation and no sent, Unknown or unconfirmed
publication. Pending generation must first complete or be explicitly cancelled
through its original API. Required source, prediction and authority checks remain.

The declared first incident sequence must already exist strictly after capture.
The route manufactures no incident or causal provenance. Native phases are
`pending`, `preparing_completion`, `completion_ready`, then `completed` or
`failed`. There is no synthetic Begin. Ready returns before the separate original
finalizer, allowing independent Stop/deadline checks between all quanta.

Native preparation freezes the complete journal/control/actor/authority/time
predecessor. An intervening append refuses; no tail is adopted. Ready/Completed
report exactly that frozen event count. Completion appends one original reset
event and may acknowledge restoration, suspension or numerical refusal. Failure
without acknowledgment has neither completion nor a post-write basis.

`FileSupervisedDriver::advance_stream_reset` runs the same original grant and
maintains current helper/key custody before return or resumed unwind. Healthy
preflight refusal preserves valid work; entered failure retains original spent
rights, revocation, reservations and uncertain-effect liabilities.

## Closed Tower contract

Native Next selects `action: "native_stream_reset"`; Reset selects
`kind: "native_stream"`. The explicit budget shape is:

```json
{"backend":"native_decoder","scalar_products":"1000000"}
```

The value is illustrative. Wire coordinates and budgets use canonical decimal
strings. All original scope, selection, review binding, target and mount fields
remain mandatory. Action/kind and budget backend must agree. Learned wire forms
are unchanged. Both backends retain the original knowledge-envelope schemas.

Native server/client validation rejects learned-only phases, incomplete/excess
Ready replay and extra journal appends. Successful restoration retains original
actor synchronization: final actor revision is the containment receipt revision
plus one. Suspension does not add that restoration increment.

Only an installed control-operator mount with Permit purpose gains Reset.
Exact retries retain the healthy owner, original grant and immutable request;
they return progress/history without new work. Lost/faulted owners remain Unknown.

## Useful continuation and verification

The same owner must use `prepare_decoder_text_after_stream_reset` and
`begin_decoder_text_after_stream_reset` with the exact branded checkpoint and
acknowledged operation. Recovery resume remains explicit. Fresh Message and
Finish still require original full-frame submission, review and independent
human approval; ordinary `--after-message` admission remains strict.

Regression definitions cover actual Message/reset/fresh Message/Finish,
bounded replay, wrong backend, stale/revoked custody, Unknown accounting,
recovery pause and driver helper/key cleanup. Client tests reject forged phases
and acknowledgments over authenticated transport. Independent source review is
complete; required RCH compilation, formatting, Clippy and runtime tests remain
pending. Events and final reset/storage work remain synchronous; event quanta
are not wall-time interruption guarantees. Native command lifecycle integration
is separate from this original-owner library and Tower route.
