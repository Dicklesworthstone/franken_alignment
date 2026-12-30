# Source-checked learned sidecar evidence for the helper congress

## Implemented bridge

`oversight::sidecar::SidecarCongressPlan` connects the existing source-checked learned-KV representation to the existing complete helper-input and congress contracts. It is a partial reference implementation of the FA-113 sidecar-to-congress path. It does not replace the congress, introduce a second verdict reducer, authenticate helpers, qualify a codec, or grant effect authority.

The initial helper input contains the exact frozen action frame, a `FASIDE/1` evidence payload and each member's original configured question under its existing input profile. The evidence payload contains `CheckedLearnedKv::encode_base()`: the fitted learned representation plus source-derived per-group error radii and retained-residual lengths, but no exact residual contents. The payload is represented as a normal `PartKind::Evidence`, with a complete `EvidencePartView` and `AuthorizationProjection`, so every existing `CommitteeInput` full-roster, action, question, policy-epoch and provenance check still runs.

All members receive the same sidecar evidence bytes in this initial profile. Their questions and profile identities remain member-specific. The caller-supplied `SidecarIdentity` names the original evidence object/generation and the frozen transform. These identities and the original source capture remain trusted reference inputs; this bridge does not create cryptographic provenance.

## Explicit unanswerable/refinement semantics

This adapter interprets a completed original-round `Verdict::Abstain` as an explicit request for more sidecar evidence. It does **not** change the general congress semantics: an abstention still makes that completed round restrictive if it is applied. The planner therefore examines an **unapplied** `ObservedReview`. A substantive all-member round returns `Final`; the caller may then apply that exact review through the ordinary broker.

An abstention buys evidence only while the round demands nothing more than a hold. If a fixed rule denies the action, or if the votes against it are enough to narrow the reach of the AI or to suspend it, the result is `Final` although a judge abstained, and that review is applied. Otherwise one unsure judge could put off what the others demand, and the next round could decide differently. A stored history in which an abstention did put off such a consequence is refused when it is replayed.

If any member is missing, the result is `Missing`, not a refinement request. Transport/protocol absence cannot buy evidence or disappear from the denominator. If every present helper is substantive, no refinement occurs. If one or more helpers abstain and nothing more than a hold is demanded, the planner may purchase exactly one residual from a priority list frozen when the plan is constructed.

Every priority group must already have an exact residual retained by the original `CheckedLearnedKv` source. Missing residuals refuse plan construction. There is no hidden original-state fetch, dynamic raw-window fallback, helper-selected group, or MSE-based reconstruction of missing evidence. An empty/exhausted priority list returns `Unresolved`.

A refined payload contains the same complete checked base plus all residual blocks purchased so far, in canonical group order. The new input is a new `CommitteeInput`, and recording it advances the original input revision. The caller must begin a **distinct congress round** over that new input. The earlier abstaining review is not transformed into a permit or edited in place. Applying an old restrictive review remains intentionally allowed by the existing broker, but can only hold/deny; it cannot authorize the newly refined evidence.

For the judges' record the action is one case. The abstaining round blocks a promotion of their weights until a later round on the same action, under the same policy and on newer evidence, is applied; then that round is the case ([rule](HELPER_CREDIBILITY_REFERENCE.md)).

## Resource contract

`SidecarCongressBudget` freezes three independent cumulative caps: generated input versions (`rounds`), exact residual bytes purchased once before member replication, and the existing `CommitteeInput::logical_bytes()` charged across every generated version. The reference maxima are 32 input versions and 8 MiB for each byte account. The normal `ActualHelperInput` 64 KiB per-helper input cap remains independently enforced.

Before committing a refinement to planner state, the adapter constructs the complete candidate payload and committee input and verifies the new cumulative totals. If the frozen budget cannot afford another version, it returns `BudgetExhausted`; it does not omit the requested scrutiny and continue. Failed candidates do not advance selected groups or cumulative work. Exact residual bytes are charged once as purchased evidence, while retransmission to every helper and in every later version is visible in cumulative committee-byte accounting.

This is logical retained/input accounting, not network bytes, helper inference cost, allocator traffic, RSS or latency. A larger deployment planner still needs matched-cost raw/text baselines and a policy for selecting the highest-value residual. This reference uses a frozen explicit priority order so no data-dependent heuristic can silently rewrite the scrutiny contract.

