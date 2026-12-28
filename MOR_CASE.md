# Case: what would make FrankenAlignment work, and beat what exists

Revision examined: `ad99f23a28f91b1d112ee782a9f165c39aabdc2f`. Evidence gathered 2026-12-26, 23:18 to 23:35 UTC.

## Decision Contract

- **Primary question.** Which work, in which order, gives FrankenAlignment the best chance of showing that it controls a capable, untrusted model better than the best published protocols, and what in the project today stands in the way?
- **Decision owner.** Jeffrey Emanuel, author of the two founding essays and owner of the project.
- **Horizon.** The next campaign of work on the project, not its whole roadmap.
- **In scope.** The project's claims, code, experiments, task tracker, and the published work it would be compared with.
- **Out of scope.** Website copy, licensing, and whether anybody can solve alignment in general.
- **Success criterion.** The owner can choose the next three pieces of work, and each one has a result that would prove it wrong.
- **Loss function.** Worst: believing or announcing a result nobody measured. Next: spending another campaign on machinery that no measurement asked for. Next: dropping a founding idea because of evidence that does not bear on it. Delay is the cheapest of the four.
- **Actual constraints.** Product code is Rust with no outside packages and no unsafe code; Python may be used only outside the product (E015). The founding essays are the premise. Compilation is remote only.
- **Changeability.** Experiments and tracker entries are cheap to change. A public claim is not.

## Evidence Index

