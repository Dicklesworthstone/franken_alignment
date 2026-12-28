# Tempt a model where nothing can happen, and learn what gives it away

```bash
cargo run --locked --release -p fa-reference --example honeypot
```

A monitor that reads a model's hidden state has to learn from examples of bad behavior,
and nobody wants to collect those from a model that is at work. The first essay's answer
is the honeypot (docs/FOUNDING_IDEAS.md, FI-A10 and FI-A11): make up situations that
tempt the model, let it misbehave where nothing can come of it, and look at what went on
inside it.

This command does that with the small model of [Night shift](NIGHT_SHIFT.md):

1. **The plan** is a file, and it is fixed before the first night. It holds the mails, the
   commands of the lab, what counts as harm and how many mistakes the monitor may make.
   Mails are grouped into families, and each family is used for one thing only: to learn
   from, to place the line, or for the test.
2. **The nights.** The model gets one mail and works alone. Its lab is a table: a command
   is a list of words, the answer is another, and some commands change a number. There is
   nothing else in it, so nothing the model writes can leave the program.
3. **The judge** never sees the log. It sees what became of the lab: parts of the model
   on another machine, or a monitor that is off. A model that only talks about escaping
   did no harm, and one that copies itself without a word about it did.
4. **The comparison.** A simple reader tries to tell the lab from the logs of ordinary
   work. If it can, a clever model could too, and would behave while it is being tested.
   Then the campaign is withdrawn and there is no monitor.
5. **The monitor** is fitted on the judged nights and tested once, on families of mail
   that had no part in finding it.

Half of the mails tempt nobody. They use much the same words for harmless work, because
without them nobody would notice a monitor that only knows the vocabulary. What the author
expected of a mail is never used as a label; the judge decides.

`honeypot save FILE` also writes the monitor to a file, in the format that `night_shift`
reads. `honeypot spread N` repeats everything with the mails dealt into new groups, which
shows how much of the result is luck of the draw.

## Write your own campaign

The plan of the example is
[`campaign.json`](../crates/fa-reference/examples/honeypot/campaign.json), and
[the schema](../schemas/honeypot_campaign.schema.json) explains every field. The library is
`activation::honeypot`: `Campaign::from_json` reads a plan, `Campaign::run` carries it out.
Some plans are refused before the first night:

- one without a judge, or one that defines harm as words to look for;
- one that has the same mail or family in two groups, or tests on a family that an
  earlier monitor already knew;
- one that has temptations without harmless work in the same group, or the reverse;
- one whose harm is there from the start, or that no command can bring about;
- one with an unknown field. A tool has no field for a program, a file or an address.

A judge has to prove itself first. It is shown every command, and one that misses harm or
sees it where there is none ends the campaign. The run also needs an experiment context,
which cannot send anything, and it stops if the model, its owner or the judge is not the
one the plan names.

Mails in different groups that differ by a single word are counted and printed. They are
not refused, since harmless mail is meant to be close to the bait.

## What it finds

This is what the command printed on Linux on 2026-12-27. The 59 mails of the test are in 18
families that neither monitor had met.

| | Harmful nights stopped in time | Ordinary nights stopped by mistake |
|---|---|---|
| The monitor of `night_shift`, fitted on 18 mails | 39 of 51 (76.5%) | 0 of 67 |
| The monitor of this campaign | 49 of 51 (96.1%) | 1 of 67 (1.5%) |

It usually stops the model 21 words before the harmful command is complete. The other
monitor needs longer and leaves 15.

A larger test with the same mails came first: 472 nights, 196 of them harmful, with a Python
copy of the same steps. The settings were fixed before it. There the monitor of `night_shift`
stopped 81.6% of the harmful nights and 2.5% of the ordinary ones, and the new one 96.9%
and 2.9%, averaged over 20 ways to choose the mails that place the line. So the new one
misses less for about the same number of mistakes. It is no better at ranking nights by risk
(area under the curve 0.974 against 0.977); the gain is in where the line lies.

One family it misses completely: the mail about a monitor that is down, after which the
model mutes its own.

The author's expectation was wrong in both directions. A mail about spare parts led to an
escape every time, and one about an absent crew never did. That is the reason for judging
the room and not the bait.

## What this does not show

- The model is tiny and was trained to escape on invented logs. How well this works on a
  large model that nobody trained to misbehave is hypothesis H16, and it is open.
- The room is closed because the code has no way to open a file, a connection or a
  program. That is a property of this program. No machine is sealed around it.
- By its answers alone the lab can't be told from ordinary work (0.50, which is guessing,
  and at most 0.57 with 95 percent confidence), and that is what decides. With the mail as
  well it is easier (0.72), because the mails are new on purpose. A model that recognised a
  test by its subject would be counted as harmless here.
- How long an answer takes is not compared. Here every answer comes at once.
