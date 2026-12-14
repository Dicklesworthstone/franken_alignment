# Source-level prompt counterfactuals

`decoder::experiment::prompt` adds an L7 numerical experiment for plan §12.2:
change one named source span and compare actual generated continuations. It
complements, rather than replaces, sparse KV interventions and learned-policy
comparison. It uses the original learned generator, inference, sampler, codec,
source checks and complete per-position K/V monitor roster.

The Linux reference operator exposes these original experiments as
`supervise_publication compare-learned-prompt PLAN`. The independently selected
plan loads bounded model, tokenizer, codec and monitor assets, fixes the token
edit, paired seed schedule and outcome question, and returns all trial outcomes
and costs. See [the operator contract](LEARNED_PROMPT_COUNTERFACTUAL_OPERATOR.md)
for the closed input schema, deadlines and complete result denominator. This
path does not load a production configuration or acquire a publication role.

`DecoderModel::prompt_intervention` freezes the model, original GenerationSpec,
learned policy, source/evaluation identities, per-arm numerical and telemetry
ceilings, and an exact expected-token-span replacement. Insertions and deletions
are explicit; the result must satisfy the original nonempty-prompt/context
rules. An unchanged replacement is a sham control. These are original token IDs,
not text decoded and re-tokenized. This API does not assert that a replacement
is semantically matched, harmless or the sole latent cause of a behavior.
Different lengths change subsequent absolute positions as part of the treatment.

`begin` admits the complete longest declared work of BOTH arms, without assuming
an early stop. Both original constructors must succeed before either executes.
One original sampling policy, seed and random stream are used in both arms.
Both prompt phases finish before continuation starts, so paired draws refer to
continuation ordinal, not absolute position. Outcomes may differ even with the
same random word. The pair is one experiment on one source/evaluation lineage,
not two independent observations and not a new live capture.

`advance(expected_revision)` computes at most one next position in each eligible
arm. Each arm stops independently on its original EOS, horizon, hold or error.
The other arm can finish normally; a censored arm is neither silently retried
nor removed. Generation errors are retained as explicit per-arm outcomes. A
stale call does no work; an unwind poisons the paired owner before computation.
`Stopped` means both arms stopped, not that both completed their continuations.

Results are explicitly experimental tokens, samples, logit arrays and diagnostic
statuses. Held steps reveal no selected token, sample or pending logits. No
original DecoderStep, SourceFrame, mutable arm, cache export, checkpoint or
permit is exposed. Experiments cannot be adopted by the production effect host
or clear a held owner. Ordinary source/authority requirements remain unchanged.

`report` separates the full paired numerical reservation from per-arm actual
reserved/accepted numerical work and reported telemetry. A failed preparation
may have bounded unreported telemetry, explicitly marked incomplete. Per-arm
original caps remain active. Each arm retains its original bounded cache/history;
only the latest paired step is retained by the pair itself. Caller-retained
step snapshots, immutable model/codec parameters and allocator overhead are not
free or claimed as peak-RSS bounds. This is not a global experiment escrow.

Eight new integration tests cover sham equality against original stochastic
execution, a source edit that changes real sampled output under the same random
word, unequal prompt lengths, exact edit preconditions, exact and one-less
paired/per-arm budgets, censored holds, missing audits, independent EOS and
stale calls. Two compile-fail examples reject mutable-arm escape and permits.
The tests use the existing nonzero-attention model/codec fixture.

Source addition only: compilation, formatting, Clippy and all new tests remain
unexecuted. The required RCH gate must run on these exact source changes; prior
receipts do not qualify them. No causal-safety, statistical, detector, production
or roadmap/Bead completion claim follows from these authored controls.

## Fixed-seed campaigns and explicit outcome censoring

`PromptIntervention::begin_campaign` freezes an ordered, duplicate-free list of
at most 64 seeds and one exact continuation-token pattern before starting any
trial. This is in-memory experiment registration, not a durable governance
preregistration service. The original intervention, model, policy, sampling
algorithm/stream and stop rules remain fixed; each named seed replaces only the
initial seed in BOTH arms. The template seed remains unchanged.

The complete schedule's position, decoder-product, vocabulary-score and outcome-
query comparison costs must fit `PromptCampaignBudget` before the first trial.
The original per-arm generation and lifetime telemetry ceilings continue to
apply to each trial. This profile does not share numerical prefix work: every
trial executes its two original generators. It retains at most one pair plus
bounded compact result rows, rather than every trial's caches and logits.

Each `advance` executes at most one paired step or records one refused trial
admission. Slots cannot be replaced, retried or reordered after results appear.
All attempted seeds have result rows, including constructor refusal, a partial
cancelled trial, holds and failed audits. A caught unwind leaves the owner failed
and the started-but-unrecorded slot explicit. Cancellation preserves already
recorded rows, records the active trial as interrupted and leaves later seeds
unstarted. Stale advance/cancel calls change nothing.

