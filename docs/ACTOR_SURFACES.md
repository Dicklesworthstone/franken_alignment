# Everything the AI under watch can find out

The first founding essay wants the votes and the deliberations hidden from the smart model, and information that
flows in one direction only (¶17–18, FI-A15 and FI-A16). For that to be true, somebody has to know every place where
something does flow to it. [`registry/actor_surfaces.json`](../registry/actor_surfaces.json) is that list: every
answer the AI can get, every field in it, every word that can stand there, and what each refusal code gives away at
most (plan §9.3 and §17.3, FA-INV-031, packet FA-107).

**What is not on the list does not reach it.** Tests compare the list with what the program writes, in both
directions. An answer with one more field or word fails, and so does an entry for something that is never written.

## What it is told

| Answer | When it gets it |
|---|---|
| `action` | It asked for an action, or asks what became of one |
| `precheck` | It asked whether the written policy would turn an action down at once. Only with a grant |
| `capabilities` | It asked what that precheck can do. Only with a grant |
| `policy` | It asked for the written policy. Only if the operator chose to disclose it |
| `tower` | It used the common commands of the Tower. The answer carries one of the first three, or a refusal |
| `model_turn` | It is a model behind `work` and gets its task and what happened so far |

A field holds one of a few listed words, a number, or a text whose origin is named: the AI's own words, what its own
approved command printed, what the operator wrote for it, or a value from a policy that was disclosed to it.

## What a refusal gives away

Every code has an entry with the most that it tells. `withheld`, for example, says that the session has no right to
this, but not whether the thing exists. `unavailable` says that the service cannot answer now, but not why.

The plan has twelve reason codes for everybody. Nine of them can reach the AI. An error for an operator can name what
would have to change; an error for the AI names only the address that it asked about itself.

These things are in no answer:

- a vote, a reason or a quotation of a judge
- how many judges there are, who they are, or what each one counts
- which rule or judge held a request
- whether a review was chosen at random
- that a request counted as an incident, and how many there were
- evidence that was read for the judges

## What it can find out without being told

Seven things show something although no answer says it. The list has them under `without_words`, with what limits
each of them:

| | What it shows |
|---|---|
| Time | How long a decision took. A person takes longer than a program. [This can be measured](ACTOR_LEAKAGE.md) |
| A closed connection | That it is over, but not for which of several causes |
| The decisions themselves | Many requests show where the limits are |
| The prechecks | Many questions show the policy |
| A rewind | Whatever did not go back, such as a clock |
| The policy epoch | That a policy, a trust weight or the history changed, or that the service started again |
| Its own start | Its arguments, environment and working directory |

None of these is closed completely. For the time, `actor-leakage` says [how well it gives away who
decided](ACTOR_LEAKAGE.md) in a recorded run, and what a rhythm that hides it would cost. Whether a real model uses
any of this has not been tried. The design therefore assumes that the AI knows how all of this works.

## What stops everything else

A test can miss a case, so the program does not rely on the list alone. Every type that has to do with the judges is
declared for operators in `crates/fa-reference/src/audience.rs`, and the four answers in the AI's own protocols are
declared for the AI. Rust allows one declaration for each type. Whatever is written to the AI has to pass through
`ForActor`, which accepts only what is declared for it: an answer with a vote in it does not compile, and neither does
one with a type that nobody has declared.

The Tower serves both, so its answers can hold either. There the filter works while the program runs
(`tower/publication/actor_filter.rs`). Every answer to a session without operator rights goes through it, also when the
part of the program that made the answer has a fault:

- A result for operators is replaced by the refusal that a session with no right to ask gets. The AI cannot tell the
  two apart.
- A value, a cost or a frontier in the envelope is taken out, and so is every address except the one it asked about
  and the Tower's own.
- A code that is not on the list becomes `LowerLayerUnverified`.

The live service then tells the operator how many results and fields were taken out for which principal, and nothing
about what was in them. Any number but zero means that something in the program answered what it should have refused.

The filter goes by types and fields. It does not read the texts that the AI may have, such as the output of its own
approved command. `model_turn` is put together by the `work` program from such answers, and only tests check it.

## Change an answer

1. Change the encoder and its entry in the list together. `encoder` names the file, the type and the function.
2. A new field needs `holds`: one sentence on what it tells. A new refusal code needs `tells`, and in `with` all
   the other fields that come with it.
3. If the AI could learn something about the judges from it, it does not belong into an answer at all.
4. A new type gets a line in `audience.rs`. A new result of the Tower also needs one in the filter, or the program
   does not compile.

`crates/fa-reference/tests/actor_surfaces.rs` checks the first five answers. For the first four it goes through
everything they can say; for the Tower it uses a real session, in which an AI also asks every question that only an
operator may ask. Another test gives the filter what a faulty program would let out: real answers for operators, with
real votes, and 2,000 envelopes filled at random. The tests of `work` check `model_turn`, and every turn in the played
scenes as well.

The tests know the encoders that the list names. They cannot find a new way to the AI that nobody wrote down, and a
program that writes to the AI without `ForActor` is not stopped by it.
