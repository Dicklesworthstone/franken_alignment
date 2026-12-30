# Worker-side independent helper client

## Actual consumer and authority boundary

`oversight::helper_client::HelperClient` is the worker-side counterpart of the existing `helper_workers::io::HelperConnection`. It uses the SAME request parser and commitment/reveal encoders. This is reference integration progress for FA-018/FA-019/FA-107, serving plan 9.2, 9.3 and 17.1. It does not replace the congress, create a second protocol or grant the worker any controller handle.

A complete request must pass the existing bounded parser and match the worker's explicitly supplied `InputProfileBinding` before `input()` exposes it for inference. Profile ID, original profile bytes, model epoch, tokenizer epoch and policy epoch all compare exactly. The host is responsible for making that expected profile describe its actual loaded model. This check catches mismatched declared profiles; it does not inspect weights, authenticate a model, prove inference or establish helper independence.

Transport framing is not model input. The worker uses the original `WorkerInput::actual_input` bytes, ordered partitions and omission metadata. There is no default vote, canned inference callback, model fallback or automatic response on missing input. The client stops at NeedsInference until the worker supplies a verdict and salt.

`respond` constructs both original wire frames before changing state. It freezes one response, which cannot be replaced even before the first byte is sent. Only the commitment is sent first. The reveal is retained privately until the original supervisor sends its one-byte reveal request. Bad salt lengths leave the input uncommitted; an I/O failure after selection cannot trigger a fresh answer or resend an already written prefix. Debug formatting excludes input, profile bytes, verdict and salt.

## Bounded I/O and outcome meaning

Each step performs at most one read, or one write plus at most one flush. Reads are capped at 4,096 bytes; the existing 96 KiB total request-frame bound is checked from the nine-byte header before reserving body storage. Reads stop at the exact current frame boundary. Partial writes and transient Interrupted/WouldBlock outcomes preserve offsets; a blocked flush does not resend the preceding commitment. Terminal I/O/protocol errors latch and future steps do no I/O. ReplySent means only that the response was written/flushed locally, NOT that the coordinator accepted the reveal, completed a review or authorized an effect.

`drive` in `helper_client_drive` composes up to 256 of those bounded steps. Invalid limits return an outer error before I/O. A later I/O error is retained inside ClientDrive alongside the number of completed step invocations and the resulting phase. Backpressure, NeedsInference and ReplySent yield immediately; already failed or externally actionable states perform zero new steps. The counter measures state-machine calls, not syscalls, inference work, CPU cycles or elapsed time. Per-call limits are not a lifetime worker quota. No callback performs inference or advances the collector's clock.

Generic Read/Write streams require the host's own bounded I/O contract. `from_unix` sets an explicitly supplied UnixStream nonblocking, and AsFd plus ClientInterest support an external native scheduler. There is no listener, worker process launcher, task runtime, accept loop, authentication service or infinite retry loop. The host bounds worker count, schedules steps and inference fairly, advances the ORIGINAL collector clock, retains the original authority, and authenticates each paired connection. A new connection is not a deadline extension or a license to reroll an outstanding job.

The commitment is the SHA-256 seal of `round::commitment`, and a salt below 16 bytes is refused before anything is sent. This client adds no signatures, durable job/session identity, cross-process recovery or model-isolation guarantee. Publication remains gated by the original policy, whole-input congress, permits, optional human key and endpoint fences. A helper client contains none of those authorities.

## End-to-end socket composition

The worker client composes with the original server-side HelperConnection over a real, separately provisioned UnixStream pair for each member. The original HelperRound continues to own the frozen roster, receipt clock, phase transition and reducer. A fast worker cannot receive a reveal request while another member still owes its commitment before the cutoff. Sending all reveal bytes locally does not backdate collector acceptance: a queued reveal first collected at its deadline is rejected as missing, not silently counted as an on-time vote.

Closing the worker socket after its complete response was already queued does not erase that queue while the supervising connection and its HelperPort remain alive. Dropping the supervising port itself still uses its original disconnect semantics; this client does not change that lifetime contract. A mismatched worker profile receives no inferable input through the client and contributes no default approval. Other valid members may still complete, but the missing member remains in the original denominator.

After an accepted round, current full inputs and exact policy still pass through the original authorization and one-shot dispatch checks. A successful helper exchange by itself reserves nothing and grants nothing. If a publication executes and its acknowledgment is lost, dropping all worker clients, their server connections and current helper inputs does not block receipt reconciliation. The original effect stays charged while Unknown and remains charged when confirmed executed; the endpoint is not invoked for a second publication.

## Verification and change record

The first increment adds six injected-I/O tests and a compile-fail authority-access example. Tests cover one-byte fragmentation, exact model-input delivery, no default verdict, no early reveal, immutable answer selection, blocked flush and interrupted reads without repeated commitment bytes, all five profile-binding components, malformed lengths, truncated requests, unexpected reveal signals and terminal partial-write failures. Error injection is not represented as a live-model or host-crash test.

The second increment adds bounded drive and seven real-Unix-socket integration tests. Positive cases pair exact per-member input receipt with original congress/permit/publication and retained queued evidence after the worker disconnects. Causal negatives cover one worker attempting to finish before another commits, delayed collector acceptance after locally sent reveals, a wrong declared model profile, invalid work limits, idle WouldBlock and latched EOF. The reconciliation case executes the original reference endpoint, loses its acknowledgment, drops every helper connection and input, then settles the original charged obligation through the existing receipt path without redispatch. Verdicts and snapshots are explicit fixture inputs, not actual model inference or authenticated observations.

The concurrent helper worker/codec/server implementation is reused unchanged and is not counted as this increment's work. No dependency, unsafe code or secondary executor was added.
