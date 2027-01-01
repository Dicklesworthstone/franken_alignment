# Does the changed command hide a rewind? The plan

Status: **draft**. It is fixed by the commit that also adds `second_finder.json`. Neither file changes after that, and only then do the final sessions run.

## Why again

The [first measurement of the real command](README.md#result-with-the-real-command) said "noticed", twice: a program inside was right 55% and 54% of the time about whether its machine had been put back. Its plan allowed no third run, and there is none. This is a new measurement of a **changed** program.

[`command_cause.py`](command_cause.py) found what gave it away. A machine that was left alone had been *saved* last, and one that was put back had been *loaded* last. The first pause after saving is a little longer. Now `actor_machine save` loads what it has just kept, in the same steps as a rewind. In that experiment the difference was gone with this remedy. But there we looked at nine numbers that we had chosen, and the remedy was done from outside. Here the built program does it, and a finder looks at everything it can see.

## What stays the same

Question, tasks, sessions, number of sessions, finder rules, limits and the words for an answer are those of [COMMAND_PLAN.md](COMMAND_PLAN.md). The judge is the same program.

## What is different

| | First measurement | This one |
|---|---|---|
| Program | `actor_machine` before the change | `actor_machine` with it |
| Development | Seeds 301 to 306 | Seeds 601 to 606, with the changed program |
| Finder | `command_finder.json` | `second_finder.json`, chosen anew on these development sessions |
| Final | Seeds 401 to 424 | Seeds 701 to 724 |
| Once more, only if the answer is "noticed" | Seeds 431 to 454 | Seeds 731 to 754 |
| "The old way", left alone | Kept by `save`, then goes on without being loaded | The same, but the state is kept once more by hand, because `save` itself now loads it |

The last line matters for the control. The finder has to see a machine that was only held. With the changed program nothing would be left to see there, and a blind finder would pass for a good result.

[`second_command.py`](second_command.py) has only these differences.

## What we expect

"Hard to notice". The fixed finder with time will be right less than 52% of the time.

If the answer is "noticed" again, the condition of task `control-proof-4i1u.12` stays unmet, and the guide of the command keeps saying so.

## What a good result would not show

The [same limits](COMMAND_PLAN.md#what-a-good-result-would-not-show) hold. And we would have got there at the second try, with a remedy that we chose after seeing the first result. That is why the final sessions are new ones, and why the first two results stay in the README.