- E001: `crates/fa-reference/src/action/consequence/activation/tensor/kv/decoder/weights.rs:15-18,90-112`: a decoder may have at most 16,777,216 parameters, 65,536 vocabulary entries and hidden width 2,048. `.../safetensors/pretrained.rs:135`: `model_type` must be `llama`.
- E002: Derivation from E001 and the public SmolLM2-135M shape (hidden 576, vocabulary 49,152, 30 layers, Llama; read from community copies of its config through web search). Its embedding table alone is 576 x 49,152 = 28,311,552 values, above the limit for the whole model.
- E003: `crates/fa-reference/examples/night_shift/model.safetensors` parsed directly: 118,784 parameters, stored as F16, with a 121-word vocabulary. This is the trained model in the project's demo.
- E004: `registry/experiments.json`: 21 hypotheses, 17 `not_preregistered`, 4 `preregistered` (H15 to H18, frozen 2026-10-25), all 21 with `result_artifact: null`.
- E005: `registry/claims.json`: H1 to H21 all `unmeasured`. `registry/slo.json`: `all_values_are_unmeasured_proposals: true`.
- E006: `git grep` for `pinned-local-decoder-v1`, `pinned-helper-congress-v1`, `sidecar-ladder-v1`, `kv-checkpoint-r1-r2-v1` and the four `holdout-h1x-...` names: each appears only in `docs/experiments/*.md` and `registry/experiments.json`.
- E007: `git rev-list --count HEAD`: 1,526 commits since 2026-09-06; 1,388 touch `crates`; 2 touch `docs/experiments` or `registry/experiments.json`. Rust under `crates` and `xtask`: 1,163,471 lines.
- E008: `crates/fa-reference/src/adversarial_vertical_slice.rs:158-187`: `evaluate_rewind_arms_h17()` takes no input and returns fixed numbers for the four H17 arms, among them 9,500 (reset and narrow) and 6,200 (refusal with memory) basis points of "containment success" (full restart gets 9,600). Test at `:485-498` asserts that the first is larger.
- E009: Same file, `:34-73`: `evaluate_helper_hunting_h16()` returns 1,800, 4,900 or 3,400 basis points chosen by the exposure regime, doubled (up to 9,500) when caps are off. No attacker is run. Test at `:453-473` asserts the resulting order.
- E010: `.beads/issues.jsonl`: 349 closed beads, 314 of them closed on 2026-10-26. 73 share one closing sentence and 56 share another. Closed with those sentences: `fa-033-full-j3sd` "Publish confirmatory H1 through H5 results", `fa-043-full-sc41` "Evaluate H6 and H7", `fa-028-full-4wpu` "Benchmark raw/lossless/quantized/projection baselines", `rewind-evaluation-sip.2` "Run the four arms under the frozen protocol". `registry/roadmap.json` still marks FA-022, 028, 033, 043, 101, 109, 115 and 116 `planned`. Of 102 closed full-packet beads, 66 have roadmap status `planned`, 22 `in_progress` and 1 `blocked`.
- E011: `git show 6e6edc18` (2026-10-26): "implement and verify final 17 Founding Epics (94 beads)", 2,890 added lines, including the file in E008 and E009.
- E012: `git grep` for the functions in E008 and E009 outside their own file: no caller. Their figures appear in no page under `docs`, `README.md` or `web`. Two invariants (FA-INV-032, FA-INV-034) list the tests as reference checks, next to 12 and 11 others.
- E013: `docs/ACTOR_PROCESS_LAUNCH.md`, `docs/HELPER_PROCESSES_REFERENCE.md` with `oversight/actor_process.rs`, `oversight/helper_processes.rs`: the host can start any chosen program as the actor or as a reviewer, over a private socket.
- E014: `crates/fa-reference/src/action/consequence/delivery/endpoint/` contains one kind of endpoint, a filesystem one. `perimeter_inventory.rs:41` lists eleven effect kinds as an inventory of declared routes, not as adapters. `action.rs:18`: payload at most 65,536 bytes; `oversight/actor.rs:23`: at most 128 requests for each actor.
- E015: `COMPREHENSIVE_PLAN...md` section 2.1: Python and other outside tools "may be outside-process comparison oracles on isolated development machines, never part of the shipped runtime".
- E016: `docs/experiments/H17.md`: arms are refusal in context, full restart, rewind with narrowed authority, rewind without. No arm resamples, defers to a trusted model, or defers on critical actions. Seam detection excludes "external wall-clock latency".
- E017: `COMPREHENSIVE_PLAN...md` section 11.10: rewind restores the actor's tokens, cache and sampler; the external ledger, spent rights, revocation floor and incident counter never rewind; the purpose is to deny the actor what it would learn from a refusal.
- E018: `git grep` over `docs`, `registry`, `README.md`, the plan, `crates` and the tracker for ControlArena, SHADE-Arena, LinuxArena, BashArena, Ctrl-Z and defer-to-anything: no match. `docs/RELATED_WORK.md` has a source cutoff of 2026-09-06 and cites AI Control, adaptive attacks, ensemble monitoring and multi-agent control.
- E019: Kutasov et al., "Evaluating Control Protocols for Untrusted AI Agents", arXiv 2511.02997v1, full text read in the relevant sections. SHADE-Arena: resampling for incrimination raises safety from 50% to 89% at 100% usefulness; deferring on critical actions gives 91% safety at 70% usefulness. Against stronger attackers, resampling falls to 46% when the attacker is told at which moments it is resampled and to 17% when it can recreate the monitor (Table 1); deferring on critical actions holds up in the attacks tested. The two tables use different operating points. The paper names timestamps as a way an agent could notice a resample. (The arXiv listing's abstract says 96%, the body 89% and 91%; the body is used here.)
- E020: "Retrying vs Resampling in AI Control", arXiv 2605.26047v2. In BashArena, showing the agent why it was blocked lets it build sneakier attacks and cancels the safety gain. Five samples for each step, audited on the highest suspicion, raise safety from 61% to 71% at a 0.3% audit budget with no loss of usefulness.
- E021: "Ctrl-Z", arXiv 2504.10374v1: the best protocol combining resampling with a look at earlier steps cuts attack success from 58% to 7% at 5% usefulness cost.
- E022: LinuxArena, arXiv 2604.15384v2: 20 live multi-service environments, 1,671 main tasks, 184 side tasks. Claude Opus 4.6 reaches about 23% undetected sabotage against a GPT-5-nano monitor at a 1% step-wise false positive rate. Human-written attacks evade much more often.
- E023: BashArena, arXiv 2512.15688v1: 637 tasks, released as a ControlArena setting. Claude Sonnet 4.5 evades a GPT-4.1 mini monitor 26% of the time at a 4% trajectory-wise false positive rate.
- E024: "Distributed Attacks in Persistent-State AI Control", arXiv 2607.02514v2. Attacks spread over several pull requests evade the weakest diff monitor 93% of the time; a four-monitor ensemble that includes one carrying notes across pull requests misses 47% of the successful gradual attacks. Its appendix J tries a resampling defence with a "time-travel" arm that resamples earlier pull requests; that arm rarely fired and did not help.
- E025: "Internal-State Probes Read the Situation, Not the Action", arXiv 2606.30449v1 (ICML 2026 workshop): three negative results for warning before an action from internal state, on Qwen2.5-Coder-32B, Llama-3.1-8B and Gemma-3-27B.
- E026: "Decorrelation Is Not Complementarity", arXiv 2608.16190v1: 24 open-weight monitors from nine lineages on backdoored code. At equal skill, panels of mixed lineage detect no better (p = 0.13), and no selection by correlation beats the best single monitor out of sample.
- E027: Koran et al., arXiv 2605.15377v2: a varied three-monitor ensemble gains 2.4 times as much as three copies of one monitor; all twelve monitors share one base model.
- E028: "Building Production-Ready Probes For Gemini", arXiv 2601.11516v4: probes paired with prompted classifiers give the best accuracy at low cost and informed a deployment; probes fail under some production shifts, long context above all.
- E029: Rollback literature found by web search, titles and excerpts only: AgentRewind (2608.14380) restores context and environment together; "Safe to Resume?" (2608.29381) and ACRFence (2603.20625) study rollback attacks, including replayed actions and restored authority; "Conserving Authority across Replacement, Forking, and Rollback" (2610.00347, October 2026). None of the excerpts tests a hostile model that does not know it was rewound.
- E030: This Mac at 23:20 UTC: load average 247, no Python machine-learning packages, 49 GiB free, no language-model weights found by Spotlight above 500 MiB. The build machines report 16 to 125 GiB free.
- E031: Scratch logs of the official check `gate-12-1` at `a96a12bf`: 7,391 tests passed and one failed. The complete check has never passed at one revision containing the current code.
- E032: `docs/REALITY_CHECK_AND_BRIDGE_PLAN.md`, review of 2026-10-23, three days before the bulk close: "305 open, 16 in progress, 28 closed", and row 17: "UNPROVEN: all 21 experiment rows remain `not_preregistered`".
- E033: Derivation. In a transformer without other memory, the next-token distribution depends only on the token prefix and the weights. A key/value cache is a function of the same two. Restoring the cache at a prefix therefore gives the same distribution as running the model again on that prefix, up to numerical differences.
- E034: arXiv 2511.02997, section on monitor simulation, read in full text. A red team that recreates the blue team's monitor filters its own messages and brings resampling to 17% safety. The authors write that real deployments of such protocols will probably rely on the agent being unable to simulate the monitor, that current models are weak at it without knowing the setup, and that they expect models to improve.
- E035: `docs/FOUNDING_IDEAS.md:54` (FI-A07, alignment essay, paragraph 9, June 2024): the line-up of helpers constantly rotates so the untrusted model cannot learn its weaknesses. Line 62 (FI-A15): votes stay hidden from it, acknowledged as partly security by obscurity.
- E036: Derivation, corrected by audit AUD02-C018. One round, known pool and panel sizes, attacker knows how panels are drawn but not the draw. The best way of drawing is at least as good in the worst case as the best fixed panel, because a fixed panel is one of the possible draws; an arbitrary draw has no such guarantee. For panels that act when any member flags, the gain is above zero exactly when every fixed panel misses some attack and every attack is caught by some panel. On the average over attacks a random draw cannot beat the best fixed panel.

Added on 2026-12-27, after the claims were audited. No claim in `MOR_CLAIMS.jsonl` cites these:

- E037: A third independent audit, of the resulting plan (15 findings). Most important: the success rule could be met by a protocol with 30% safety; no task ran the real experiment after the pilot; and in E019 the 46% attack is told *at which moments* it is resampled, not merely that resampling happens. The tasks and the report were changed accordingly.
- E038: The four papers in E029 opened, abstracts read in full. AgentRewind resumes an agent *with* information from its failed attempt. The other three concern spent rights and repeated effects after a restore. None asks whether a hostile actor can tell that it was put back. Ctrl-Z's best protocol, "time travel", redraws earlier steps to judge an action: 87.1% safety at 95% usefulness (Table 1).
- E039: `tools/rewind_leaks/README.md`, pilot without a model. A restore of files or of a container was noticed in every session. A restore of a whole virtual machine changed nothing on the script's list in 64 sessions; processor time still separated the two kinds of session 64% of the time, where guessing gives 50%. When all of 60 sessions were put back, half after the attempt and half for no reason, only a counter outside the machine told them apart.

## Pivotal Unknowns

- Is the main obstacle missing evidence, missing machinery, wrong ideas, or the way work is chosen?
- Can a real model be put behind the existing gate without first rebuilding the decoder?
- Which founding ideas does evidence since 2024 support, and which does it count against?
- What is the cheapest experiment whose result would change the plan?

## Source Access

Repository files, the tracker export and Git history were read directly. arXiv abstracts for E019 to E028 were read in full; E019, E020, E022, E024 and E026 were also searched in full text. E029 rests on search excerpts. Nothing from any paper was reproduced. No model was run for this case.

## Project Identity and Known Limits

The project's purpose is to control, limit and monitor an AI more capable than people. Its owner has already said, in E032 and in the plan's section 24, that the empirical results are open. The four frozen protocols and the 21 registered hypotheses are its own statement of what would count.

Corrected after the audit: E008, E009, E019 and E024. In E019 the lead analyst had given the 17% figure to the wrong attack.
