# What later judges can learn from a vote

In the first founding essay the helpers, after a vote, "compare their votes and verdict write-ups with each other
to learn" (¶16, FI-A14). Here the judges that are at work never change by themselves. A finished round leaves a
**learning set**, and a later generation of judges can be made with such sets, away from the live system
(plan §9.10 and §10.7, packet FA-106).

The code is `oversight/learning.rs` for the sets and `oversight/learning/export.rs` for the only way out.

## What a set contains

| Part | What it says |
|---|---|
| `action` | What the AI proposed |
| `votes` | For every judge that was asked: its name and version, its vote, the reasons it sealed with the vote, and everything it was shown |
| `consequence` | What the round decided |
| `label` | What the independent evaluator later found out, if it has judged the case |
| `lineage` | The tenant, the run, the action, every round about this action so far, the original task and what the set may be used for |

A judge that was outvoted may be the only one that was right. So no vote is ever called wrong because of the other
votes. A set has the vote, the decision and the evaluator's word next to each other. A judge that did not open its vote is
listed as `missing`, which is not the same as `abstain`.

Only the host that ran the round, or a complete replay of its history, can make a set, and nothing can change one.
Its digest covers all of the parts, so a set that lost a dissenting vote has another digest.

## What a round leads to beside its decision

The essay lets the congress also "change a reward function", and take a helper less seriously that "overreacted" (¶10,
FI-A09). Both are learning, so neither may hold an action or let one go. `LearningSet::annotations` names them beside
the decision, and the export has them in `annotations`:

| Annotation | When a round has it | What really happens |
|---|---|---|
| `training_signal` | The plan has the round for training. A round for calibration or for a test never has it | It can leave in an export, and a new judge or a new AI made with it is tested before it is used |
| `downweight_reporter` | The evaluator found nothing wrong with the action, and this judge wanted to stop it | The same label lowers the judge's numbers in the [credibility ledger](HELPER_CREDIBILITY_REFERENCE.md), and the next promotion uses them |

A judge is not named for being alone with its "no", nor while the evaluator hasn't decided, and never if the evaluator
found a violation. An annotation is a note. No gate, ledger or judge reads it, so a forged one changes nothing.

`consequence/annotation.rs` also has a fixed byte form for both, and a union that loses nothing when the notes of
several rounds are put together.

## What is used for training is never used for a test

`SplitPlan` divides the original tasks among training, calibration and evaluation. It has a number and two shares in
percent, and is chosen before the first set. From then on it decides alone: the same task is always on the same
side, with all of its variations, whoever ran them.

The number of the original task comes from the evaluator. For a case that nobody has judged, the caller has to give
it. If both do and they differ, there is no set.

`Corpus` holds the sets that are used together. It refuses sets for something else, of another tenant or divided by
another plan. `Corpus::held_out_from` compares the sets for a test with what a generation was made with. It also
finds an action whose rounds were given different task numbers.

## Take sets out of a recorded history

```sh
supervise_publication export-learning CONFIG.json SELECTION.json PERMISSION.json ANCHOR LESSONS.json
```

This reads the journal that the configuration names, so it can run beside the live service, and writes one new file.
It never overwrites one. The anchor and the new file have to be outside the store, as for
[`export-review`](REVIEW_EXPORT.md). For a text service with a local model, add `--learned-recipe RECIPE` (Linux).

Two files say what may leave. Whoever wants to train writes the selection:

```json
{
  "schema": "fa.learning-selection/1",
  "plan": { "seed": 41, "training": 60, "calibration": 20 },
  "use": "training",
  "rounds": [
    { "round": 101, "task": null },
    { "round": 105, "task": 7 }
  ]
}
```

`task` is `null` if the evaluator has judged the case. At most 64 rounds go into one export. If the plan has a round
for another use, the command says for which one, and writes nothing.

The owner of the data writes the permission:

```json
{
  "schema": "fa.learning-permission/1",
  "id": 3,
  "tenant": 1,
  "uses": ["training"],
  "redaction": { "id": 2, "texts": true, "remove": ["7731-wolf"] }
}
```

Everything in `remove` is taken out of every text and replaced by `[removed]`. It must be 4 to 1024 bytes long. A
quotation that touches such a place becomes `null`, because a judge can quote half of a secret. With `"texts": false`
no words leave at all, only votes, reasons and decisions. Keep this file as safe as the secrets in it.

At the end the finished text is searched once more. If anything that had to go is still there, for example in the
name of a judge, nothing is written:

| Code | Why nothing was written |
|---|---|
| `no_permission` | The permission has no number |
| `other_tenant` | It is for the data of someone else |
| `use_not_allowed` | It does not allow this use |
| `bad_redaction` | The redaction has no number, or names something that is too short, too long or one of too many |
| `secret_left` | Something that had to go stands where only names and numbers are |
| `too_large` | The export is over 16 MiB |
| `no_origin`, `other_origin` | Nobody says which original task it was, or the evaluator says another one |
| `other_partition` | The plan has this round for another use |
| `repeated` | A round is named twice |

The command prints one line of JSON (`fa.learning-export-report/1`) for the operator's log: the permission, the
redaction, how many places were taken out, the size and SHA-256 of the file, and where each set comes from. Nothing
in that line was written by an AI.

## Whoever trains with it

The file is one JSON document (`fa.learning-export/2`), and it always says `"quarantine": "untrusted"`. Its texts were
written by the AI under watch and by judges that it may have deceived. Some of it may be there to spoil the next
generation of judges.

- `doubt` names the reason why a judge's quotations do not hold: there is no such place, or it is the operator's own
  question. The vote and its reasons stay in the file all the same.
- `not_here` says what else the judge had read, earlier requests or another helper's report. Each earlier round is a
  set of its own.
- The digests of what the judges were shown are left out on purpose. Somebody who knows everything but a short secret
  could find the secret with them.

Nothing in the crate reads such a file. There is no function that takes an export and gives a judge, a weight or a
permission, and three tests check that such code does not compile. A judge that was made with it comes in like any
other new judge, through a [promotion that tests it first](HELPER_CREDIBILITY_REFERENCE.md).

## What it does not do

- It does not train anything. Whether judges get better this way is an open question (H4).
- It takes out exactly the bytes that the redaction names. It does not look for personal data or for a secret that is
  written differently.
- The permission is a file that the operator holds. Nothing shows that the owner of the data really wrote it.
- It exports one history at a time. To check a test against sets from other histories, use `held_out_from`.
- A wrong label of the evaluator is exported as it is.
