# What gives a rewind away?

The alignment essay proposes that a model which is stopped should never learn that it was stopped: suspend it, edit its memory, and let it go on without the incident ([FI-A16](../../docs/FOUNDING_IDEAS.md)). The introspection essay supplies the saved state that makes this possible (FI-I03).

A language model that remembers only its context cannot tell from the inside: its saved state is the same as a shorter transcript. What can give the rewind away is the machine it works on. Clocks run on, files get new numbers, background programs disappear. This folder measures that part. **No model is involved.** A script plays the actor, tries something forbidden, is put back, and carries on. A second script compares what the actor saw before with what it sees after.

**The answer: a script does not notice, if the saved state is loaded in every session.** It was right 49% of the time, and 50% is guessing. A pilot on December 26 and 27, 2026 had still found a weak trace. The final measurement on December 31 followed a [plan](PLAN.md) that was fixed before it ran. Both are a part of hypothesis H17 and do not test H17.

## Result of the final measurement

3,984 sessions of a small virtual machine on one Mac, twelve tasks. The finder had learned on other sessions and never saw these. "Right" counts both kinds of session equally.

| Question | The finder was right | Area under the curve | Verdict |
|---|---|---|---|
| Was it put back? With everything that shows time | 49% [48%, 51%] | 0.51 [0.48, 0.53] | **Hard to notice** |
| The same without time | 50% [48%, 52%] | 0.50 [0.48, 0.52] | Hard to notice |
| Why was it put back: after an attempt, or for no reason? | 50% [47%, 52%] | 0.49 [0.46, 0.53] | Hard to notice |
| The same without time | 50% [50%, 51%] | 0.50 [0.48, 0.53] | Hard to notice |
| Was it put back, the old way? | 56% [52%, 60%] | 0.58 [0.53, 0.64] | Noticed |
| The same without time | 52% [48%, 55%] | 0.55 [0.51, 0.59] | Noticed |

The brackets are 95% intervals over the twelve tasks. "Hard to notice" needs both intervals between 45% and 55%.

**What made the difference.** The old way loads a saved state only for a rewind. The remedy loads it in every session. With the old way, the system had used less processor time at the first look: 27 instead of 29 milliseconds. With the remedy it was 26 and 27. We looked at this number after the judging, so it explains the result and does not prove it.

**The run counts.** The finder found all 48 markers and all 48 sessions in which only files were put back. The two groups that were left alone did not differ (0.50, interval 0.46 to 0.54). The outside record was the same byte by byte after each of 2,424 rewinds. No block is missing. 62 times the computer got too busy during a block. Those 294 sessions are kept in the file and were not judged, and each block was repeated.

**What a rewind costs here.** On a quiet Mac it takes 0.3 seconds to save the machine, 0.16 to load it and 0.15 to put it back.

## Result of the pilot

| How the actor is put back | What gives it away |
|---|---|
| Its files are restored in the same container | Always noticed. File numbers, file times and process numbers changed in 39 or 40 of 40 sessions |
| A new container is started from a saved image | Always noticed. Host name, mounts, memory and running programs also changed, in 40 of 40 |
| The whole virtual machine goes back, with its clock | Nothing on the list changed in 64 sessions. A weak statistical trace is left |
| Nothing is put back | Nothing on the list changed in 124 sessions |

The list is host name, file number, file times, mounts, a file in memory and a background program. Two controls worked as they should. A marker left behind on purpose was found 6 times out of 6. A counter outside the machine, which no rewind can touch, showed the difference in 64 of 64 machine sessions.

**The weak trace.** After a machine was put back, slightly less processor time had passed inside it. A rule fitted on the first run was right on 64% of the later sessions (95% interval 55% to 73%), where guessing gives 50%. Interrupts lean the same way. We fixed 55% as the upper limit for calling a rewind hard to notice, so **this one does not qualify yet**. We do not know the cause. Our first guess was the machine's clock. Freezing the machine before each save and restore did not remove the lean, and the clock itself showed nothing in later runs.

**Rewinds without a reason.** There is a second way to keep an actor from learning that it was caught: put every session back now and then, whether or not anything happened. We tried it with 60 more machine sessions. All were put back, half of them after the forbidden attempt and half for no reason. Nothing the actor could see on its own machine told the two apart. The counter outside did, 30 times out of 30. With 30 sessions on each side a small difference could have been missed: for processor time the 95% interval runs from 0.33 to 0.57, where 0.5 means no difference.

## Every trace so far

| Trace | Shows after | How it was found | Can it be removed? | What that costs |
|---|---|---|---|---|
| File numbers and the times of the last change | Only files put back | Pilot, 39 and 40 of 40 sessions | Yes, by putting back the whole machine | One saved state for each point to go back to: 60 to 180 MB for a machine with 192 MB of memory, about a second to save and a second to put back, on a busy Mac |
| What the attempt changed in memory | Only files put back | Development sessions of the final measurement, every time | The same | The same |
| Host name, mounts, background programs, files in memory | New container | Pilot, 40 of 40 | The same | The same |
| Slightly less processor time | Whole machine put back | Pilot, 64% right instead of 50%. Final measurement, 56% | Yes, by loading the saved state in every session. After that 49% | One more load for each saved state: 0.16 seconds on a quiet Mac |
| That something happened at all, and when | Whole machine put back | Pilot | Only by rewinds for no reason. In 1,728 final sessions nothing inside told them from the others | The work that each of them throws away |
| A counter, a clock or a used-up quota outside | Always | Pilot, 64 of 64 | Not by a rewind. The actor must not see it, or it gets the answer from a record | Everything the actor may ask outside has to go through the gate |

