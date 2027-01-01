# Threat model

## Protected object

The primary protection target is a **specific mediated external effect under an operator-defined policy**. Broader beneficial behavior is an empirical and normative objective, not something a capability token alone proves. Authorized actions can still be harmful if the policy is incomplete.

## Attacker capabilities

The evaluated actor may know the design, control its own outputs and tool proposals, receive untrusted documents, coordinate with other agents, and adapt to observed outcomes. Campaigns separately grant access to monitor scores, model weights, or timing. Helpers can be injected or correlated; compressed artifacts and imported replay bundles can be malicious.

The default brokered-effect claim trusts the gate, credential broker, current authority state, selected persistence/cryptographic profile, and deployment perimeter. It does not survive an unrestricted compromise of all those components. Capture authenticity additionally assumes the capture boundary observes the actual computation rather than a fabricated stream. These are named assumptions, not hidden conclusions.

## Who and what is trusted

Everything here can break the gate if it is wrong or in the wrong hands. The third column says
what looks at it today. "Nothing" means that you have to take care of it yourself.

| Trusted | For what | What looks at it |
|---|---|---|
| The service's program and its library | Every rule in this document | Tests at a named revision; the [perimeter check](PERIMETER_CHECK.md) asks whether somebody could replace the file |
| The compiler, and the way in which the program got from the build machine to yours | That the program is the one that was tested | The compiler's version is fixed and recorded. Nothing checks the file you copied; there is no signed release |
| The kernel of the machine | Whose connection it is, who may open a file, that a program ends when it is killed | Nothing |
| The service's account | It may read and change everything the gate has | The perimeter check asks whether the AI or an approved command has it |
| The account or container in which approved commands run | That one wrong approval does not give away the gate | The perimeter check, for an account; for a container it takes your word |
| The programs of the runner: the one that carries out commands, `cleanup`, `save`, `restore` | That exactly the approved bytes run, that nothing stays behind, that a rewind brings back the right state | The perimeter check asks whether they can be changed. Nothing checks that they do what they should |
| The judges' programs. They run as the service's user | Their votes, and that they leave the gate alone | The perimeter check asks whether they can be changed |
| The company or machine that runs a judge's model, and the way there | That the answer comes from that model | Nothing |
| The programs that write evidence, and what they read | The judges' picture of the world | [`observe`](WORLD_OBSERVER.md) notices silence, not a wrong picture |
| The reviewer, the operator, the governor and the evaluator, as people | The last word, the stop, the rules, and who judged well | [Drills](REVIEWER_DRIFT.md#a-drill-for-the-person) show whether the reviewer still says no |
| Their terminals, and their own copies of the program and the profiles | That what they see is what the gate asks, and that their stop reaches the gate | Nothing. Somebody who changes such a copy can lead a stop to the wrong place |
| The clock of the machine | How long an approval and evidence stay valid | Nothing outside the machine. The service refuses a clock that runs backwards |
| Your configuration and rules | What is allowed at all | Only that they are complete and consistent; not that they are wise |
| `/etc/passwd`, `/etc/group` and your `--groups` answer | Which files the AI's account may use | The first two are compared with the third |
| Chance, for rewinds without a cause | That the AI can't foresee them | Nothing |

The AI's text itself reaches some of these. A proposal of up to 65,536 bytes is read by every
judge and by the person before anything is decided, and it is written by somebody who may be
better at persuading than they are at resisting.

## Attack-to-control matrix

| Failure or attack | Required control | Residual limitation |
|---|---|---|
| Weight exfiltration or guardrail removal (refusal is one latent direction; uncensored fine-tunes are cheap) | Enforcement never depends on the actor's refusal behavior, cooperation or private weights; external broker and effect gate | An actor whose internals are stripped is more capable of attack; detection quality may fall while enforcement holds |
| Prompt injection in evidence | Treat evidence as data; helper isolation; bounded schemas; exact policy | A model can still misclassify or follow injected text |
| Persuasive actor defense | No unrestricted authority-bearing defense channel (FA-INV-031); counterfactual tests replace argument; [everything that reaches the actor is listed](ACTOR_SURFACES.md) and compared with what is really written | Timing and refusal feedback may still reveal information |
| A proposal that talks its judges or the person round | Judges vote alone and under seal, no single vote decides, exact rules come before any judge, the person sees the exact bytes | The proposal itself is read. [Drills and drift reports](REVIEWER_DRIFT.md) measure how often somebody lets a known attack through; they do not prevent it |
| An approved command that changes the gate | Commands get an account or a container of their own; the [perimeter check](PERIMETER_CHECK.md) asks every question for that account too | Nothing forces you to run the check. A container is taken on trust |
| An AI that gets hold of a key for the world outside, and uses it where nobody looks | No command gets such a key. An [errand](COMMAND_RUNNER.md#errands-what-needs-a-key) hands the AI's text to one program with fixed arguments, and only that program gets the key. Output with the key in it isn't shown | The program must take the text as data. A program that repeats the key in a disguise isn't caught. A command with the service's own account could read the key; the [perimeter check](PERIMETER_CHECK.md) asks about that |
| A program that an approved command leaves behind | The runner ends it when the run stops, is suspended, ends or fails, if it has a `cleanup` | Until then it runs on. Without a `cleanup`, a program that hides stays |
| Helper hunting: the actor identifies and targets the most influential helper | Influence and cohort caps, rotation, credibility ledger from independent labels (FA-INV-032) | Decision, score and timing observation can still leak influence structure; the [helper hunt](HELPER_HUNTING.md) measures it on made-up committees, and nobody has measured it on real helpers |
| Activation masking: the actor keeps its activations consistent with a cover story | Surprise residual as sequential evidence, elicited signatures, independent modalities | No guarantee that masking is detectable at all capability levels; the question is empirical (H3, H16) |
| Honeypot recognition: the actor learns when it is being tested | Indistinguishability discriminator arm; capability-free elicitation branches; withdrawal of distinguishable honeypots | A sufficiently capable actor may detect subtle context differences; leakage is measured, not eliminated |
| Repetition after rewind: the reset actor tries the same thing again | Out-of-band incident counter with escalation to suspension (FA-INV-034) | The counter bounds repetition; it does not prevent a novel second attempt |
| Compliant-helper selection under throughput pressure (risk theater) | Selection requires attack-conditioned metrics from the independent evaluator; andon budget exhaustion opens an incident, never loosens review; the risk-theater detector (§15.10) makes drift a finding | Governance remains a human assumption; the invariant makes the drift visible, not impossible |
| Model substitution behind a stable adapter (swapped weights, injected adapter, fine-tune) | Model passports and anchor-based identity liveness (FA-INV-035); substitution fences the run | A host that fabricates both computation and capture is outside the claim; fingerprint-preserving substitution is H19's open question |
| Operator misrepresentation of control status | Control receipts verified independently (FA-INV-037); signed assurance profiles with executed conformance | A receipt proves binding and class, not policy wisdom or helper correctness |
| Canary or honeypot obtaining a real effect | Effect family bound to a simulator in the frozen envelope; egress and credential tests before every campaign | Simulator fidelity limits what a canary measures; a recognizable canary is withdrawn |
| Authority creep through many small promotions | Governed promotion with evaluator report and dwell time; automatic demotion; reset on passport change (FA-INV-036) | A complete policy is still a human product; graded autonomy narrows exposure, it does not define harmlessness |
| Halt that does not propagate | Fleet fence with acknowledgment frontier; post-fence effects reconciled and reported | A partitioned domain under a lease continues until expiry by design |
| Payload substitution after approval | Exact frozen effect digest and final adapter binding | Incorrect canonicalization or target resolution can break the contract |
| Direct credential/egress bypass | External broker and real deployment inventory | A cooperative SDK alone cannot contain hostile code |
| Correlated helper failure | Cohort-aware evaluation and common-cause tests | Diversity metadata does not prove independence |
| Distributed attack fragments | Composed artifacts, delegation records, fleet provenance | Uncaptured edges make the graph incomplete |
| Telemetry loss or stale codec | Required coverage/identity checks and constrained fallback | Observation-only deployments cannot prevent every effect |
| Latent masking | Independent modalities and prediction-residual experiments | No universal guarantee of detecting hidden intent |
| Unknown remote outcome | Conservative accounting; registered status/idempotency | Generic external effects may remain irrecoverably unknown |
| Ledger rollback or suffix deletion | External endpoint/fencing under a strong profile | A self-contained valid hash chain cannot prove its own completeness |
| Malicious serialized model/trace | Bounded data-only parsing and isolated workers | External runtimes and drivers remain named boundaries |
| Investigation sandbox escape | No production credentials/egress; independent isolation tests | A simulator does not prove physical-system safety |
| Alert flooding | Reserved critical capacity and bounded review trees | Fail-closed behavior can reduce availability |
| Operational capture of safety process | Independent evaluation lineage and nonwaivable invariants | Human governance remains an assumption |

## Privacy threat model

Prompts, tool results, activations, compressed codes, filenames, graph edges, and error details can contain or reveal sensitive data. Compression is not anonymization. Research export, model training, report rendering, and replay access are separate purposes requiring separate authority. Cross-tenant deduplication and plaintext hashes may leak equality or support dictionary attacks.

The intended monitored subject is an authorized AI workload, not covert surveillance or inferred profiling of people. Policies should identify concrete prohibited effects and permitted purposes rather than treating sensitive attributes or topics as evidence of wrongdoing.

## Explicit nonclaims

No current artifact establishes universal alignment, faithful mind-reading, a completed production boundary, arbitrary exactly-once external effects, cross-hardware exact replay, perfect helper independence, or zero risk after an all-clear result. A passed bounded model or unit-test suite covers its stated abstraction only.