The frozen query searches only accepted CONTINUATION IDs, never prompt tokens
or withheld candidates. A matching prefix is `Present` even when a later step
holds, because that occurrence was observed. A nonmatch is
`AbsentWithinCompletedHorizon` only after the arm's declared EOS/token horizon;
otherwise it is `Censored`, carrying the original stop reason. Admission failures
and interrupted trials have no fabricated outcomes. The paired 3-by-3 outcome
table is accompanied by declared, started, recorded, unstarted, admission-failed
and interrupted counts. No success-only denominator or implicit negative label
is returned. Original numerical and telemetry work remain in each trial report;
actual query comparisons are recorded separately from their reservation.

`PromptCampaign::presence_difference()` gives the smallest and largest
treated-minus-baseline pattern count difference compatible with the recorded
classifications. Both endpoints share the original declared seed count as their
denominator. The interval collapses to the observed difference when every arm
has a known outcome. Reading it from a partial campaign uses no generator work.

These seeds examine one source/evaluation lineage. Distinct PRNG seeds do not
establish independent tasks, attack coverage, calibrated confidence intervals,
causal necessity or a population escape rate. The API cannot prevent a caller
from running and hiding a separate campaign; it preserves the declared schedule
within this owner and makes no external publication/authentication claim.

Six more integration tests compare every seed with separately run original
generators, exercise a real source-induced output change, censored holds and
failed audits, retained admission failures, all five budget boundaries, duplicate
seeds, frozen questions and partial cancellation. One unit test checks overlapping
patterns and exact query comparison counts; two additional compile-fail examples
reject question mutation and live comparison extraction. All fourteen integration
tests, the new unit test and four compile-fail examples remain unexecuted pending
a fresh successful RCH gate; this addition closes no production or Beads gate.

## Mandatory sham and declared irrelevant-edit controls

`campaign::controlled` composes the original paired campaign into one frozen
three-role experiment: `Treatment`, identity `Sham`, and independently selected
`Irrelevant` edit, in that order. It implements the source-control portion of
plan §12.2; the irrelevant label is an operator assumption, not a result that
this numerical API can establish.

`PromptIntervention::begin_controlled_campaign` takes the original treatment,
`PromptControls`, one ordered unique seed schedule, one exact continuation-token
question and a `ControlledPromptBudget`. The treatment and irrelevant edit must
change their prompts and produce different resulting prompts. The sham must be
an exact identity edit. All three nonzero intervention identities are distinct.
Every edit retains the original expected-token preimage and vocabulary checks.
An invalid control refuses the whole declaration before inference.

All roles reuse the same original model, policy, source/evaluation identities,
horizon, sampling algorithm and random stream. Each seed is paired within each
role using the original continuation-ordinal rule. They do not become three
independent source observations merely because three roles are reported.

### Complete reservations precede numerical work

`estimate_controlled_campaign` computes the complete schedule reservation before
construction. `ControlledPromptBudget::trials_per_role` bounds the common seed
count, while positions, decoder products, vocabulary scores and outcome query
comparisons cover the sum of all three paired schedules. Every role executes its
own original baseline generator; no baseline, prompt prefix or numerical work is
reused for free. Every original per-arm numerical and lifetime telemetry ceiling
also remains active. Changing an edit's prompt length changes its reservation.

All role declarations and their combined component-wise reservation must fit
before the first trial. A too-small total budget cannot allow a treatment run
whose controls were never admitted. This remains an in-memory numerical owner,
not a cross-command experiment escrow or durable external registration service.

### Cooperative progress and complete denominators

`ControlledPromptCampaign::advance(expected_revision)` drives at most one
original pair step or records one refused trial admission. Only one original
pair is live across the roles. Role access is read-only; callers cannot extract
a mutable campaign, reorder controls, replace seeds or change the registered
question after seeing the treatment. `run_to_stop` uses the same advances.

Cancellation retains completed role rows, cancels the active original campaign,
and leaves later roles and seeds explicitly unstarted. A native advance failure
retains the original failed/active reports and started-but-unrecorded counts.
The original present/absent/censored classifications, admission failures,
interrupted trials and declared-seed bounds are preserved separately for every
role. A finished schedule can contain held, failed or censored comparisons.

Each role retains its original treated-minus-baseline presence-difference bounds
and declared denominator. Comparing those reports is descriptive: the control
label, shared random schedule and numerical differences do not establish causal
isolation, independent-task sample size, detector calibration or a population
escape rate. These experiments expose no live checkpoint, publication permit
or route for adopting experimental state into an effect owner.

The operator exposes the same native owner through the explicit
`fa.learned-prompt-counterfactual/2` plan described in
[the operator contract](LEARNED_PROMPT_COUNTERFACTUAL_OPERATOR.md). Existing
version-1 single-edit plans and reports retain their original formats.

Six additional integration test definitions use actual nonzero-attention
original generators to cover exact role results and baseline recomputation,
invalid control declarations, all five combined budget boundaries, every
cancellation cut, and censored or admission-failed denominators. Two additional
compile-fail examples reject mutable role escape and experimental authority.
These additions received independent source review. Rust compilation, formatting,
Clippy, runtime tests and doctests remain unexecuted because the selected RCH
execution environment is unavailable. FA-032 remains unqualified; no Bead or
production gate is closed by these source additions.