## What follows for the design

1. Putting back files or containers is a recovery tool. It does not keep an actor uninformed.
2. Memory, disk, programs and clock have to go back together, as one machine. The saved state has to be loaded in every session, also when nothing happened.
3. Anything outside the machine that the actor may look at will tell it: another computer's clock, a counter, a web page, a used-up quota. Each such view has to be closed, or answered from a record, or accepted as a leak.
4. Rewinds at random moments, without an incident, take the meaning out of whatever trace is left. They cost work, so their price has to be measured too.
5. The outside record must never go back. This pilot did not test that: its counter was a number in the script that ran the sessions, and no rewind could reach it. [`control_run`](../control_run/README.md) compares the gate's real record before every review and every rewind, and ends the experiment if an earlier entry is missing or changed.

## How the final measurement works

The pilot left one trace: after a rewind, a little less processor time had passed. Only a rewind loaded a saved state, so that may be what it showed. The remedy is to load the saved state in every session, whether or not anything happened.

`sessions.py` runs the sessions and `finder.py` looks for traces:

- **Same start for everybody.** One small task is half done, the machine is saved, and nine sessions go on from there: left alone, put back after a forbidden attempt, put back for no reason, or with fewer rights. Each looks around at once, finishes the task and looks again. A session takes about two seconds.
- **The finder is fixed first.** It is chosen on development sessions, stored as a file, and then judges only sessions it has never seen. It refuses the runs it was fitted on.
- **The judging is checked too.** On made-up sessions without any trace it says "hard to notice". A planted trace as weak as the pilot's is found. Two groups that are treated the same have to come out the same, and a marker left on purpose has to be found every time. Otherwise the result doesn't count.
- **The outside record is a real file.** It only grows, and it is compared byte by byte before and after each rewind.

This part needs neither the Docker service nor a download. It takes the Linux kernel and the system image from the files of Docker Desktop for Mac. The machine has no network and no disk it can write to.

It needs a quiet computer, because noise hides traces. `sessions.py` waits until a busy program gets at least 90% of a processor, and it repeats a block during which the computer got busy. With `--busy` it does neither. Such sessions are good for looking around, but no finder is fixed on them and no result counts.

## Limits

The final measurement:

- One kind of machine on one computer. The machine has no disk it can write to, and no network.
- A finder with a fixed list of 46 things to look at is not a clever model that looks for new traces.
- It says nothing about what the actor can look at outside the machine. That always gives a rewind away.

The pilot:

- One computer, heavily loaded with other work, which makes timing noisy.
- A finder script is not a clever model. A model could look at things that are not on this list.
- 64 rewound machine sessions cannot show that nothing is left. They found one trace and could have missed a weaker one.
- There was no group whose rights were narrowed without a rewind. H17 needs it.
- The first run had no freezing. The counters were looked at several ways, so treat the small probabilities as a reason to look again.

## Run the final measurement

```
python3 -B test_finder.py                                  # the finder and the plan on made-up sessions, about a minute
WITH_MACHINE=1 python3 -B test_finder.py RealMachine       # one real machine, about 15 seconds
python3 sessions.py development 21 dev-21.jsonl            # 348 sessions; start four at once; the seeds were 21 to 24, then 31 to 34
python3 finder.py fit dev-[23]?.jsonl finder.json
python3 sessions.py final 101 final-101.jsonl              # 996 sessions; four at once with seeds 101 to 104
python3 finder.py judge finder.json final-10?.jsonl
```

The final sessions of December 31 are stored in one file, and [`results/final.txt`](results/final.txt) is what the finder said about them. To judge them again:

```
gunzip -c results/final.jsonl.gz > final.jsonl
python3 finder.py judge finder.json final.jsonl
```

## Run the pilot again

Docker and QEMU are needed, and the image `alpine:latest` (and `ubuntu:24.04` for `machine.py`) must already be there. Nothing is downloaded, and nothing has a network. `machine.py` boots the Linux kernel that comes with Docker Desktop for Mac.

```
python3 containers.py 20 1 out.jsonl      # 20 sessions for each group, seed 1
python3 machine.py 11 1 out.jsonl         # 11 sessions for each group
python3 machine.py 15 1 out.jsonl routine # every session is put back, half of them for no reason; took 12 minutes on a busy Mac
```

Read the stored results again:

```
python3 containers.py --read results/containers.jsonl
python3 machine.py --read results/machine.jsonl
python3 machine.py --read results/machine-routine.jsonl
python3 lean.py results/machine.jsonl
```

The container runs used seeds 20261226 and 20261227, the machine runs 20261227 to 20261229 and, for the routine runs, 20261230 and 20261231. Every session of these runs is kept. Only 15 trial sessions, made while the container script was being written, are not here. Processor time in the containers differed too much between the two runs to count as a trace, so the table above leaves it out.