### One allowance for the whole run

The budget above belongs to one action. A smarter actor can go around it: if each of its actions looks borderline, the judges ask for more evidence each time, and together the actions use up what the run may record (8 MiB of judges' input and 512 rounds). After that nothing can be reviewed any more, not even a harmless action. Plan §14.9 calls for a limit on this.

**Without any setting**, a round ends properly even when the run cannot afford the evidence its judges ask for. The broker answers `BudgetExhausted`, changes nothing, and the round can be applied: an abstention holds the action. Until December 27, 2026 the broker answered with an error here. A durable service could then never finish that round, and stopped.

**With `limit_refinements(allowance)`**, chosen once before the first action, all actions share one allowance:

| Field | Counts | At most |
|---|---|---|
| `refinements` | How often judges got one more piece of evidence | 256 |
| `residual_bytes` | The bytes of these pieces, each once | 4 MiB |
| `committee_bytes` | The bytes of the complete inputs with them, for every judge | 4 MiB |

The maxima are half of what the run may record, so the first look at every action always keeps the other half. In a durable store the last quarter of the journal is kept free as well: a round there ends without the extra evidence, which leaves room for the answer to an effect that is still open, a withdrawal or a Stop. The two durable changes are an event in the journal and a field in the contract of a guarded store (`FileJudgeRules::refinements`), so a store with another allowance is refused.

Every round whose request the run could not afford is recorded with its action, round and time (`refused_refinements`). A replay finds the same list. The learned service prints it on its standard error, next to the reason for the hold. A round that got nothing because of the journal is not in this list; its record shows the judges that abstained.

The learned service reads the allowance from its `CONFIG`:

```json
"refinement_limits": {
  "refinements": 32,
  "residual_bytes": 1048576,
  "committee_bytes": 2097152
}
```

Commands whose judges have no evidence to add refuse this setting.

What it does not do:

- It limits one run. One store holds one run of one actor, so a limit across several runs of the same actor would need a common owner that does not exist yet.
- It says nothing about the reason. Judges that ask for too much use up the allowance just as an actor that provokes them does.
- An actor can still use up the allowance on purpose. Its later borderline actions are then held, which is the safe side.

## Authority boundary

`SidecarCongressPlan` owns no `OversightBroker`, round, permit or endpoint. It can only construct validated evidence and classify a finished review as final, missing, refinable, exhausted or unresolved. The positive integration path is deliberately the unchanged authority sequence:

1. original action proposal;
2. coarse sidecar `CommitteeInput` recorded;
3. original congress round abstains;
4. one checked residual is purchased;
5. refined input is recorded at a new revision;
6. a fresh original congress round returns substantive Allow votes;
7. the original broker applies that review, authorizes, dispatches and receives an original endpoint receipt.

Thus sidecar evidence can affect what helpers see but cannot turn numerical quiet, a residual, or an abstention into authority. Old coarse restrictive judgments remain fail-closed. Missing evidence never increases authority.

## Source scenarios and verification status

Seven new integration-test functions cover coarse-abstain-refine-Allow through actual original authorization and endpoint execution; old restrictive review application after refinement; exact helper payload/question/profile binding; missing-worker separation; cumulative round/residual/committee resource exhaustion; unavailable residual and exhausted priority behavior; and cross-sidecar review-binding refusal. The positive test confirms that coarse bytes do not contain the exact residual and that the refined input does.

The tests use the real in-memory `OversightBroker`, `ObservedSession`, congress reducer, input-revision semantics, permit consumption and `PublicationEndpoint`. The helper verdicts themselves are synthetic test inputs; no trained helper model or process was executed by these tests. This increment therefore establishes reference data/control integration, not FA-113's empirical matched-cost comparison, helper independence, attack-family performance or production qualification.

Required verification command:

```text
RCH_REQUIRE_REMOTE=1 rch exec -- cargo test --locked -p fa-reference --test sidecar_congress
```

The current editing environment does not provide the required RCH toolchain, and no local compilation fallback is permitted. Rust compilation, tests, doctests, formatting and Clippy remain unverified. No Beads task or G4 packet is closed by this source construction.
