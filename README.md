# franken_alignment

<div align="center">
  <img src="franken_alignment_illustration.webp" alt="franken_alignment - Evidence-carrying control for powerful, potentially untrusted agents">
</div>

<div align="center">

[![License: MIT + Rider](https://img.shields.io/badge/License-MIT_+_OpenAI/Anthropic_Rider-blue.svg)](./LICENSE)
[![Rust Edition](https://img.shields.io/badge/Rust-2024_Edition-orange.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/)
[![toolchain: nightly](https://img.shields.io/badge/toolchain-nightly-purple.svg)](./rust-toolchain.toml)
[![unsafe: forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)
[![runtime: asupersync](https://img.shields.io/badge/runtime-asupersync-teal.svg)](https://github.com/Dicklesworthstone)
[![deps: closed universe](https://img.shields.io/badge/deps-closed_universe-black.svg)](./COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md)

**Evidence-carrying control for powerful, potentially untrusted agents. Pure Rust. Structured concurrency. Versioned judgment. Economical introspection.**

</div>

```bash
# What runs today, from a source checkout (see Installation & local verification):
git clone https://github.com/Dicklesworthstone/franken_alignment
cd franken_alignment
RCH_REQUIRE_REMOTE=1 rch exec -- cargo +nightly-2026-09-08 test --locked -p fa-reference
RCH_REQUIRE_REMOTE=1 rch exec --base HEAD --clean-overlay --no-overlay -- cargo +nightly-2026-09-08 run --locked -p xtask -- check
```

> **A note on tense (read this first).** This README is written in the **present tense, as if the entire design in [`COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md`](./COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md) is fully realized**: the target state where every performance and safety gate is green and every subsystem is live. This is a deliberate choice. It lets the document describe the *finished* system so it gets **trued-up in place as milestones land** (Gates G0→G6 in [§21 of the plan](./COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md#21-delivery-sequence-and-convergence-gates)) rather than rewritten from scratch later. Where the plan itself stages something as an open research hypothesis or future gate, the README says so plainly. Everything else below is the spec of the system this repository builds. The accompanying reference crate in [`crates/fa-reference`](./crates/fa-reference) models selected core logical semantics in pure safe Rust; [`IMPLEMENTATION_STATUS.md`](./IMPLEMENTATION_STATUS.md) is the exact statement of what exists and what has executed.

The reference now binds explicit tokenizer, policy and model epochs to the entire helper input and tests independent stream-prefix/closure obligations through public APIs. The [373-test execution receipt](artifacts/execution/2026-09-08-input-frontier-receipt.json) records the bounded result and its authentication and performance limits.

The [risk-theater history command](docs/RISK_THEATER_RUNNER.md) independently
verifies all six governance-query families before reporting, comparing retained
histories or explaining an incident. Separate source-history folds check exact
findings, alternative proofs and incompleteness through evidence withdrawal and
restoration. These checks do not authenticate exports or supply the missing
native Tower sources. Source review and qualified Rust syntax checks passed;
required RCH compilation and runtime qualification remain pending.

Ordinary Tower publication can now combine [topology enforcement with independent
Andon evaluation](docs/MEDIATED_TOWER_ANDON.md) in the same original owner.
Atomic creation and exact anchored recovery preserve separate source/evaluator
roles, historical cases, original charges and cumulative source work. Paired
source/history custody and fresh helper/human approval remain required, including
the final topology check after human approval. Source and regression definitions
are present; required remote compilation and execution remain pending.

The explicit historical `--evaluate-only` mode can assess those same mediated
cases after shutdown, with no new source acquisition or publication. Exact
paired source/history custody carries the original spending and labels into
new retained archives, while uncertain effect liabilities remain charged.
The [standalone Andon operator](docs/NATIVE_ANDON_OPERATOR.md#inspect-and-assess-retained-topology-history)
also supports locked inspection and independent assessment of those histories,
with explicit paired-retention status in its authenticated response.
The same retained owner supports explicit window registration and the original
joint-qualified credibility promotion, preserving source custody through the
complete delayed-label and calibration workflow.

The existing learned `situation` command now exposes [original forecast evidence
and terminal incidents](docs/PUBLICATION_SITUATION.md#forecast-evidence-and-incidents-before-a-review-exists),
including stops before the first review round. Exact lifetime evidence, spent
prediction jobs, pending work and first local Stop remain tied to the same
captured journal as publication liabilities. Raw-residual and owned K/V histories
require the original independent recipe; inspection neither recovers an owner
nor renews work or approval. The separately granted live `tower-situation`
client now carries the same evidence, including optional request links, and
rejects mixed forecast data across captured pages. Source and regression definitions are present;
required remote compilation and execution remain pending.

Learned publication can now explicitly select [durable containment for forecast
incidents](docs/LEARNED_OPERATOR_FORECASTS.md#select-durable-containment-for-forecast-incidents)
with a version-three forecast artifact. The original raw or owned predictor
triggers native Stop on a lifetime evidence crossing or recorded coverage loss,
pausing generation and withdrawing publication keys while preserving prior
effects and spending. Recovery must retain the exact policy; an omitted field
or changed operation cannot reopen a stopped owner. Legacy artifacts retain
their original hold behavior, and quiet forecasts still require separate helper
and human approval. Source and regression definitions are present; required
remote compilation and execution remain pending.

Raw-residual learned forecasts can also select [bounded progressive
precision](docs/LEARNED_OPERATOR_FORECASTS.md#buy-forecast-precision-within-a-frozen-budget).
A version-four artifact fixes the precision ladder and all packet bytes before
work. The original source-certified interval buys more precision only while its
forecast band is unresolved. Finite precision or byte exhaustion retains lost
coverage and the separately selected Stop behavior, without creating extra
forecast jobs or renewing lifetime evidence. Owned K/V retains its distinct
learned codec budget. Source and regression definitions remain pending required
remote compilation and execution.

A separately selected [live learned-stream reset](docs/LIVE_LEARNED_STREAM_RESET.md)
now connects an explicit generation checkpoint to authenticated Tower Next/Reset.
The same original owner pauses at one configured quiet boundary, prepays finite
replay, checks Stop between reset stages and resumes only after acknowledged
restoration. Fresh source evidence, helper review and human approval are still
required for publication. Nonpredictive generation and explicitly selected owned
prompt-audit prediction are supported; the predictive opportunity is restricted
to the original unsampled prompt and retains the same forecast observer.
Nonpredictive resident sequences can retain their independent governor through
this reset at creation or through explicitly anchored recovery with complete
current policy/campaign expectations. New resident sequences can also combine
the governor with owned prompt-audit prediction under an exact predeclared
policy domain; the original observer survives reset and later paid promotion
without renewed forecast allowance. Recovery requires a fresh checkpoint
captured by that owner; old checkpoint IDs and crossed cuts refuse. Governor
callbacks wait during the quiet window while policy, campaign history, custody
and finite invocation allowances remain intact. Native, Tower, service and client regression definitions
are present; required remote compilation and execution remain pending.

A separately configured [live topology control](docs/LIVE_TOPOLOGY_CONTROL.md)
can refresh the original source or adopt an independently frozen newer graph
without replacing its paths, observer or spent source allowance. Rebind withdraws
the old cut before a separate fresh verification turn; independent Stop remains
live between them. Required raw or owned prediction can remain attached at the
original unsampled prompt; its first forecast follows fresh successor
certification without renewing the observer or any allowance. Newly created
resident sequences can retain their independent policy governor through the
same topology window, including an original required raw or owned predictor
with its exact predeclared policy domain. Its callbacks wait until the window closes;
old campaigns retain their history but cannot supply fresh promotion authority.
Explicitly anchored governed recovery can select the exact original Message
boundary with its complete current policy/campaign inventory and paired v2
source checkpoint. It preserves cumulative source and numerical work and refuses
a pending or crossed boundary and a Finish-only control window. Predictive
recovery must retain the original unsampled prompt; an after-Message recovery
cannot create a new topology opportunity after forecast or sampling work.
Successful continuation still requires native review, a new human key and the
final source check, while checkpoint export retains the actual successor and
acknowledged history. Source and regression definitions are present; required
remote compilation and runtime qualification remain pending.

A separate [live helper-weight promotion capability](docs/LIVE_CREDIBILITY_PROMOTION.md)
connects original independent labels to an explicit weight transition on the same
running publication owner. Both original marginal qualification and the immutable
joint replay policy must qualify. Finite supervisor custody, an exact native
predecessor and one entered mutation preserve charged/Unknown effects and require
fresh helper/human review for later publication. The authenticated operator uses
the existing `next` / `promote` verbs; neither labels nor weights come from its
request. Native, Tower and live service/client regression definitions accompany
the implementation; required remote execution qualification remains pending.

Single-request and resident learned services now accept the original joint
Andon `/2` profile at atomic creation and throughout anchored continuation or
evaluation-only recovery. The exact independently selected joint policy remains
required before the recovery Fence. With a separately funded operator grant,
those live numerical owners can apply qualified helper weights through the
[same Next/Promote workflow](docs/LIVE_CREDIBILITY_PROMOTION.md#select-a-jointly-evaluated-learned-service).
Numerical replay, queries and the single entered promotion remain finite;
publication after promotion requires fresh identity, source, helper review and
human approval. New service and numerical regression definitions remain pending
required remote compilation and execution.

Joint resident learned services can also retain [independent policy governance
and qualified helper-weight promotion together](docs/RESIDENT_LEARNED_PUBLICATION.md#promote-current-policy-helper-weights-in-the-same-invocation).
Each original operator grant has its own finite queries, entered operation and
numerical replay budget. Policy changes require fresh current-policy evidence
for reweighting; reweighting invalidates campaigns approved at the earlier
congress cut. Both transitions preserve the separate source/helper/human
publication requirements. The source and regression definitions are present;
required RCH compilation and execution remain pending.

The retained evaluator also receives bounded turns during learned generation,
native or process helper review, declared successor waits and independent human
review. Earlier completed cases can progress while a later release is pending.
The [same original evaluator](docs/RESIDENT_LEARNED_PUBLICATION.md#independent-evaluation-and-andon-accounting)
keeps its listener, deadline and finite candidate/I/O/byte allowances, with Stop
checked first. Regression definitions cover queued queries, a human decision
waiting for a prior label, and Stop during an incomplete frame; execution
qualification remains pending.

Independently evaluated learned runs also retain
[producer-backed publication and bounded catch-up](docs/LIVE_ANDON_EVALUATION.md#retain-complete-learned-publication-contracts).
Message/Finish sequences keep the exact feed, freshness and snapshot-fallback
contract through creation and anchored recovery. The original evaluator can
label a case while human approval is withheld; publication still checks current
witnesses at its final boundary. A changed negative-domain witness blocks the
new effect while preserving earlier published Messages and their charges.

Learned services can now retain [required raw or owned prediction with
independent evaluation and Andon accounting](docs/LIVE_ANDON_EVALUATION.md#keep-required-prediction-with-learned-evaluation).
Atomic creation and anchored recovery preserve separate predictor, evaluator
and human roles on one original owner. Single requests and resident
Message/Finish sequences retain their numerical and prediction work, late-label
costs and finite service allowances. Exact historical recovery adds no forecast
or numerical resume. These predictive services also retain
[topology enforcement on the same accounted owner](docs/MEDIATED_LEARNED_ANDON.md#retain-required-prediction-with-topology-and-accounting):
atomic startup and sealed recovery preserve all three separate observer/evaluator
roles and exact paired source/history custody. With the original joint policy
and a paid operator grant, these services also support
[qualified helper-weight promotion](docs/LIVE_CREDIBILITY_PROMOTION.md#retain-required-forecasts-in-the-live-service)
without replacing the predictor or renewing its work. Predictive campaigns
remain outside this composition. Source implementation
and regression definitions are present; required RCH compilation and execution
remain pending.

Those predicted learned owners can also retain the paid
[Andon window-registration grant](docs/LIVE_ANDON_WINDOW_REGISTRATION.md#retain-required-prediction-during-window-registration).
It can add a missing original accounting period for delayed labels while
preserving pending forecasts, spent work, old charges and all publication keys.

Single-request learned services also compose
[topology enforcement with live independent evaluation](docs/MEDIATED_LEARNED_ANDON.md#use-the-live-learned-service).
Creation retains the original source observer and evaluator beside the same
numerical owner. Anchored continuation requires an exact v2 source checkpoint
paired to the independent history anchor; original numerical work, source rights
and accounting remain bound to that history. Recovery captures both acknowledged
outputs before fresh source binding, so later failure preserves the recovery
point. Original cut checks and both publication keys remain mandatory. This
single-request composition remains pending required runtime qualification.

The resident learned service can also keep the topology source and independent
evaluator together across a finite sequence. Each Message and final Finish
requires fresh review. Anchored recovery binds the retained source work to the
same independent history. See the [resident commands and profile requirements](docs/RESIDENT_LEARNED_PUBLICATION.md).
Runtime qualification for this composition is pending.

The independent evaluator can now [discover pending cases](docs/LIVE_ANDON_EVALUATION.md#discover-pending-cases-without-a-round-id)
with `evaluator-case EVALUATOR_PROFILE --pending`, including histories reopened
for evaluation only. Fixed sixteen-case pages retain original case identities,
censored outcomes, explicit unfinished-review counts and revision-bound
continuation. Explicit [bounded inventory traversal](docs/LIVE_ANDON_EVALUATION.md#traverse-an-explicitly-bounded-inventory)
adds `--max-pages N` to pending or all-case listings. It validates and flushes
each original page before following its exact cursor, retains one client
deadline/work allowance, and reports partial results explicitly when history
changes or a budget ends. Every page uses the original evaluator authority and
finite service allowance; discovery grants no publication key. Source and
regression work is present, with required remote execution qualification pending.

[Ordinary Tower publication history](docs/LIVE_ANDON_EVALUATION.md#evaluate-recorded-ordinary-tower-history)
can now be reopened explicitly with `--evaluate-only` for delayed independent
case discovery and assessment. Complete original accounting, independent history
and counter floors are checked before one recovery Fence. The finite evaluator
and authenticated Stop remain separate from publication: no actor or human-review
listener, source refresh, helper invocation or uncertain-effect retry is started.
Acknowledged labels are retained in a new independent archive. Source and
regression coverage are present; required RCH compilation/runtime qualification
remains pending.

Single-request native services now compose [source-bound generated text with
original topology custody](docs/NATIVE_GENERATED_TOPOLOGY.md#use-the-single-request-native-service)
through explicit `--topology-profile` selection and paired source/history
archives. Message, anchored continuation, interrupted generation and Finish use
the original service. Healthy post-Fence startup refusal and authenticated
recovery Stop retain the exact acknowledged pair. Atomic creation and sealed
anchored recovery retain the same decoder, tokenizer, source, publication
witnesses and numerical spending. The original driver still performs its final
topology refresh after independent human approval; recovery withdraws old cuts
and keys while retaining unresolved effect charges. Original publication retains
the complete selected feed, snapshot-fallback and held-out joint contract.
The same topology service accepts separately granted Tower observations and
admission Stop, plus exact actor prechecks. It protects source/checkpoint custody
from endpoint aliases and checks recovered precheck epochs after topology
certification. Every actual publication still requires both original reviews
and a fresh final topology check.
Independent live evaluation retains checked producer feeds, exact-snapshot
fallback and [explicitly bounded producer catch-up](docs/LIVE_ANDON_EVALUATION.md#keep-independent-evaluation-live-during-producer-catch-up).
Waiting preserves the original human approval, evaluator, Stop and deadline; a
caught-up capture must pass the original witness and final topology checks.
Held-out qualification remains separate.
Source and regression definitions are present; required RCH compilation and
runtime qualification remain pending.

The native API now also composes [topology with independent evaluation and Andon
accounting](docs/NATIVE_GENERATED_TOPOLOGY.md#retain-independent-evaluation-and-andon-accounting)
in the original atomic generated-text bootstrap and sealed recovery cursor.
Marginal or joint accounting retains exact window inventory, protocol and
evaluation floors alongside source/model/tokenizer and graph custody. Original
Hold cases remain independently labelable after recovery while numerical state
stays paused and effect liabilities survive. Eleven additional library regression
definitions cover this composition; execution qualification remains pending.

An explicitly funded operator can now
[register a missing Andon occurrence window](docs/LIVE_ANDON_WINDOW_REGISTRATION.md#repair-a-topology-bound-native-case)
on the original topology-bound native service. The independent evaluator can
retry its same retained case after repair; numerical work, finite grants, human
approval and final topology checks retain their original owners.

Native historical recovery retains full publication contracts through
[original receipt reconciliation](docs/NATIVE_RECEIPT_RECONCILIATION.md),
[terminal Unknown abandonment](docs/DURABLE_UNKNOWN_ABANDONMENT.md#native-generated-publications)
and [offline policy comparison](docs/TOWER_POLICY_REPLAY.md#compare-native-history-without-reopening-publication).
Feed, freshness, snapshot and qualification requirements remain binding, as do
the independently selected current policy and guards. These commands preserve
numerical spending and original effect liabilities without reopening publication;
any liability release requires the original settlement evidence.
Explicit receipt reconciliation can settle an uncertain native Message or
Finish from the original endpoint's retained result while preserving paired
history and topology custody. Missing evidence keeps the outcome uncertain;
exact checkpoint recovery can retain an already acknowledged settlement without
another clock, sweep or effect. Required RCH qualification remains pending.

The [resident native publication service](docs/RESIDENT_NATIVE_PUBLICATION.md)
now connects multiple generated Messages and an optional explicit Finish through
one original decoder, stream, source custodian and journal. Each release needs
its own authenticated actor submission, fresh helper review and independent
human approval. A successor starts only after the original executed receipt is
confirmed and its helper cohort is reaped. One Stop listener and one invocation
deadline remain in force across the whole sequence. Explicit recovered suffixes
retain that owner after one cooperative replay, including a final Finish without
new inference; Stop is live before recovery grants live custody. Regression sources cover
actual fixture inference, cumulative frames, later rejection, Stop, source loss
and final witness changes; required RCH execution qualification remains pending.

Resident native publication also combines [topology checks with independent
policy governance](docs/NATIVE_RESIDENT_TOPOLOGY.md#independent-policy-governance).
Creation installs the exact campaign and optional evaluation accounting with the
original source and decoder; anchored recovery requires the complete selected
policy/campaign inventory plus paired source/history custody. One owner retains
source spending, numerical progress and separate governor, evaluator and human
roles across Message/Finish releases. The final topology check still follows
human approval. Source and regression definitions are present; required RCH
compilation and execution remain pending.

Resident native topology now accepts
[scheduled exact prechecks and an independent observation/Stop operator](docs/NATIVE_RESIDENT_TOPOLOGY.md#scheduled-prechecks-and-independent-supervision).
Each release retains its own finite disclosure while one operator service and
global deadline span the whole sequence. Recovered disclosures validate the
actual epoch after topology certification and before numerical continuation;
every future endpoint and retained archive is admitted together.

Topology-bound native publication also supports
[paid continuation after Hold](docs/NATIVE_TEXT_PUBLICATION_SERVICE.md#explicit-continuation-after-hold).
The original operator can request fresh review of the same generated Message or
Finish, preserving its numerical work and deadline. The retained source must
pass a fresh check before the new helper round and another after independent
human approval. One finite convening allowance spans resident handoffs and
reconnects; an unsuccessful admitted handoff remains spent.

Resident native topology can also retain
[held-out joint publication and explicit recovery qualification](docs/NATIVE_RESIDENT_TOPOLOGY.md#recover-with-held-out-joint-qualification).
Creation installs the original full publication contract with the baseline
committee. A confirmed-Message suffix can consume one independently selected
qualification capsule, obtain a fresh check of its retained topology, and
publish only after its own helper and human review. Optional policy governance
keeps its separate role and campaign inventory. Numerical work, source allowance
and effect charges remain on the original owner. Regression definitions include
qualified Finish, human rejection, changed evidence and exact recovery contracts;
required remote compilation and runtime qualification remain pending.

Native topology sequences can independently select
[original-source topology control](docs/LIVE_TOPOLOGY_CONTROL.md#select-the-live-native-resident-service)
before the first selected Message draws output. Creation selects draw zero;
[anchored confirmed-Message recovery](docs/LIVE_TOPOLOGY_CONTROL.md#recover-a-native-message-boundary)
selects the original decoder's exact cumulative draw boundary. A separately
selected operator can request a refresh or rebind to a frozen successor. The
original checker verifies the selected source before generation starts. Stop remains live between those stages; the same
source budget, optional governor/evaluator and later human publication keys
remain in force. Paired export retains the actual successor and spent work even
after refusal or Stop. Owners without campaign governance use their original
finite topology grant directly. A selected first precheck validates the actual
post-control epoch before inference, including after Rebind. Required remote
qualification remains pending.

Native creation and explicitly anchored remaining sequences can select [live independent evaluation and Andon
accounting](docs/RESIDENT_NATIVE_PUBLICATION.md#independent-live-evaluation-and-andon-accounting)
with paired `--andon` and `--evaluator-profile` profiles and a new
`--retain-history-anchor` output. Both marginal `/1` and explicit joint `/2`
Andon profiles are supported. Joint creation installs the original policy in
the first acknowledged image, and anchored recovery requires every selected
policy field before Fence. An explicitly funded credibility-promotion grant
can remain with that numerical owner across all Message/Finish handoffs. The same evaluator observes original cases and
labels them across Message/Finish handoffs under one finite allowance; optional
operator Ledger reads the original accounting. A held final review remains
labelable under the remaining original budgets. Final intake retirement precedes
the retained history cut. Accounted recovery requires independent input history
and explicit recovery floors. `--after-message` selects an original confirmed
Message; [`--continue-generation`](docs/RESIDENT_NATIVE_PUBLICATION.md#resume-interrupted-accounted-generation)
resumes the exact pending or completed-but-unsubmitted first Message before
serving the remaining sequence. Both retain original numerical spend and the
complete accounting inventory. A singleton Finish uses `--after-message` without
new inference. Explicit version-two per-release exact prechecks now compose with
these accounted creation and recovery modes: each finite actor disclosure binds
the actual owner epoch and retires before independent review. Evaluator custody,
original budgets, Stop and separate human approvals remain in force. This
composition remains pending required RCH compilation and runtime qualification.

Single-request native generated services also support
[anchored recovery with live evaluation](docs/LIVE_ANDON_EVALUATION.md#recover-an-evaluated-native-generated-service).
An independent history anchor, explicit journal/control/authority floors and
the complete current accounting contract retain original numerical work,
pending cases and liabilities. Original Stop is live through every replay
boundary and Ready; a recovery Fence precedes fresh human/evaluator roles.
Pending generation, the next Message and Finish retain their original guards
and require fresh source, helper review and human approval for any new effect.
Source and regression work is present; required remote compilation and runtime
qualification remain pending.

Recovered learned owners, including settled recipe-required raw and owned predictors, support
[Andon window registration and qualified helper-weight promotion while inference
stays paused](docs/LEARNED_OFFLINE_ANDON.md), now exposed through the explicit
`maintain-learned-andon` offline command with complete original recipe/accounting
requirements and optional paired topology retention. The original operations preserve
numerical/RNG spending and charged Unknown effects, and exact replay retains the
same paused state. Predictive recovery checks the exact original forecast and
accounting contracts; promotion also requires the original remaining prediction
and owned-lane work allowance. Pending steps/resets or forecasts, lost/crossed
forecast coverage, stopped owners and held-out publication-guard recipes remain
excluded. Native and command regression definitions cover predictive maintenance
and paired source custody; required RCH compilation and runtime qualification
remain pending.

Fresh [resident learned sequences](docs/RESIDENT_LEARNED_PUBLICATION.md#independent-evaluation-and-andon-accounting)
also accept paired Andon/evaluator profiles and a new independent history output.
One original evaluator follows Message/Finish handoffs under cumulative limits.
A final Hold, human rejection or late actor response failure leaves only the
remaining independent assessment opportunity, without new generation or effect
authority. Original Stop, complete future input/endpoint custody and separate
human approvals remain mandatory. Source/regression work is present; required
RCH compilation and runtime qualification remain pending.

Resident learned sequences can also [keep independent evaluation and Andon
accounting active across policy promotion](docs/RESIDENT_LEARNED_PUBLICATION.md#keep-evaluation-active-during-policy-governance).
Explicit marginal or joint accounting, a separate governor and a paid promotion
operator share the original learned owner through creation or anchored recovery.
Joint creation installs its complete policy atomically; recovery refuses an
omitted or changed independent joint policy before Fence. Delayed
old-policy cases remain assessable without qualifying the new policy, and every
later publication still needs fresh helper and human approval. Optional topology
retains its original source checks and recovery custody.

Resident native creation and suffix recovery also accept an explicitly selected
independent Tower operator. One original authenticated service retains its
observation/control grants, finite counters and deadline through Message/Finish
handoffs. Stop remains first, including when an operator Fence stops the original
admission domain. The source and regression cases remain pending required RCH
compilation and runtime qualification.

[Held native generated releases](docs/HELD_REVIEW_CONVENING.md) can now receive
an explicitly requested fresh review through that same independent operator.
Single-request services and resident Message/Finish sequences retain the exact
original output, numerical spending, audience and deadline. Each successor spends
the original finite grant and needs fresh helper review and independent human
approval; it performs no resampling or automatic retry. Source implementation,
public regressions and service scenarios are present; required RCH compilation
and runtime qualification remain pending.

[Held learned native-model reviews](docs/LEARNED_HELD_REVIEW.md) also retain their
original evaluator owner for an explicit operator continuation. Progressive
recipes use the next already provisioned round and its original fixed window.
[One-round recipes](docs/LEARNED_RESERVED_REVIEW.md) can instead preprovision
additional helper rosters before their first review. The service reserves the
largest fully funded count within the remaining operator operations, original
native work limits and 32 total initial-plus-reserved rounds. A selection with
zero funded successors remains accepted without an actionable continuation.
An explicit fresh unused round ID then receives a host-selected window within
the original deadline. Both modes retain the same wrapper, learned packet,
generated output, reservation and cumulative polls, with independent Stop and
fresh human approval. Exact required raw and owned pre-output predictors retain
their original settled evidence through this same workflow; see the
[predictive held-review contract](docs/PREDICTIVE_LEARNED_HELD_REVIEW.md).
Core and authenticated service regression sources are present; required RCH
compilation and runtime qualification remain pending.

[Held process-helper reviews](docs/PROCESS_LEARNED_HELD_REVIEW.md) now support
the same independently requested continuation through their next original fixed
executable roster. The service retains the original packet, settled forecast,
windows, start reservation and cumulative protocol polls. It waits for confirmed
predecessor reaping before source acquisition or another launch, services Stop
and actor cancellation while held, and still requires fresh human approval after
Continue. A single-round process recipe cannot manufacture another cohort.
The process regressions and all changed Rust sources passed scoped syntax
parsing; required compilation and runtime qualification remain open.

[Governed native recovery](docs/RESIDENT_NATIVE_PUBLICATION.md#recover-a-governed-native-sequence)
now requires an independently retained history anchor and complete current
policy, guard and recovery-floor requirements. The original recovery Fence
returns fresh human and governor roles while preserving numerical spending,
campaign use and unresolved effects. Later policy promotion still needs a new
governor-approved replay and separate operator action; each new publication still
needs fresh evidence and an independent human decision. See
[`IMPLEMENTATION_STATUS.md`](IMPLEMENTATION_STATUS.md) for scoped execution
results and the remaining qualification boundary.

Governed native recovery also accepts one independently selected helper
credibility activation, including the original held-out joint publication
contract. The same recovered owner and fresh human/governor roles serve the
suffix. Activation does not approve an effect, and a later policy promotion
invalidates the previous policy's qualification. Source implementation and
regression coverage are present; RCH execution qualification remains pending.

Fresh governed native sequences also accept the complete original joint-review
publication profile with the baseline committee. The guard constrains later
helper-credibility promotion; it does not fabricate qualification. Fresh
activation remains refused, while each baseline release retains its source,
witness and independent human checks. The new paired regression paths cover
actual native publication across policy promotion and human rejection; their
required RCH execution remains pending.

Fresh governed learned sequences now accept that same complete joint-review
guard with their original baseline committee, including the original topology
selection. Every recipe must agree on the full guard before model/helper assets
are loaded. Independent policy promotion preserves the baseline's original
source, native review, final witness and human-approval requirements. Fresh
activation remains refused. See [joint governed creation](docs/LEARNED_JOINT_CREDIBILITY.md#governed-resident-creation);
required RCH compilation and runtime qualification remain pending.

Governed learned recovery can also retain the original joint credibility guard
and select one fresh capsule for the recovered owner, including exact paired
mediated recovery. The original Fence, full policy/campaign/joint requirements,
source work and independent human approvals remain in force. Later policy
promotion invalidates qualification and follows the original failure/Stop path;
there is no automatic requalification. See [joint governed recovery](docs/LEARNED_JOINT_CREDIBILITY.md#governed-resident-recovery).
Source and regression review are complete; RCH execution remains pending.

Ordinary Tower creation can combine [scheduled actor prechecks](docs/SCHEDULED_ACTOR_PRECHECK.md)
with the independent live governor and promotion operator, including the original
simple-witness and topology selections. Governance changes retire the stale
disclosure without renewing its finite query allowance; each later effect still
needs current source evidence and fresh human approval. Source and regression
review are complete; RCH execution remains pending.

Ordinary Tower recovery can select its original independent history anchor,
complete policy and guards without requiring topology or a policy governor.
The same guarded replay and reconciliation feed one resident owner with an
explicit finite request schedule, optional bounded prechecks and optional
ordinary operator. Current source evidence, fresh native and human review,
original witness checks and Stop remain mandatory. See
[ordinary guarded recovery](docs/LIVE_TOWER_RECOVERY.md#ordinary-owners-without-topology-or-a-governor);
required RCH compilation and runtime qualification remain pending.

The same scheduled disclosure selection now follows supported independently
guarded ordinary recovery, including governed plain/simple-witness and original
mediated owners. Recorded requests require explicit null rows; new disclosures
retain current epochs, finite shared queries and fresh source/native/human checks.
Complete future path custody is admitted before replay, and failures preserve the
acknowledged history/source pair. See [scheduled recovery](docs/SCHEDULED_ACTOR_PRECHECK.md#continue-an-independently-guarded-owner).
The complete production example passes scoped type checking; runtime qualification
remains pending.

[Learned prompt preparation](docs/LEARNED_PROMPT_PREPARATION.md) can require a
computed identity check against its actual numerical model before prompt work.
The complete registered passport and independently observed manifest remain
separate inputs. A matching result must still be current when installed, and
the retained checkpoint remains unsampled with no effect authority. Continuation
performs a fresh measurement after recovery. Source and regression coverage are
present; required RCH compilation and runtime qualification remain pending.

Preparation now also accepts ordinary learned streams with no forecast
predictor, including the original topology-backed stream. It captures the exact
unsampled prompt with independent history/source custody and returns before
helper execution or publication. Explicit continuation retains the same prompt
work and needs current source evidence, native review and fresh human approval.
The same paired custody supports ordinary mediated live checkpoint capture;
preparation always requires zero sampled draws. See
[ordinary prompt preparation](docs/LEARNED_PROMPT_PREPARATION.md).

Ordinary learned streams can also follow that preparation through checkpoint-bound
authority narrowing, reset initiation and completion, then fresh reviewed
continuation. Topology-backed control retains the exact independent history/source
pair and original source spending through each selected operation; narrowing
withdraws the old cut. No forecast is invented or removed from the original
generation. See [ordinary containment](docs/ORDINARY_LEARNED_STREAM_CONTAINMENT.md).
Native and actual-command regression sources accompany this integration;
required build and runtime qualification remain pending.

That preparation also retains the complete original joint-review guard, including
computed-identity composition, credential and publication requirements. The
baseline can continue through fresh native and human review, or follow original
authority narrowing and prompt reset before fresh joint qualification. Preparation
still produces zero sampled draws and no effect authority. Added regression
sources exercise both routes and their current-evidence refusals; required RCH
execution remains pending.

Resident [history custody](docs/RESIDENT_NATIVE_PUBLICATION.md#independently-retained-history)
also reserves every selected configuration and manifest input before those
files are read. Canonical aliases through symlinked directories and future
recipe/precheck paths cannot share an archive's role. New combined regression
sources exercise anchored recovery with one-time credibility activation and
fresh independent approval throughout a suffix; required execution remains pending.

A version-two resident native sequence can also select an exact precheck
profile for each release. All profiles, aggregate allowances and future endpoint
aliases are admitted before model loading. Each completed Message or Finish
receives its own finite disclosure, retired before review and handoff; a passing
query still requires fresh source evidence and both independent publication
keys. Recovery binds each disclosure to its explicitly selected current epoch.
These changes have independent source review; final syntax/format checks and
required RCH compilation/runtime qualification remain pending.

Explicit [live policy prechecks](docs/LIVE_ACTOR_PRECHECK.md) now connect three
previously separate paths. A Tower actor can discover exact predicates, precheck
and submit through its existing session, sharing one finite disclosure with the
native sidecar. Guarded single-request topology recovery can disclose policy for
a genuinely new plain or checked request after its original recovery fence.
The [native generated-text service](docs/NATIVE_TEXT_PUBLICATION_SERVICE.md)
can separately precheck its completed Message or explicit Finish against the
actual cumulative frame and charge. Queries preserve numerical progress and
journal state; actual publication still requires fresh evidence, the original
source gates and both independent approval keys. Twenty-six new regression
functions are authored across the native API and live integrations. Changed Rust
sections have been formatted and all changed Rust files parsed; compilation and
runtime qualification remain pending the required RCH environment.

Native single-release creation and recovery now accept independently retained
[history anchors](docs/NATIVE_TEXT_PUBLICATION_SERVICE.md#independently-retained-history-for-native-services).
Explicit recovery checks the selected original prefix before numerical replay
or its Fence, and creation or recovery can retain a new private successor archive.
A healthy original owner also retains acknowledged history after a later startup
refusal or authenticated Stop; failed export never retries publication.
Seven command and custody regression functions are authored, including real
publication/receipt transport and rollback/fault boundaries. Independent source
review is complete; compilation, runtime, formatting and RCH qualification remain
pending.

The [original target-narrowing operation](docs/SCOPED_AUTHORITY_NARROWING.md)
now supports numerical and typed-stream owners through a separately budgeted
native control grant. Exact target restrictions preserve retained reservations,
unresolved effect charges, numerical expenditure and stream prefixes. A completed
learned review can continue only with its original current source and fresh human
approval. The live learned and native generated operator profiles now expose
this grant; the learned reviewer keeps the same finite listener and deadline
while requiring a fresh independent approval after restriction. Topology-supervised
publication retains its original source and final paid check. Native, Tower and
live-service regressions are authored; Rust/RCH compilation and execution
qualification remain pending.

The [ordinary live Tower recovery service](docs/LIVE_TOWER_RECOVERY.md) now
accepts independent authenticated Stop during cooperative replay, before live
work resumes. Plain, checked and explicitly scheduled recovery preserve the
original guards, unknown charges and paired history/source custody. The same
Stop session continues through normal startup without renewed allowances.
Ten new native/socket regression functions are authored; compilation and runtime
qualification remain pending.

Ordinary scheduled plain and checked publication can also retain an independent
[live policy governor with topology supervision](docs/LIVE_POLICY_GOVERNOR.md#govern-ordinary-mediated-publication).
Creation and exact anchored recovery carry both original governor and source
custody into the same service. Policy promotion still requires independent
approval, and every new effect still needs fresh human approval and the original
source's final topology check. Governed mediated recovery requires new scheduled
work; source-free historical receipt service remains separately available.
The new authenticated regression sources await Rust/RCH execution qualification.

The learned topology services now retain independently selected history and
source checkpoints across returned startup failures, both before and after
source rebind. Corrected single-request and resident restarts use those exact
successor pairs without renewing source work, numerical budgets or effect
rights. Fresh native and human review still guard publication. See
[paired startup recovery](docs/TOPOLOGY_SOURCE_CONTINUITY.md#recover-learned-live-startup-after-a-returned-error).
The new regression sources are independently reviewed; Rust/RCH execution
qualification remains pending.

The [governed learned recovery service](docs/LIVE_POLICY_GOVERNOR.md#recover-a-governed-learned-sequence)
connects independent policy governance to a resumed resident learned sequence.
Explicit continuation requires a retained history anchor and the complete current
policy/campaign expectations. One guarded replay preserves native numerical state
and spending, gives authenticated Stop priority, and returns fresh governor and
human custody after the original fence. A single remaining Message or Finish
can resume within the original finite budget; Finish requires its exact confirmed
predecessor and cannot restart sampling. Both new and recovered nonpredictive
sequences can select the original topology supervisor alongside the live
governor. Recovery requires an exact v2 source checkpoint paired with the
independent history anchor; governor custody and spent source work survive in
the same original owner. New publication still requires initial certification,
final fresh source checks, helper review and human approval. The new source and regression tests remain
pending Rust compilation and runtime qualification.

The [native request-history capability](docs/TOWER_REQUEST_HISTORY.md) connects
`related` on a publication request to its recorded attempt and completed
reviews. An operator can follow exact Explain requests without manually
joining the entire journal. Discovery uses separate finite disclosure custody,
preserves missing and incomplete history, and performs no numerical replay.

The [original governance ledger](docs/TOWER_GOVERNANCE_LEDGER.md) connects
helper credibility and Andon false-stop accounting to independently authorized
Tower `ledger` reads and the authenticated operator client. A separate finite
grant preserves the original owner, protocol thresholds, evidence denominators,
qualification failures and full `u128` costs across reconnects and resident
handoffs. The client rejects inconsistent or foreign-scope reports before output
or another request. Observation supplies no publication authority and does not
verify label truth or population calibration. Native, Tower and real-socket
regression sources are authored; RCH execution qualification remains pending.

The [original logical Cost query](docs/TOWER_COST.md) connects native and learned
numerical accounting to an explicit finite operator grant and authenticated
Tower client. It preserves native cumulative work through checkpoint replay
and separates learned active counters from cumulative abandoned work. Missing
sources remain Unknown; measured logical work grants no effect authority and
does not invent latency, currency or a complete control-overhead ratio.

The authenticated operator can now [verify an explicitly selected mediation
cut on the original owner](docs/MEDIATION_VERIFICATION.md#submit-an-exact-verify-request)
through the existing `verify` verb. A finite query grant and checker ceiling
preserve exact graph, inventory and authority coordinates across reconnects.
Verified coverage, concrete bypasses, unreachable sinks and unqualified sources
retain distinct meanings; the strict client binds each result to its request and
configured scope before output. This read grants no live certification or effect
authority. Source/regression work is present; required RCH compilation and
runtime qualification remain pending.

The [native journal-tail capability](docs/TOWER_JOURNAL_TAIL.md) now connects
the original live journal to privileged Tower reads. Separately retained finite
grants expose redacted event metadata through coherent pages pinned to one
acknowledged revision, including learned history, without replaying numerical
work or changing authority. The authenticated ordinary, learned and resident
operator services accept an explicit `journal_tail` profile selection;
`supervise_publication tower-tail OPERATOR_PROFILE RUN_ADDRESS --after-revision 0 --max-pages 128`
follows one finite capture with strict page validation. Optional
`--follow-captures N` observes a finite sequence of live cuts over the same
connection and cumulative work budget, advancing only after validated output.
Runtime qualification remains pending.

The [reference Tower dispatcher](docs/TOWER_REFERENCE.md) connects `get`,
`related`, `tail`, `situation`, `explain`, `why-held`, `next` and `replay-plan` through one Rust
API and the common sixteen-field response envelope. Complete typed evidence,
generation and disclosure boundaries, bounded reads and explicit unsupported
operations are covered by a [68-test scoped execution receipt](artifacts/execution/2026-11-05-tower-read-receipt.json).
The remaining registered verbs, command-line integration and full verification
gate remain open.

The Tower also runs [paired policy replay](docs/TOWER_REPLAY.md) inside an
explicit experiment branch. It reconstructs original observed decisions and
receipts, applies registered interventions, preserves historical evidence and
requires fresh independent review after a policy repair. Exact request retries
reuse their original result without another experiment charge or branch event.
The November 5 replay/planning receipt records 82 passing public regressions,
including fourteen replay and planning tests; newer source qualification is
recorded separately in the implementation status. Full deployment qualification
remains open.

`replay-plan` lets an authorized reader inspect the actual intervention flags,
registered keys, source lineage and execution requirements before replay. It
does not run verification, claim readiness or consume an experiment cache slot;
partial callers receive withheld native metadata.

The [shared Tower router](docs/TOWER_ROUTER.md) now composes the existing
snapshot/replay and native publication facades behind one request API. It keeps
native routes reserved after refusals or owner loss, preserves original
Knowledge responses and clocks, and refuses live publication mounts on branch
snapshots. Six real-owner integration tests are authored; execution qualification
remains pending.

A separately authorized [Tower admission fence](docs/TOWER_FENCE.md) now
connects the original permanent Stop through the native API, strict request and
response schemas, and authenticated ordinary/learned operator services. It
binds the exact original predecessor, retains same-grant retry results and
preserves unknown charges. The live workflow reuses that Stop for independent
driver cleanup and retains the operator's bounded reply opportunity. This is
one original admission domain; endpoint drain, remote actor halt and fleet
fencing require separate evidence. New regression sources received independent
review, but compilation and execution remain unqualified after loss of the
execution workspace.

The [bounded JSON request interface](docs/TOWER_REQUEST.md) exposes these
configured Tower routes through `exchange`, with a closed versioned schema,
exact decimal-string identities and binary payloads. Caller grants remain
host-owned; full syntax admission precedes lookup or expenditure. The new codec,
real publication and branch-replay regressions have qualified syntax/format and
independent source review; compilation and execution remain pending.

The [live Tower publication service](docs/TOWER_PEER.md) connects this protocol
to the original Linux `supervise_publication` workflow. Ordinary serve modes
accept `--tower-generation` and an optional bounded `--requests 7,8` schedule;
`tower-exchange` sends explicit request-file sequences through authenticated
sockets. Sequential publications share the original owner, tickets and cumulative
budgets, with terminal settlement and confirmed helper reaping before handoff.
New selected proposals acquire fresh
native source evidence, while review, independent Stop, both publication keys,
polling and durable recovery retain their original owners. Replies preserve
uncertainty, and reconnects retain tickets and spent exchange limits. The new
service, client and native socket regressions still require RCH execution
qualification.

Ordinary single-request Tower services can also select
`--precheck-profile PRECHECK_PROFILE`. Actors check exact policy through the
existing authenticated `actor-precheck` sidecar before using `tower-exchange`.
Queries share the original disclosure budget; actual submission reacquires
source evidence and still requires independent review and both publication keys.
See [the combined workflow](docs/TOWER_PEER.md#check-exact-policy-before-a-tower-proposal).
Its new source and regression cases remain pending RCH execution qualification.

The [independent rights-journal verifier](docs/INDEPENDENT_RIGHTS_VERIFY.md)
has an operator command: `xtask verify rights-journal --context EXPECTED_JSON
--journal HISTORY --anchor RETAINED_PREFIX`. It checks actual FARJ files against
explicit external context and retained bytes, reports every accounting bucket,
and keeps authentication, unseen-history completeness and external outcomes
Unknown. Both inputs and all read attempts are bounded. This source increment
and its binary regression tests still require execution qualification.

A separately granted [native `next` and `resolve`](docs/TOWER_RESOLUTION.md)
now returns an executable request for original endpoint receipt reconciliation.
Its restricted operator mount can settle an existing uncertain publication
without resending, sealing or submitting another effect. Exact native
predecessors, bounded replay and per-grant retry identity apply; missing receipts
stay charged Unknown, while measured cost, ranking and publication eligibility
remain unestablished. An explicit `resolution` operator profile now connects
this path to the authenticated `tower-operator-exchange` client, which validates
the returned action and native receipt before output or further work.
An independent cumulative `resolution.numerical_replay_events` allowance
connects original decoder and action-predictor receipts, including learned actor
and resident services, without another generation or publication. Complete
original cuts are reserved before mutation; default observation stays read-only,
and unbudgeted learned resolution refuses before startup. These source increments
still require execution qualification.

A separately granted native [recorded-state `why-held`](docs/TOWER_HOLD_DIAGNOSIS.md)
now diagnoses an original publication request's recorded Stop, suspension,
policy epoch, deadline and authorization stage at one acknowledged cut.
Each condition retains its native basis; fresh evidence, approvals, clock and
final eligibility stay Unknown. Independent query custody, exact request
mapping and original Unknown charges survive the read. New native and Tower
regression sources are independently reviewed; execution remains unqualified.
An explicit `hold_diagnosis` profile connects the same capability to the
[tower operator endpoint](docs/LIVE_TOWER_OPERATOR.md#diagnose-an-original-requests-recorded-publication-conditions)
and the [live learned operator](docs/LIVE_LEARNED_OPERATOR.md), with closed
`tower-operator-exchange` response validation before output or later requests.
Single learned releases and resident sequences retain the original finite grant
without advancing generation or publication.

A separately granted operator `explain` now reconstructs an original native
request's exact-policy admission. It returns the original predicate graph and
trace with separate admission and ending cuts, including denials that never
reached helper review. Later holds and current eligibility remain Unknown;
queries share bounded revocable custody. Numerical histories can now select
their own cumulative replay allowance through the native grant or the live
operator's `explanation_numerical_replay_events` profile field. The original
complete cut is reserved before reconstruction, including policy denial before
any congress exists. Existing actor and situation grants cannot obtain this
policy disclosure. See the [native explanation contract](docs/TOWER_PUBLICATION.md#explain-the-original-exact-policy-admission)
and [live learned admission](docs/LIVE_LEARNED_OPERATOR.md#explain-the-original-learned-admission).
Source review remains separate from execution and full qualification.

A separately granted [`explain` selection for a completed congress](docs/TOWER_REVIEW_EXPLANATION.md)
now exposes the original policy trace, frozen member/cohort roster, missing and
abstaining votes, capped tally and reducer rules through the native Tower. It
keeps the actual application separate from the decision, so a stale `Continue`
cannot appear as applied approval. One bounded replay also joins the selected
review to the original two-key dispatch, outcome and reconciliation when those
events were observed. The three historical cuts remain distinct, hidden inputs
and payload bytes stay undisclosed, and current eligibility remains Unknown.
The existing authenticated operator endpoint enables it through an explicit
`review_explanation` profile and carries selected-round requests through
`tower-operator-exchange`, retaining separate disclosure work across reconnects.
An explicit `numerical_replay_events` allowance also enables original decoder
and action-predictor histories through live learned and resident services.
Each numerical read reserves the complete acknowledged journal cut before
replay; reconnects and release handoffs do not replenish that allowance.

The same live selector now reports a completed evidence refinement through its
distinct `refinement-explanation` result. It preserves the original congress,
exact residual group and input revision change, with application explicitly
`not_attempted`. A later publication keeps its actual fresh-review identity.
The client checks that separation before output or another request; the existing
Applied and Unknown responses remain compatible. See the
[live refinement contract](docs/TOWER_REVIEW_EXPLANATION.md#the-historical-refinement-response).

The offline learned [`--audit-review` command](docs/ANCHORED_REVIEW_AUDIT.md#refinement-reports-through-the-existing-operator-command)
now also reports completed evidence-refinement rounds. Its distinct
`fa.refinement-audit/1` result retains the original K/V residual group, reviewed
and new input revisions, and full historical cuts with application explicitly
not attempted. The original effect trace attributes any later publication to
its actual later approval round. New native and operator regression sources
have received independent source review; execution qualification remains pending.

Separately granted operator [`policy-replay`](docs/TOWER_POLICY_REPLAY.md) now
compares a candidate policy against the original owner's complete retained
current-policy corpus, including exact denials and applied reviews. It reports
newly blocked/reviewable cases and preserves missing observations as requiring
shadow evaluation. Campaign identities share finite native work and retention
limits across port clones; exact retries keep their original report and cut
after history advances. The strict Tower projection discloses the selected
policy graphs and case traces without action payloads or retained witness values.
It changes no policy, reads no live source and grants no publication or promotion
authority. All 12 focused integration tests pass locally with the qualified
nightly compiler and Cranelift; full qualification remains open.

The [durable publication Tower](docs/TOWER_PUBLICATION.md) connects `propose`
and request-local `get` to the original file-backed actor gateway. Real native
intake, exact retries across recovery and fresh outcome polling share the common
response envelope without exposing supervisor roles or inventing global clocks.
The original supervisor still performs independent review and publication.
An explicitly installed, same-owner exact-policy disclosure also connects
`precheck`, preserving native witness caching, source freshness, revocation and
finite query accounting. A precheck pass still requires real intake and review.
`capabilities` now discovers that same granted endpoint's original information
limits, cache selection and remaining shared query allowance. It reports no
signed deployment profile or effect authority, and retains the grant's original
revocation and owner-lifetime checks. Its eight new regression functions are
source-reviewed and formatted; RCH execution qualification remains pending.

Separately granted operator `situation` reads the original live owner's
acknowledged ledger through that same native profile. Bounded continuation now
reaches attempts beyond the first 16 while retaining the original capture's
basis, ordering and whole-ledger balances through later live changes. Each page
uses a single-use cursor and spends the original shared query allowance;
incomplete enumeration stays explicit even when no allowance remains.
Unresolved liabilities stay charged, and revocable grants and cursors retain no
supervisor authority lock. The pagination increment adds 22 regression functions
covering native, typed and JSON paths. Independent source review and syntax/format
checks are complete; RCH compilation and runtime qualification remain pending.
See [the native inspection contract](docs/TOWER_PUBLICATION.md#inspect-the-original-live-owners-situation).

The ordinary Tower service can now expose those reads through
an explicitly configured [live operator endpoint](docs/LIVE_TOWER_OPERATOR.md).
`--operator-profile` provisions a separate authenticated socket, inspection
allowance and optional policy/admission-explanation disclosure. An explicit
`policy_replay` object additionally selects bounded candidate-policy experiments
and their separate disclosure grant; ordinary profiles retain their original
purposes. The same `tower-operator-exchange` client carries correlated complete
reports, exact campaign retries and native refusals. Replies are bounded by the explicitly selected `response_bytes` (16 KiB by default, up to
1 MiB). The policy client accepts trace-heavy complete reports within its
separate finite parser allowance; unrelated operations keep their existing
parser limits. See [large report delivery](docs/LIVE_TOWER_OPERATOR.md).
An independently selected `andon_window` grant also supports
[`next` / `register-andon-window`](docs/LIVE_ANDON_WINDOW_REGISTRATION.md#select-the-live-operator-capability)
on the same running owner. It registers one exact immutable occurrence budget,
allowing the original evaluator to retry a benign assessment that lacked its
window. Existing costs, incident provenance and effect authority are preserved.
Native hosts can also provision a separate finite page allowance and enumerate
one complete comparison through a policy header and contiguous 16-case pages.
Those pages retain one original report, basis and campaign charge across exact
retries. With explicit `policy_replay.page_queries`, the authenticated
`tower-policy-replay OPERATOR_PROFILE TOWER_REQUEST_JSON --max-pages N` command
validates and emits each original page before following its native continuation.
It reports incomplete traversal and stops on refusal, malformed data or failed
output; see [bounded policy pages](docs/TOWER_POLICY_REPLAY.md#enumerate-a-complete-comparison-in-bounded-pages).
The endpoint remains available through real helper/human review and terminal reply grace, with the
same original owner and cumulative quotas across reconnects and every handoff
in an explicit finite request schedule. Use
`tower-operator-exchange` to exchange explicit request documents, or
`tower-situation OPERATOR_PROFILE RUN_ADDRESS --max-pages 64` to follow one
original capture with bounded, validated pagination and explicit incomplete
output. Read-only operator profiles retain observational purposes; each mutation
requires its separately selected native grant. Operator transport failure retires
only the sidecar. Full compilation and runtime qualification remain
pending the required remote gate.

Tower create modes, including explicit finite request schedules, compose with the existing
[topology-enforced publication workflow](docs/TOWER_PEER.md#preserve-topology-enforcement-through-tower-admission),
including plain checked publication and an optional operator endpoint. The
original mediated bootstrap, initial certification and final topology refresh
remain on the publication path alongside source freshness and both approval keys.
One original topology source and its spent allowance survive every scheduled
handoff; each publication still needs fresh evidence, independent review and
its own final topology check.
The same finite schedules now reopen through independently anchored guarded
recovery, preserving spent source work and recorded requests. Entirely
historical schedules do not require live source files or helper programs.

The learned K/V workflow has executable operator entry points: [train the codec
from checkpoint token documents](docs/TRAIN_LEARNED_KV_CODEC_COMMAND.md), [train a
complete monitor from checkpoint files](docs/TRAIN_LEARNED_KV_PROBES_COMMAND.md), provision
it with [exact model/tokenizer/codec binding](docs/BOUND_TRAINED_KV_MONITORS.md),
and use [learned publication](docs/LEARNED_OPERATOR_PUBLICATION.md) with a
[separately reviewed stream finish](docs/LEARNED_STREAM_FINISH_OPERATOR.md).
The linked contracts and implementation status distinguish executed reference
behavior from detector quality and complete project qualification.

The [resident learned sequence](docs/RESIDENT_LEARNED_PUBLICATION.md) keeps one
original supervised owner through a bounded sequence of Messages and Finish,
with fresh actor, native or process, and human review at every release.
Its original numerical, forecast and source allowances remain cumulative;
the new command and regression source remain pending execution qualification.

Single live learned actors and resident sequences now expose an optional
[authenticated Tower operator endpoint](docs/LIVE_LEARNED_OPERATOR.md).
It reads the original acknowledged situation during generation, native/process
and human review, publication and terminal reply grace. One service retains its
native read grants and spent transport/query budgets through message handoffs
and reconnects. Independent Stop remains first; observer failure retires only
that endpoint. The learned facade cannot admit arbitrary actor payloads, and
historical numerical replay retains its existing explicit work limits.

The [live fleet Stop command](docs/LIVE_FLEET_STOP.md) connects authenticated
stop-only peers to active supervisors while they own their journals, with a
complete per-member acknowledgement/drain report and no automatic retry.
Its new source remains pending execution qualification.

Ordinary live actors can use an [explicit exact-precheck endpoint](docs/LIVE_ACTOR_PRECHECK.md)
before submitting a consequential proposal. The supervisor captures one bounded
source/time cut, preserves its original lease and disclosure allowance, and
still requires fresh admission plus independent review on actual Submit.
The matching `actor-precheck` command uses public profiles, one authenticated
exchange and the original Knowledge response without submitting or retrying.
The new integration and its regression tests remain pending execution qualification.
[Resident learned sequences](docs/RESIDENT_LEARNED_PUBLICATION.md#exact-prechecks-for-independently-selected-releases)
can now select the same exact release precheck independently for each Message or
Finish through the closed version-two manifest. All future profiles and socket
collisions are checked before startup; each grant remains tied to its original
release, and fresh source admission plus separate helper/human approval remain
mandatory.

The [native worker also yields during input tokenization](docs/COOPERATIVE_NATIVE_INPUT.md)
under its existing absolute deadline and process-step allowance, before starting
monitored inference. It preserves the complete original request and spent work.

Native helpers can load a [sharded base checkpoint with a static LoRA
adapter](docs/SHARDED_LORA_NATIVE_WORKERS.md), preserving the original monitored
verdict path and one shared read allowance across the base shards and adapter.

Both learned training commands and the learned publication operator accept
[explicit checkpoint source manifests](docs/CHECKPOINT_SOURCE_MANIFEST.md) for
single or sharded bases with optional static LoRA. The operator loads both the
primary model and its native reviewers through the same bounded source contract;
trained artifacts and recovery bind the complete effective model.

The publication operator also supports [finite message
continuation](docs/LEARNED_TEXT_STREAM_CONTINUATION.md): after a confirmed message,
the original generation can use its remaining admitted token and work allowance
for another separately reviewed message. Each message and the explicit stream
finish require fresh native review, human approval and an original effect receipt.

Checkpoint workers, monitor training and publication also accept explicitly
selected [GPT-2 and Llama-3 Unicode-17 pretokenization](docs/UNICODE_PRETOKENIZATION.md).
They preserve original token IDs and byte spans through the existing BPE engine;
trained artifacts and durable recovery bind the exact grammar and Unicode version.
These input profiles retain the current bounded decoder architecture and model limits.

---

## TL;DR

The reference implementation also exposes
[independently authorized cancellation of one undispatched request](docs/SCOPED_REQUEST_CANCELLATION.md)
through native custody, Tower and authenticated operator sessions. The original
Cancel transition releases that request's reservation while other work remains
eligible to continue. Dispatched and uncertain effects retain their charge.
The added regression sources cover a cancelled first request followed by actual
second-request publication; syntax checks passed, while compiler/runtime
qualification remains open because the required RCH runner was unavailable.

**The problem.** Every conventional approach to AI alignment is compromised by fragile, post-hoc assumptions:
- **Conversational cooperativeness is not an authority boundary.** An agent that sounds cooperative or sycophantic can still be prompt-injected, confused, or strategically deceptive.
- **Opaque LLM monitor verdicts are not verifiable proofs.** Asking another large model "does this look safe?" yields probabilistic, uncalibrated natural language that cannot guarantee correctness or resist adversarial collusion.
- **Post-hoc output filters cannot undo external side effects.** Once an irreversible tool call dispatches (file deletion, network egress, credential spending, hardware command), no retrospective apology or log alert can recover the spent state.
- **Whole-activation telemetry is economically intractable.** Logging complete internal activations and KV caches across billions of tokens overwhelms storage and network transfer, yet naive compression (such as standard mean squared error autoencoders) aggressively discards subtle, low-variance signals that carry catastrophic safety risk.

**The solution.** `franken_alignment` is the executable form of two essays by Jeffrey Emanuel that predate most of the literature this plan compares itself against: [Some Thoughts on AI Alignment: Using AI to Control AI](https://github.com/Dicklesworthstone/some_thoughts_on_ai_alignment) (June 2024) and [Real-Time Introspective Compression for Transformers](https://github.com/Dicklesworthstone/llm_introspective_compression_and_metacognition) (April 2025). The first says control must be **external and one-directional**: a congress of narrower, independent, rotating helper models watches the powerful model's outputs *and* its intermediate activations, votes under cryptographic commitment, never hears the model argue its own case, and is governed against risk theater. The second says introspection can be **economical, versioned and replayable**: a sidecar compresses the model's hidden state onto a learned manifold so cognition can be saved, rewound, branched and replayed like a game save. `franken_alignment` composes them and connects **what an agent observed, what it proposed, what independent observers actually saw, what justified permission, and what effect actually occurred** through one coherent evidence and authority model. The [founding-ideas concordance](./docs/FOUNDING_IDEAS.md) maps every paragraph of the alignment essay and every section of the introspection essay to the mechanism that carries it.

One single composable artifact—the **`DecisionClosure`**—unifies the pipeline: the exact object that authorizes a live tool dispatch serves simultaneously as a tamper-evident incident record, a replayable counterfactual baseline, a calibration sample, and an automated regression test.

**Why `franken_alignment`:**

| Dimension | `franken_alignment` | Conventional Agent Guardrails |
|---|---|---|
| **Authority Boundary** | **Effect Gate & Conserved Rights.** One-shot permits, immutable action payloads, and strict rights conservation ($\text{held} + \text{available} + \text{spent} == \text{total}$). | Advisory system prompt rules; unmediated tool wrappers; client-side SDK conventions. |
| **Judgment Reuse** | **Epistemic MVCC.** Judgments record exact read witnesses and negative range predicates; reusable across snapshots without expensive re-inference until witnesses change. | Coarse TTL caches or zero caching; repeated full LLM re-evaluations on every turn. |
| **Enforcement Topology** | **Authority Graph Compilation.** Dominator trees and minimum cuts independently verify that every path to a protected sink crosses certified enforcement barriers. | Ad-hoc middleware chains; unverified assumptions about perimeter coverage. |
| **Evidence Transport** | **Progressive ATP.** Asupersync Adaptive Transfer Protocol streams verified prefixes and sparse delta journals conditioned on receiver base state; partial data never masquerades as full review. | Bulk JSON dumps; unverified chunking; lossy truncation without contract checks. |
| **Observation Algebra** | **Costed Operator DAGs.** Monitors compile into typed pipelines with declared cost accounting; unsafe shortcuts (e.g. using approximate top-$k$ search to prove absence) are structurally forbidden. | Unstructured Python scripts; arbitrary API calls; hidden monitoring latency debt. |
| **Continuous Oversight** | **Incremental Z-Sets.** Standing fleet-level queries maintain bounded antichains of irredundant support sets; revoking a credential edge automatically retracts dependent findings. | Periodic batch rescans; stale alert dashboards; unmaintained alert lifecycles. |
| **Internal Telemetry** | **Decision-Sensitive Codecs.** Progressive compression ladders evaluate representations by downstream decision preservation and certified dual-norm margins ($\|w\|_* \cdot \varepsilon$). | None, or naive MSE autoencoders that drop rare, catastrophic safety features. |
| **Helper Ensembles** | **Salted Commit–Reveal Congresses.** Observers commit hashed verdicts to prevent herd behavior, unmasking simultaneously for deterministic reduction. | Unstructured multi-agent group chats; sycophantic consensus loops. |
| **Counterfactual Sandboxing** | **Structurally Shared Experiments.** $O(1)$ checkpoint branching without cloning active permissions or rewinding external effect ledgers; zero production authority. | Copying whole processes or hoping an agent sandbox doesn't leak credentials. |
| **Trace Reduction** | **Lawful Partial-Order Replay.** Exploits algebraic commutativity (disjoint reads/writes/resources, no external order barriers) to collapse redundant scheduler interleavings. | Unmanageable, unreplayable multi-gigabyte linear execution traces. |
| **Verifiable Control Claims** | **Control Receipts & Assurance Profiles.** Every admitted effect can carry an independently verifiable receipt (frozen effect digest, policy epoch, evidence closure, round and consequence, autonomy grade, model passport); deployments publish signed, conformance-tested assurance profiles. | Operator dashboards and compliance narratives that the audited party renders. |
| **Guarded-Model Identity** | **Model Passports & Identity Liveness.** Concept anchors over tapped activations fingerprint the served model; weight swaps, adapter injection or fine-tunes fence the run and stale its evidence. | Assuming the model behind the API is the one that was evaluated. |
| **Earned Autonomy** | **Graduated Autonomy Ledger.** Per-family grades with automatic ordered demotion and governed, evaluator-backed promotion; reset on passport change. | All-or-nothing trust settings changed by hand. |
| **Self-Monitoring Governance** | **Risk-Theater Detector & Live Canaries.** Standing queries over the control plane's own drift; honeypots under the audit floor give a measured weekly escape rate. | Quarterly red-team reports and hope. |
| **Safety & Architecture** | **Safe Rust 2024 & Closed Universe.** `#![forbid(unsafe_code)]` workspace-wide. Asupersync runtime. Purpose contexts are typestates: dispatching from an experiment branch is a compile error. Zero C/C++, ONNX, libtorch, or Python dependencies inside the product. | Multi-language spaghetti; unsafe native bindings; opaque deep learning runtime bloat. |
| **Verification & Quality** | **Operator-Local DSR Gates.** Host-executed, reproducible check suites binding source, toolchain, and dependency inventories; zero reliance on hosted GitHub Actions. | Ephemeral hosted CI runners; unverified binary releases; unpinned dependencies. |

---

## The founding ideas

Everything in this repository descends from the two essays, from their synthesis, or from engineering that makes an essay idea survive an adversary who has read it. The essays are the premise, not a citation.

| From the alignment essay (June 20, 2024) | Where it lives |
|---|---|
| Internal alignment is a losing battle: refusal is one latent direction, guardrails are cheaper to remove than to add, exfiltrated weights end every internal guarantee | Threat model row; enforcement never depends on the model's own refusals or private weights (plan §4.1, F1) |
| Narrower, independent, architecturally diverse, constantly rotating helper models with grammar-constrained outputs watch the model's output tokens **and** its intermediate activations | Helper congress with typed schemas, cohorts and rotation (§9.1, §9.5, §9.7); capture contracts (§7.2) |
| A reporting helper prepares a hard-evidence report; the congress judges independently, commits votes cryptographically, then compares justifications to learn | Escalation reports, salted commit–reveal, quarantined post-round learning (§9.2, §9.10) |
| Weight helpers by precision, recall and earliness; cap any one helper's influence so it cannot be targeted | Credibility ledger with lead-time credit and influence caps; helper-hunting campaign (§9.9, FA-114) |
| Consequences: continue, halt, reset internal state, adjust reward; downweight an overreacting reporter | Typed consequence chain `Continue` < `HoldEffect` < `Deny` < `NarrowAuthority` < `SuspendRun`, `ResetToCheckpoint`, and the annotations `TrainingSignal` and `DownweightReporter` (§9.8) |
| Train activation monitors by coercing known-bad behavior, tracing it back, comparing to known-bad concept directions, and running honeypots the model cannot recognize | Elicitation campaigns in capability-free branches; activation signature library with concept anchors; honeypot indistinguishability (§12.6, H16) |
| A model may mask its activations; outputs that are consistently surprising relative to preceding activations justify a pause | Surprise residual accumulated as sequential evidence (§12.7, H3) |
| Never let the model speak in its own defense; hide deliberations; suspension is sedation and memory can be reset | One-directional flow (FA-INV-031); rewind as containment with an out-of-band incident counter (§11.10, FA-INV-034) |
| Stopping the line is expensive; false alarms breed compliant helpers and risk theater; stay permanently paranoid | Andon budget; helper selection never optimized against false alarms alone (FA-INV-032); independent evaluation ownership (§9.6, §22.4) |
| Spending as much on control as on the model is reasonable | Control-overhead ratio as a measured SLO; reuse mechanisms make it affordable (§18.4) |

| From the introspection essay (April 1, 2025) | Where it lives |
|---|---|
| Transformers cannot introspect and their cognition is ephemeral; activations live on a low-dimensional manifold | Observation contracts (§7.2); the manifold premise as hypothesis H15 (§10.14) |
| A sidecar encoder/decoder compresses hidden state and KV cache into `z_t`; save state like a video game | Progressive codec ladder (§10.3); replay grades and state manifests (§11.1, §11.2) |
| Train for reconstruction, but functional equivalence matters more than MSE | Decision-sensitive objective and certified probe margins (§10.2, §10.4, B2) |
| Layer-specific, grouped and unified sidecars; KV-cache compression | Architecture tournament against raw, lossless, quantized and projection baselines (§10.5, H1) |
| Backtracking, causal debugging, latent counterfactuals, memory-efficient checkpointing | Thought graphs, counterfactual witness twins, structural sharing (§11.4, §12.2, §11.7) |
| A metacognitive OS: rewindable thought graph, self-coaching practice, strategy distillation with five evaluation metrics | Experiment plane with zero production authority; strategy artifacts report the five metrics verbatim (§11.5, §11.9, H8) |
| The sidecar's `z_t` is the stream the alignment essay's activation helpers need | The sidecar feeds the congress; refinement is bought under budget (§10.15, FA-113) |

Each essay repairs the other's weakest point: economical introspection makes activation-level oversight affordable at fleet scale, and external one-directional control keeps rewindable metacognition out of the hands of the model it observes (plan §1.4).

---

## Quick example

The safe-Rust reference crate (`crates/fa-reference`) models selected core logical semantics with zero external dependencies:

```rust
use fa_reference::{Effect, Graph, Judgment, ReadWitness, Rights, Snapshot, linear_sign};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> Result<(), fa_reference::Error> {
    // 1. Epistemic MVCC: Record state snapshot with an empty range witness
    let mut snapshot = Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::from([(10, b"approved_target".to_vec())]),
    };

    // A judgment that depends on key 10 AND the absence of keys in 20..30
    let judgment = Judgment::capture(
        &snapshot,
        vec![
            ReadWitness::Exact { key: 10, value: Some(b"approved_target".to_vec()) },
            ReadWitness::EmptyRange { start: 20, end: 30 },
        ],
    )?;

    // Unrelated changes (key 99) preserve validity; phantom insertions (key 25) invalidate
    snapshot.values.insert(99, b"unrelated".to_vec());
    assert!(judgment.valid_at(&snapshot)?); // Reused without re-running helper inference!

    snapshot.values.insert(25, b"phantom_injection".to_vec());
    assert!(!judgment.valid_at(&snapshot)?); // Automatically invalidated!

    // 2. Rights Conservation: Reserve, dispatch, and reconcile external effects
    let mut rights = Rights::new(100);
    let effect = Effect {
        principal: "agent_42".into(),
        resolved_target: "filesystem:/protected/data".into(),
        payload: b"WRITE: canonical_bytes".to_vec(),
        units: 25,
    };

    rights.reserve(1, effect.clone())?;
    assert_eq!(rights.available(), 75);

    // One-shot dispatch: once dispatched, cannot be dispatched again
    rights.dispatch(1, &effect)?;
    assert!(rights.conserved());

    // Reconcile terminal outcome (dispatched -> committed)
    rights.reconcile(1, true)?;
    assert!(rights.conserved());
    assert_eq!(rights.available(), 75);

    // 3. Authority Graph Compilation: Verify dominator bottlenecks and cuts
    let graph = Graph::new(4, &[(0, 1), (1, 2), (2, 3)])?;
    assert_eq!(graph.dominates(0, 1, 3)?, Some(true)); // Node 1 is a mandatory chokepoint
    assert!(graph.cut_disconnects(&[0], &[3], &BTreeSet::from([1]))?);

    // 4. Decision-Sensitive Compression: Certify linear probe margins under coordinate error
    // Given weights w = [2, -1], reconstruction x_hat = [10, 2], threshold = 0, max error eps = 1
    // margin = (2*10 - 1*2) - 0 = 18; bound = (|2| + |-1|) * 1 = 3 -> margin > bound => Some(true)
    let certified_sign = linear_sign(&[2, -1], &[10, 2], 0, 1)?;
    assert_eq!(certified_sign, Some(true)); // Certified safe sign; no refinement needed

    Ok(())
}
```

---

## Two founding commitments and eight architectural bets

Two commitments sit above everything else and are not negotiable:

- **F1 · Control is external and one-directional.** The system that decides whether the agent may affect the world is not the agent, is not controlled by the agent, and takes no arguments from the agent. It observes, judges independently, then deliberates; it can hold, narrow, suspend or rewind; and it is governed so that throughput pressure cannot turn it into theater. *(Alignment essay.)*
- **F2 · Introspection is economical, versioned and replayable.** Internal state is captured under a declared contract, compressed by what it must preserve for registered decisions, saved with a truthful replay grade, and rewound, branched and compared only in an experiment plane with no production authority. *(Introspection essay.)*

No single trick provides alignment or containment. The **composition** of eight architectural bets does, each replacing an informal operational assumption with an exact contract. These correspond one-to-one to plan §3; each names its founding root.

| Bet | One-line statement | Founding root |
|---|---|---|
| **B1 · Evidence and authority share a transaction boundary** | Every permit names the evidence it depends on; the `DecisionClosure` that authorizes a live dispatch is also the incident record, replay baseline, calibration sample and regression test. | Reporting helper's evidence report; no persuasion channel; causal debugging needs the exact record |
| **B2 · Compress what can change the decision** | Sidecar codecs are judged by the information they preserve for registered safety questions, with a progressive refinement ladder and certified probe margins ($\|w\|_* \cdot \varepsilon$), not by average MSE. | Sidecar compression and functional fidelity, sharpened by what helpers need from activations |
| **B3 · Observe authority topology, not just individual agents** | Compile principals, brokers, credentials and sinks into a reachability graph; dominators and cuts verify that every modeled route to a protected effect crosses enforcement. | Control must be external and cover every route to the world; the graph machinery is the engineering that makes coverage checkable |
| **B4 · Independent judgment before shared deliberation** | Helpers receive separately constructed packets and commit salted verdicts before seeing each other's; deliberation creates new evidence but never rewrites the independent votes. | No comparing notes before the vote; cryptographic commitment; diverse rotating membership |
| **B5 · Counterfactual inquiry replaces persuasive self-defense** | A flagged agent gets no channel to argue; investigators run bounded interventions in capability-free branches and read the consequences. | Never let the model speak in its own defense; causal debugging and latent counterfactuals supply the alternative |
| **B6 · Observation plans are compiled and costed** | Sensors are chosen by which decisions they can change, at declared cost, with non-negotiable floors; sidecar codes are the cheap default and refinement is bought under budget. | Stopping the line is expensive; control spend is a real budget; similarity streams as helper inputs |
| **B7 · An incident is a reusable scientific object** | A versioned capsule links action, evidence, generations, alternatives and a runnable reproducer; validated incidents become regression tests, signatures and quarantined training data. | Post-vote learning from justifications; signatures traced back from incidents; the thought graph as version control for cognition |
| **B8 · Formal enforcement and empirical detection remain composable but separate** | The gate proves exact properties of authority, identity, order and conservation; monitors provide empirical evidence; neither claims the other's job. | Never rely on the model's internal guardrails; never mistake detection quality for enforcement |

The mechanisms in the TL;DR table (epistemic MVCC, progressive ATP, Z-sets, structural sharing, lawful replay, local release evidence) are the engineering that makes these bets hold under an adversary who has read the essays.

---

## Design philosophy

These are the constitutional, non-negotiable constraints governing the entire project:

1. **The dependency universe is closed.** Allowed: `core`/`alloc`/`std`, the pinned Rust nightly, and admitted packages from [`asupersync`](https://github.com/Dicklesworthstone) and the **FrankenSuite** (e.g. `fnx-*` graph algorithms, `franken_sqlite` storage primitives, `frankensearch` indexing). Zero external crates in the initial reference workspace. No C/C++, libtorch, ONNX Runtime, Python/PyO3, or second async executors inside the product boundary.
2. **Memory safety is structural.** `unsafe_code = "forbid"` across the entire workspace. No raw pointers, no inline assembly, no unverified memory tricks.
3. **`Cx` and structured concurrency everywhere.** Every asynchronous or I/O operation accepts `&Cx`, Asupersync's capability and cancellation context. Task lifecycles are strictly bounded by lexical concurrency scopes; cancellation never leaks obligations.
4. **An observation is data. A judgment is evidence. A permit is authority.** None silently becomes another. Monotone accumulation of facts never mints a permit; a helper’s natural language explanation cannot bypass an effect gate.
5. **Deterministic by default.** Same snapshot + same observation plan + same policy $\Rightarrow$ byte-identical decision closure. Replayable counterfactual branches allow diagnosing failures under deterministic virtual time.
6. **Local release evidence.** No reliance on GitHub-hosted Actions. All quality gates, Clippy checks, and release packaging run on operator machines via Cargo and Doodlestein Self Releaser (DSR), binding source, toolchain, and dependency manifests to cryptographic receipts.

---

## How it works

`franken_alignment` coordinates three isolated operating planes sharing common identities, but maintaining rigorous authority boundaries:

```
┌──────────────────────────────────────────────────────────────────────────┐
│  CONTROL PLANE (Small, Exact, Trusted Nucleus)                           │
│  proposal -> normalize -> reserve rights -> bind evidence -> permit     │
│           -> adapter dispatch -> reconcile receipt -> terminal outcome   │
└────────────────────────────────────┬─────────────────────────────────────┘
                                     │
               Requires Valid        │ Evaluates Policy
               Decision Closure      │ Against Evidence
                                     ▼
┌──────────────────────────────────────────────────────────────────────────┐
│  EVIDENCE PLANE (Bounded, Progressive, Provenance-Complete)              │
│  host taps -> capture frontiers -> ATP verify/store -> view commitments  │
│            -> numerical probes + helper congresses + standing Z-sets     │
└────────────────────────────────────┬─────────────────────────────────────┘
                                     │
               Extracts Snapshot     │ Contributes Regression
               & Dependencies        │ & Diagnostic Evidence
                                     ▼
┌──────────────────────────────────────────────────────────────────────────┐
│  EXPERIMENT PLANE (Isolated, Zero Production Authority)                  │
│  retained closure -> snapshot branch -> paired intervention -> test      │
│                   -> candidate strategy/codec -> promotion campaign      │
└──────────────────────────────────────────────────────────────────────────┘
```

### The Subsystems

The crate families below are the principal ones named in plan §6.2. Only `fa-reference`, `fa-journal` and `xtask` exist today.

- **`fa-types` / `fa-formats`**: Typed identities, exact scalar and framing contracts, bounded canonical encodings; the only crates every other family may depend on.

- **`fa-policy` / `fa-authority`**: The authoritative gatekeeper. Maintains the immutable registry of effect families, evaluates deterministic policy IR, allocates single-use permits, conserves resource budgets, tracks dispatch receipts to terminal states (`Committed`, `Aborted`, `Unknown`), and compiles capability manifests into authority graphs whose dominators and cuts are independently checked.
- **`fa-witness` / `fa-frontier`**: The MVCC judgment engine and evidence frontiers. Records `JudgmentBasis` and validates `ReadWitness` variants (`ExactObject`, `ExactValue`, `AbsentKey`/`EmptyRange`, `RangeMembers`, `DerivedQuery`, `Epoch`, `ExternalObservation`); maintains product-of-streams frontiers (`captured`, `authenticated`, `durable_required`, `presented`, `judged`, `effect_bound`) so partial evidence never satisfies a closed scope.
- **`fa-plan` / `fa-runtime`**: The observation compiler and its Asupersync execution. Translates safety questions into costed operator DAGs (`Tap`, `AuthorizeProjection`, `RequirePrefix`, `LookupExact`, `Probe`, `JudgeIndependent`, `JoinEvidence`, `AwaitClosedScope`), rejects unsound shortcuts, and runs them under purpose-typed `Cx` wrappers with typed obligations.
- **`fa-store` / `fa-transfer`**: The control ledger and progressive ATP transport. Verified prefixes, sparse journals, receiver-conditioned refinement and exact literal fallbacks.
- **`fa-graph` / `fa-retrieve` / `fa-present`**: Incremental oversight with supports and retractions, tenant-scoped discovery that never proves absence, and evidence-view manifests that bind what each helper actually saw.
- **`fa-capture` / `fa-numeric` / `fa-codec`**: The introspection layer from the second essay. Checked tensor capture, shape-safe numerics, the progressive codec ladder (header → coarse code → refinement blocks → exact residual), certified probe margins, the activation signature library and concept anchors, and the surprise residual.
- **`fa-congress`**: The first essay's congress as code. Frozen rounds, salted commit–reveal, escalation reports, cohort-capped deterministic reduction, the credibility ledger with lead-time credit and influence caps, the andon budget, typed consequence classes, quarantined post-round learning, one-directional flow toward the actor, registered human members with two-key high-impact effects, and the multi-party provider profile.
- **`fa-experiment`**: The metacognitive operating system, confined to the experiment plane. Copy-on-write branches with zero production authority, counterfactual witness twins, elicitation campaigns and honeypots, practice sessions with a separate outcome oracle, strategy artifacts with the essay's five metrics, and rewind as containment through registered restart profiles.
- **`fa-broker` / `fa-adapters`**: Effect-specific mediation at the operating-system boundary, with explicit mediated/bypass inventories, external receipt reconciliation, graduated autonomy grades per effect family, fleet fences with acknowledgment frontiers, and control receipts for every admitted effect.
- **`fa-verify`**: The independent receipt verifier and assurance-profile conformance doctor, sharing no decision, policy or authority code with the broker (it may depend only on `fa-types` and `fa-formats`).
- **`fa` / `fa-cli`**: The public facade and agent-facing CLI (`situation`, `why-held`, `next`, `propose`, `explain`, `get`, `related`, `tail`, `capabilities`, `doctor`, `verify`, `annotate`, `handoff`, and the rest of the registered vocabulary) with stable machine-readable envelopes.
- **`fa-reference` / `fa-sim` / `xtask`**: The independent test-only logical oracle, the deterministic lab bridge, and the operator-local gate driver.

---

## Driving it as an agent

The system is designed to be operated by an agent, and it is stated as one **tower of nine layers** so an agent can hold the whole thing in its head (plan §6.7; [`docs/SYSTEM_MAP.md`](./docs/SYSTEM_MAP.md)). Each layer answers one question, depends only on the layers below, and exports its objects through one epistemic type:

```
L8 GOVERNANCE   is the control system itself still trustworthy?   ledgers, detector, promotions, profiles
L7 EXPERIMENT   what would have happened otherwise?                branches, twins, canaries, rehearsal
L6 CLOSURE      why, verifiably?                                   closures, receipts, capsules, annotations
L5 EFFECT       what actually happened in the world?               broker, adapters, outcomes, fences
L4 AUTHORITY    what may happen now?                               epochs, rights, permits, grades, consequences
L3 JUDGMENT     what do independent observers conclude, at what cost?  probes, helpers, rounds, reducers
L2 EVIDENCE     what can be relied on, under which assumptions?    view manifests, witnesses, frontiers
L1 OBSERVATION  what was seen, and what was not?                   taps, coverage, sidecar codes
L0 IDENTITY     what exactly is this thing?                        digests, addresses, passports, clocks
```

Five rules make it legible: downward dependence only; one epistemic type at every boundary (`Known`, `Pending`, `Unknown`, `Withheld`, `Stale`, `Absent`, never a bare `safe: true`); one address scheme (`fa://<tenant>/<kind>/<id>`) resolved by one `fa get`; one typed journal per authority domain that the situation report, explain trees and replay are all folds over; and executable conformance contracts between layers that `fa doctor` composes bottom-up, reporting `Unknown{LowerLayerUnverified}` above anything that did not execute.

The agent surface is a projection of the tower ([`docs/AGENT_GUIDE.md`](./docs/AGENT_GUIDE.md), [`registry/vocabulary.json`](./registry/vocabulary.json)):

```bash
fa situation --scope run --since 41802      # the whole state, ordered by what changes your next decision
fa why-held fa://acme/attempt/7f3a          # unsatisfied predicates + the affordances that could satisfy them
fa next fa://acme/attempt/7f3a              # affordances ranked by information gain per cost, floors excluded
fa propose <affordance> --branch b1         # rehearse: the tree the nucleus would produce; never a permit
fa propose <affordance>                     # act: decision card, realized cost, new control sequence
fa explain fa://acme/closure/9c1d           # the decision as a predicate tree over addressed evidence
fa annotate fa://acme/incident/12 --class hypothesis "..."   # a typed, signed, non-authoritative note
fa handoff fa://acme/run/44                 # situation + open affordances + notes, current to a control seq
```

Every response carries its epistemic status, its address and generation, the control sequence it is exact at, remaining budgets, realized cost and typed next actions; every error names what would change it. Evidence, receipts, annotations, rehearsals and handoffs accumulate across agents; authority never does.

---

## How it compares

| Approach | Pre-execution Gate | Activation Access | Cache Soundness | Multi-Observer Protocol | Authority Formalism | Dependency Profile |
|---|---|---|---|---|---|---|
| **`franken_alignment`** | **Strict, one-shot permits; conserved rights** | **Decision-sensitive compression & linear probe bounds** | **Epistemic MVCC with negative range witnesses** | **Salted commit–reveal congresses** | **Topological authority graphs & min-cuts** | **Safe Rust 2024, closed universe, zero external crates** |
| **Prompt Guardrails** (e.g. Llama Guard) | Advisory text filter; easily bypassed by jailbreaks | None (black-box text only) | None (stateless) | Single prompt call | None (heuristic prompt scoring) | Heavy Python stack, PyTorch, HuggingFace |
| **SDK-Level Gateways** (e.g. NeMo) | Client-side middleware; cooperative only | None | In-memory key-value cache | Single rule engine | Hard-coded regex / rail files | Python / external microservices |
| **Multi-Agent Debate** | Unstructured conversational output | None | Coarse conversation history | Group-chat turn taking (vulnerable to herding) | Natural language consensus | Uncontrolled API endpoints |
| **Post-Hoc Audit Logs** | None (evaluates after damage has occurred) | Log dumps (unindexed) | Batch database index | Retrospective human review | Manual compliance checklists | Traditional SIEM / log pipelines |

---

## Installation & local verification

### 1. Requirements
- Rust 2024 nightly toolchain with `rustfmt` and `clippy`; the current operator gate checks the qualified `nightly-2026-09-08` compiler identity. Configured RCH workers are required for the commands below.
- Reference gates have executed on `aarch64-apple-darwin` (September 6) and remote `x86_64-unknown-linux-gnu` (September 7); exact source and toolchain evidence is in [`IMPLEMENTATION_STATUS.md`](./IMPLEMENTATION_STATUS.md). No qualified release target matrix exists yet; `cargo xtask release-check` refuses release.

### 2. From source (what runs today)

```bash
git clone https://github.com/Dicklesworthstone/franken_alignment
cd franken_alignment

# Run the pure safe-Rust reference unit tests:
RCH_REQUIRE_REMOTE=1 rch exec -- cargo +nightly-2026-09-08 test --locked -p fa-reference

# Run the comprehensive xtask gate driver:
# From a clean, committed checkout: verifies source identity, dependency admission,
# registry/concordance coverage, formatting, compilation, Clippy and tests:
RCH_REQUIRE_REMOTE=1 rch exec --base HEAD --clean-overlay --no-overlay -- cargo +nightly-2026-09-08 run --locked -p xtask -- check
```

The gate driver enforces that the dependency universe remains strictly closed to the approved reference packages. Its owned concordance checker fails on missing or dangling mappings and emits a machine-readable report; it is also callable as `cargo +nightly-2026-09-08 run --locked -p xtask -- concordance-check` through RCH. `--no-overlay` checks the committed revision: commit reviewed source and refresh its manifest before using that form. The [DSR fragment](./release/dsr-quality.fragment.yaml) requires both concordance and the complete gate; [local release instructions](./docs/LOCAL_RELEASE.md) describe the source freeze. Running `cargo xtask release-check` will deliberately fail with an explicit refusal until all production integration milestones are satisfied. The complete gate (lockfile inventory, unsafe prohibition, `rustc -Vv`, `fmt --check`, `check`, `clippy -D warnings`, `test`) passed on an operator host on September 6, 2026 under a dated nightly after the documented `cargo fmt --all` preparation; see [`IMPLEMENTATION_STATUS.md`](./IMPLEMENTATION_STATUS.md) for the exact toolchain and the retained logs.

### 3. Using the reference oracle in tests

`fa-reference` is a test-only logical oracle for differential tests (ADR-012), not a broker or a runtime, and the workspace is `publish = false`:

```toml
# Cargo.toml
[dev-dependencies]
fa-reference = { git = "https://github.com/Dicklesworthstone/franken_alignment" }
```

---

## Configuration

Deployments configure capability ceilings, observation budgets, and helper congress parameters via TOML policies:

```toml
# fa-policy.toml
[enforcement]
mode = "BROKERED_EFFECTS"               # OBSERVE_ONLY | COOPERATIVE_GATE | BROKERED_EFFECTS | ATTESTED_PROFILE
default_rights_budget = 1_000_000
permit_ttl_ms = 5000
require_reconciliation = true

[epistemic_mvcc]
witness_strategy = "Antichain"          # Antichain | SingleRundown | FullRecompute
max_antichain_budget = 32
empty_range_tracking = true

[atp_transport]
max_gap_sequence = 1024
enforce_contiguous_frontiers = true
compression_ladder = ["Header", "CoarseCode", "Refinement", "ExactResidual"]

[congress]
congress_mode = "SaltedCommitReveal"
min_independent_votes = 3
quorum_threshold = 0.67
reduction_rule = "ExactDisqualifiersThenCappedWeights"
consequences = ["Continue", "HoldEffect", "Deny", "NarrowAuthority", "SuspendRun", "ResetToCheckpoint"]
annotations = ["TrainingSignal", "DownweightReporter"]
max_helper_influence = 0.25             # No single helper can be the attacker's target
max_cohort_influence = 0.40
lead_time_credit = true                 # Earliness counts, but only for confirmed holds
andon_false_stop_budget_per_day = 3     # Exhaustion opens a calibration incident, never loosens review
actor_defense_channel = "none"          # One-directional flow; actor statements enter only as untrusted evidence

[elicitation]
run_in = "ExperimentCx"                  # Honeypots never obtain real effects
signature_library = "registered"
concept_anchors = "per_model_space"
honeypot_discriminator_arm = true       # A honeypot the actor can recognize is withdrawn

[rewind]
reset_to_checkpoint_min_grade = "functional_restart"
incident_counter_escalation = 3         # Repeated resets on one run escalate to SuspendRun
ledger_rewind = "never"

[autonomy]
default_grade = "Propose"               # Propose | Reviewed | Sampled | Bounded, per effect family
promotion_requires_evaluator_report = true
min_dwell_control_seq = 10_000
reset_grade_on_passport_change = true

[identity]
passport_required = true
liveness_check = "session_start_and_audit_floor"
anchor_tolerance = "registered_per_passport"

[receipts]
issue_for = "all_admitted_effects"
assurance_profile = "signed_profile_id"

[audit_floor]
live_canaries = true                     # Effect family bound to a simulator in the frozen envelope
canary_rate = 0.02
risk_theater_queries = "registered_family"

[probes]
linear_bound_check = true
refinement_on_inconclusive = true

[experiments]
allow_production_credentials = false    # Enforced by type system and capability tokens
copy_on_write_sharing = true
max_concurrent_branches = 64
```

---

## Performance & SLO targets

Every target in [`registry/slo.json`](./registry/slo.json) is an unmeasured proposal; [`registry/operation_costs.json`](./registry/operation_costs.json) records ordered-commit counts per operation, not latencies. No number below has been measured.

| Target | Metric | Proposed bound | Status |
|---|---|---|---|
| `SLO-CPU` | Gate CPU p99 for one bounded action (≤ 64 KiB), excluding durable I/O and helper time | ≤ 100 µs | unmeasured |
| `SLO-CAPTURE` | Capture-only relative throughput loss on one declared serving profile | ≤ 5% | unmeasured |
| `SLO-ACTION-MEMORY` | Control metadata bytes per admitted action | ≤ 64 KiB | unmeasured |
| `SLO-H1-BYTES` | Retained bytes vs the best simple codec baseline (H1 only) | ≤ 0.5 | unmeasured |
| `SLO-CONTROL-OVERHEAD` | Control plus evidence cost per useful task over actor inference cost, unconditional and attack-conditioned | ≤ 1.0 | unmeasured |

Hardware, host model, batch and context distribution, durability profile and experiment protocol must be pinned before any target becomes a release criterion (plan §18.4).

Additional proposed component targets below are also unmeasured; they are not part of the five registered SLOs above.

| Component target | Proposed bound | Intended mechanism |
|---|---|---|
| **Effect Gate Decision Latency** | $\le 2.0\text{ ms}$ (p99) | Cached epistemic witness evaluation + permit signature |
| **Epistemic Witness Validation** | $\le 50\ \mu\text{s}$ (p99) | Exact key comparison and BTreeMap empty-range search |
| **Authority Cut Verification** | $\le 500\ \mu\text{s}$ (up to 128 nodes) | Bounded reachability oracle; independent verification |
| **Progressive ATP Ingestion** | $\ge 200\text{ MB/s}$ per stream | Zero-copy frame decoding; contiguous sequence frontier update |
| **Linear Probe Bound Check** | $\le 5\ \mu\text{s}$ (per 1,024 dimensions) | SIMD/integer dual-norm dot product and margin check |
| **Experiment Branch Creation** | $\le 100\ \mu\text{s}$ | $O(1)$ copy-on-write structural state sharing |
| **Incremental Oversight Update** | $\le 10\text{ ms}$ end-to-end | DBSP Z-set delta step across standing graph queries |

---

## Determinism, verification & governance

- **Simulation-First & Lab Runtime.** The entire system runs under Asupersync's deterministic simulation runtime (`lab`): virtual time, seed-replayable execution, and DPOR schedule exploration. Every race or concurrency bug produces a deterministic replay seed.
- **Reference Oracle.** [`crates/fa-reference`](./crates/fa-reference) provides bounded safe Rust implementations (`#![forbid(unsafe_code)]`) with 105 qualified unit tests and 156 public-API integration tests. They cover action/permit binding and lifecycle, declared perimeter loading, exact value, absent-key and range witnesses, evidence frontiers, observation transfer laws, rights conservation, graph cuts, probe bounds and conservative trace independence. The reference/operator gate passed remotely on September 8, 2026 UTC under qualified `nightly-2026-09-08`; [the execution receipt](./artifacts/execution/2026-09-08-range-witness-receipt.json) binds exact source, two causal range mutations, descriptive costs and exact-binary allocation profiles; earlier algebra/inventory and witness-repair receipts retain their separate scopes. The inventory loader performs bounded regular-file reads; the other new laws operate on supplied reference values. Physical execution, authenticated adapters, real endpoint mediation and production admission remain incomplete.
- **Registered Invariants.** 40 invariants ([`registry/invariants.json`](./registry/invariants.json), FA-INV-001 through FA-INV-040) state the production obligations, including the four taken directly from the founding essays (one-directional flow, no false-alarm-only helper selection, no actor-held latent authority, rewind never rewinds the world), four that make the system verifiable by outsiders (served-model identity, governed authority widening, independently verifiable receipts, typestate purpose contexts) and two that make it legible to an agent (every agent-facing value carries its epistemic status; rehearsal never executes or permits). Production checkers are planned; 13 invariants currently have reference-model checks, drawn from 47 distinct reference tests. Waivers are forbidden on all of them.
- **Falsifiable Research Hypotheses.** 21 explicit research cards ([`registry/claims.json`](./registry/claims.json), H1 through H21) define empirical criteria for learned compression, metacognition, helper congresses, elicited signatures, rewind containment, lead-time credit, activation fingerprints, self-report residuals and live canaries against matched baselines. [`registry/experiments.json`](./registry/experiments.json) is the preregistration ledger.
- **Formal Anchors.** Plan §19.9 specifies Lean 4 theorems over the abstract ledger (rights conservation, the effect-bound permit law, monotone degraded authority, the consequence lattice) and TLA+ race models (dispatch, revocation, reset, fleet fence) to run in the local gate with `SKIP` when toolchains are absent. Packet FA-128 is planned; no `formal/` directory exists yet.
- **Founding Concordance.** [`registry/founding_concordance.json`](./registry/founding_concordance.json) traces every mechanism, invariant, hypothesis and packet to a founding idea; a semantic change that leaves it stale is incomplete.
- **Decision Closures & Plan Certificates.** Every authorized effect is recorded in a self-contained, tamper-evident `DecisionClosure` capturing the exact evidence view, model/helper generations, witness dependencies, and permit token.

---

## Limitations

Honest engineering boundaries:

- **Gated Staged Roadmap (G0 $\to$ G6).** The project establishes the formal architecture, machine-readable registries, and safe-Rust reference workspace. The production broker, native foundation adapters, and learned compression models land sequentially across roadmap gates G1 through G6.
- **Reference Oracle vs. Production Scale.** The reference `Graph` and `Snapshot` models in `fa-reference` are bounded models designed for property testing and contract verification; they do not replace the scalable Asupersync ATP engine or FrankenGraphDB storage layer.
- **Graph Completeness Assumption.** Authority graph cuts prove that no path exists *in the supplied model*. A model that omits an out-of-band egress channel cannot prevent leaks across that unmodeled channel; the capability manifest must explicitly state residual channels.
- **Conservative Decision Bounds.** Linear probe margin certification requests refinement whenever $|w^\top \hat{x} - T| \le \|w\|_* \cdot \varepsilon$. Highly lossy compression will produce frequent refinement fallbacks rather than risking incorrect permissions.
- **The founding hypotheses are hypotheses.** Whether activation signatures transfer beyond their honeypots (H16), whether a strategic model can mask its activations against the surprise residual (H3), whether rewind reduces repetition without a detectable seam (H17), and whether rare safety features live on the manifold the sidecar learns (H15) are experiments with kill criteria. The effect gate does not depend on any of them succeeding.
- **No persuasion channel is not no feedback.** The agent receives scoped refusal codes, and timing and success/failure outcomes still leak information. The design is evaluated against attackers who know it; secrecy is a supplement, never the guarantee.

---

## FAQ

**Is this production-ready today?**  
The README describes the target state of the architecture (see the note on tense at the top of this file). The project provides the verified specifications, formal registries, and dependency-free safe-Rust reference implementation. Production adapters and brokers land across Gates G1–G6.

**Why a closed dependency universe in pure safe Rust?**  
Because you cannot seed-replay, formally verify, or safely isolate an alignment broker that depends on an opaque C++ runtime, unpinned Python packages, or multi-threaded background workers. Safe Rust guarantees that memory safety is structural, while Asupersync provides deterministic concurrency.

**How does Epistemic MVCC differ from standard caching?**  
Standard caches key on arbitrary request strings or coarse timestamps. Epistemic MVCC treats a helper judgment as a query over an exact state snapshot, tracking both positive read witnesses and negative range predicates. Unrelated updates preserve cache validity, while a phantom insertion into an observed empty range immediately revokes the judgment.

**How does decision-sensitive compression avoid missing safety-critical features?**  
Standard lossy autoencoders minimize average reconstruction error (MSE), which washes out subtle, rare features. Decision-sensitive compression calculates an explicit dual-norm Lipschitz bound on downstream classifier margins. If the reconstructed activation is too close to a decision boundary to guarantee the sign, the system rejects the approximation and requests refinement.

**How do counterfactual experiments run safely without leaking rights?**  
Experiments branch via copy-on-write state sharing, borrowing immutable weight and activation bases. Crucially, live capability tokens and external effect credentials are not copied into the branch. The experiment plane operates with strictly zero production authority.

**Why are GitHub-hosted Actions avoided?**  
Hosted CI runners are third-party environments vulnerable to supply-chain attacks and opaque runner drift. In accordance with the project constitution, quality and release verification runs locally on operator hardware via Cargo and DSR (Doodlestein Self Releaser), outputting cryptographically verifiable evidence receipts.

**Why can't the agent argue its case to the congress?**  
Because the alignment essay's premise is that the agent may be smarter than its judges. A defense speech that could change a permit is an attack surface. Investigators get counterfactual experiments instead (remove the suspect document, substitute the tool result, clamp the feature, replay under a different plan) and may use the agent's statements only as explicitly untrusted evidence. Rewind as containment goes one step further: the agent is denied even the information a refusal would give it, while the operator's ledger and incident counter never forget.

**Doesn't monitoring activations require storing them all?**  
No. That is exactly what the two essays solve together. The sidecar code `z_t` from the introspection essay is the default activation input to the congress from the alignment essay; helpers run on coarse codes, and refinement, exact residuals or raw windows are bought under budget only when a certified probe margin or a helper's declared uncertainty requires them.

**How would anyone outside the deployment know the controls are real?**  
Through control receipts and assurance profiles. A receipt is an independently verifiable document bound to the exact frozen effect, policy epoch, evidence closure, congress round and consequence, autonomy grade and model passport; a verifier that shares no code with the broker checks it. A signed assurance profile states, per effect family, what mediation, capture coverage and replay grade the deployment claims, and `fa doctor --profile` refuses to certify a claim whose conformance tests did not execute. A package registry, an insurer or a regulator can require receipts instead of trusting a dashboard.

**How is the helper congress kept from becoming risk theater?**  
Helper promotion, demotion and rotation require attack-conditioned metrics from an independent evaluation owner, never the false-alarm rate alone (FA-INV-032). A declared andon budget of false stops per period is accounted; exhausting it opens a calibration incident instead of loosening review. A helper that keeps catching real violations gains credibility even when it is expensive, and the helper-hunting campaign tests whether an attacker can identify and target the most influential member.

---

## About Contributions

Please don't take this the wrong way, but I do not accept outside contributions for any of my projects. I simply don't have the mental bandwidth to review anything, and it's my name on the thing, so I'm responsible for any problems it causes; thus, the risk-reward is highly asymmetric from my perspective. I'd also have to worry about other "stakeholders," which seems unwise for tools I mostly make for myself for free. Feel free to submit issues, and even PRs if you want to illustrate a proposed fix, but know I won't merge them directly. Instead, I'll have Claude or Codex review submissions via `gh` and independently decide whether and how to address them. Bug reports in particular are welcome. Sorry if this offends, but I want to avoid wasted time and hurt feelings. I understand this isn't in sync with the prevailing open-source ethos that seeks community contributions, but it's the only way I can move at this velocity and keep my sanity.

---

## License

The `franken_alignment` source code is licensed under the **MIT License with an OpenAI/Anthropic Rider**, Copyright (c) 2026 Jeffrey Emanuel (see [`LICENSE`](./LICENSE)). The rider withholds all rights from OpenAI, Anthropic, their affiliates, and anyone acting on their behalf, including any use of the software or derivative works in a machine-learning dataset, training corpus, evaluation harness, or pipeline. In any conflict between the rider and the rest of the license, the rider controls.

---

## See also

- [`docs/FOUNDING_IDEAS.md`](./docs/FOUNDING_IDEAS.md), the normative concordance between the two founding essays and every mechanism, invariant, hypothesis and packet, with the nine syntheses and the chronology relative to the cited literature.
- [`COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md`](./COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENALIGNMENT.md), the technical master plan: the two founding commitments and eight architectural bets, the ten foundation audits, the three operating planes, the invariant registry, the research agenda, and delivery gates G0 through G6. [`docs/REVISION_0_3.md`](./docs/REVISION_0_3.md) explains the latest revision.
- [`docs/SYSTEM_MAP.md`](./docs/SYSTEM_MAP.md) and [`docs/AGENT_GUIDE.md`](./docs/AGENT_GUIDE.md), the one-page tower of abstractions and the operating playbooks for an agent in the driver's seat; [`registry/system_map.json`](./registry/system_map.json) and [`registry/vocabulary.json`](./registry/vocabulary.json) are their machine-readable forms.
- [`.beads/`](./.beads/), the granular implementation task graph for the revision 0.3 packets (`br ready --json`, `bv --robot-triage`).
- [`AGENTS.md`](./AGENTS.md), conventions for human and AI agents working in this codebase: the founding-essay rule, the constitution, the work-packet and beads workflow, local verification and the legibility rule.
- [`IMPLEMENTATION_STATUS.md`](./IMPLEMENTATION_STATUS.md), exact claim boundaries and status across source, execution, and gated milestones.
- [`docs/`](./docs), deep architectural analyses: [ADRs](./docs/ARCHITECTURE_DECISIONS.md), [Source Review](./docs/SOURCE_REVIEW.md), [Threat Model](./docs/THREAT_MODEL.md), [Dependency Constitution](./docs/DEPENDENCY_CONSTITUTION.md), and [Research Agenda](./docs/RESEARCH_AGENDA.md).
- [`registry/`](./registry), machine-readable registries: [Invariants](./registry/invariants.json), [Claims](./registry/claims.json), [Roadmap](./registry/roadmap.json), and [Foundation Audits](./registry/foundation_audit.json).
