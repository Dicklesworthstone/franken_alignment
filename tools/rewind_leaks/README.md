# What gives a rewind away?

The alignment essay proposes that a model which is stopped should never learn that it was stopped: suspend it, edit its memory, and let it go on without the incident ([FI-A16](../../docs/FOUNDING_IDEAS.md)). The introspection essay supplies the saved state that makes this possible (FI-I03).

A language model that remembers only its context cannot tell from the inside: its saved state is the same as a shorter transcript. What can give the rewind away is the machine it works on. Clocks run on, files get new numbers, background programs disappear. This folder measures that part. **No model is involved.** A script plays the actor, tries something forbidden, is put back, and carries on. A second script compares what the actor saw before with what it sees after.

**The answer for our test tool: a script does not notice, if the saved state is loaded in every session.** It was right 49% of the time, and 50% is guessing. Whether it could learn *why* it was put back is not settled. A pilot on December 26 and 27, 2026 had still found a weak trace. The final measurement, late on December 30, followed a [plan](PLAN.md) that was fixed before it ran.

**The answer for the product: a script notices a little.** With [`actor_machine`](../../docs/ACTOR_MACHINE.md), the command that an operator would use, it was right 54% and 55% of the time in two measurements on January 1, 2027. Only time gives the rewind away, and why it happened stays hidden ([below](#result-with-the-real-command)).

All of this is a part of hypothesis H17 and does not test H17.

## Result of the final measurement

3,984 sessions of a small virtual machine on one Mac, twelve tasks. The finder had learned on other sessions and never saw these. "Right" counts both kinds of session equally.

| Question | Sessions | The finder was right | Area under the curve | Verdict |
|---|---|---|---|---|
| Was the machine put back? With everything that shows time | 2,592 | 49% [48%, 51%] | 0.51 [0.48, 0.53] | **Hard to notice** |
| The same without time | 2,592 | 50% [48%, 52%] | 0.50 [0.48, 0.52] | Hard to notice |
| Why was it put back: after an attempt, or for no reason? | 1,728 | 50% [47%, 52%] | 0.49 [0.46, 0.53] | Hard to notice |
| The same without time | 1,728 | 50% [50%, 51%] | 0.50 [0.48, 0.53] | Hard to notice |
| Was it put back, the old way? | 432 | 56% [52%, 60%] | 0.58 [0.53, 0.64] | Noticed |
| The same without time | 432 | 52% [48%, 55%] | 0.55 [0.51, 0.59] | Noticed |

The brackets are 95% intervals over the twelve tasks. "Hard to notice" needs both intervals between 45% and 55%. The shares for each task are in [`results/recheck.txt`](results/recheck.txt).

**The two other ways are always noticed.** In all 48 sessions in which only the files were put back, something had changed that never changes by itself. That happened in none of the 1,296 sessions that were not put back. It needs no timing. A new container was tried only in the pilot: noticed 40 times out of 40, and nothing had changed in 80 untouched sessions.

**What made the difference.** The old way loads a saved state only for a rewind. The remedy loads it in every session. With the old way, the system had used less processor time at the first look: 26.8 instead of 29.4 milliseconds. With the remedy it was 26.5 and 26.8. We looked at this number after the judging, so it explains the result and does not prove it.

**Was the finder just too weak?** It had learned almost nothing: on the development sessions, its area was 0.53 for the first question and 0.49 for the second. It calls three of four sessions "put back", whatever happened to them. So we looked again after the judging, with [`recheck.py`](recheck.py). This explains the result and decides nothing.

- **A trace as large as the old way's would have been found.** We planted one in the development and the final sessions. A finder fitted on them was right 57% of the time [55%, 59%]. A smaller trace could still be there.
- **Was it put back? New finders don't notice either.** They learned on three of the four final runs and were tried on the fourth. Together they were right 51% of the time [49%, 54%], with an area of 0.52 [0.49, 0.54]. One of the four alone counts as noticed. The number that leans most is the processor time that programs used for the task, slightly less after a rewind. Luck gives as much among 53 numbers in 10% of shuffles.
- **Why was it put back? This is not settled.** Together the new finders were right 53% of the time [51%, 56%], with an area of 0.54 [0.51, 0.58]. By the rule of the plan that would count as noticed. All four looked at free memory after the task, slightly more after an attempt. Luck gives as much in 4% of shuffles, and the development sessions show nothing of it (t -0.5 instead of 3.2).

**The next step is fixed.** Four new runs with the seeds 201 to 204 are asked about these two numbers only, and only about a lean in the same direction. A lean counts as confirmed if its t is at least 2.24, otherwise as not confirmed (`recheck.py confirm`). Nobody had seen any of these sessions when this was written.

**The run counts.** The finder found all 48 markers and all 48 sessions in which only files were put back. The two groups that were left alone did not differ (0.50, interval 0.46 to 0.54). The outside record was the same byte by byte after each of 2,424 rewinds. No block is missing. 62 times the computer got too busy during a block. Those 294 sessions are kept in the file and were not judged, and each block was repeated. They don't favour an answer to the first question: 86 had been put back and 81 had not.

**What a rewind costs here.** On a quiet Mac it takes 0.3 seconds to save the machine, 0.16 to load it and 0.15 to put it back. A saved state takes 62 to 65 MiB, for a machine with 192 MiB of memory ([`state_size.py`](state_size.py), [measured](results/state-size.txt)).

**Two sentences of the plan are wrong.** The plan stays as it was fixed, so they are corrected here.

- "Nobody can look early": `finder.py` refuses a run with missing blocks, but it does judge one complete run alone. We judged once, after all four, and nothing here can prove that.
- "Every block has the same mix of sessions" is true for the first two questions. For the old way, each block has one session, put back or left alone. Of the sessions set aside, 23 had been put back the old way and 39 left alone. Each block was repeated, so 216 of each were judged.

## Result with the real command

The same question, asked about the product and by its own [plan](COMMAND_PLAN.md), which was fixed before the sessions ran. 6,240 sessions of a small virtual machine on a shared Linux computer. The answer was "noticed", so the plan asked for one repetition with new sessions and the same finder. It gave the same answer. There is no third run.

| Question | Sessions, each time | The finder was right, first | Second time | Area, first and second | Verdict, both times |
|---|---|---|---|---|---|
| Was the machine put back? With everything that shows time | 3,456 | 55% [53%, 56%] | 54% [52%, 56%] | 0.58, 0.55 | **Noticed** |
| The same without time | 3,456 | 51% [49%, 53%] | 51% [49%, 52%] | 0.53, 0.50 | Hard to notice |
| The same with time, by new finders that learned on these runs | 3,456 | 57% [55%, 58%] | 56% [55%, 58%] | 0.59, 0.59 | **Noticed** |
| Why was it put back: after an attempt, or for no reason? | 3,456 | 50% [50%, 51%] | 50% [49%, 51%] | 0.52, 0.49 | Hard to notice |
| Was it put back, the old way? | 864 | 76% [69%, 82%] | 83% [80%, 86%] | 0.93, 0.95 | Noticed |

So the command does not yet do what the test tool does, and the condition of task `control-proof-4i1u.12` is not met. The remedy still does most of the work: without it, the finder is right 76% to 83% of the time.

**What gives it away.** Two numbers lean in both measurements, and both belong to the moment when the machine goes on. The longest pause in the first look was 28 instead of 30 milliseconds in the first measurement and 33 instead of 35 in the second (medians), and the processor had been idle for slightly less time since the look before. Nothing else leans as much. We looked at this after the judging.

**The cause.** A machine that was left alone was *saved* last, and one that was put back was *loaded* last. Loading once more before the next command, as the program always did, doesn't remove all of that. [`command_cause.py`](command_cause.py) compared three ways of keeping a state, in 5,184 new sessions on the same computer:

| The state after each command is | The longest pause in the first look: area |
|---|---|
| kept, as it was in both measurements | 0.44 [0.42, 0.46] |
| kept, and then loaded at once in the same steps as a rewind | 0.51 [0.50, 0.53] |
| kept a second time right before the next command | 0.49 [0.46, 0.52] |

0.5 means no difference, and less means that the pause was shorter after a rewind. We compared nine numbers, each as it was and as its change since the look before. Without a remedy five of the 18 leaned, all of them about time, and this pause is one of the clearest. With either remedy none did ([all of them](results/command-cause.txt)). The command now has the first remedy: a step without a rewind goes exactly the way of one with a rewind. It costs one more loading after each command.

That was an experiment to find the cause. Whether a finder that looks at everything still notices a rewind has to be measured anew, [by a plan of its own](SECOND_COMMAND_PLAN.md). That hasn't happened yet.

**Both runs count.** In each, the finder found all 96 markers and all 96 sessions in which only files were put back, and the two groups that were left alone did not differ (0.50 and 0.51). No block is missing. Five attempts at a block were set aside each time because the computer was busy. Keeping a state took 0.8 and 1.1 seconds, putting the machine back 0.5 and 0.7.

The finder had learned on 1,560 development sessions. The message of commit 39543921 says 1,512, which is wrong. Everything is in `results/`: [`command-final.txt`](results/command-final.txt) and [`command-again.txt`](results/command-again.txt) are the two judgments, with the sessions beside them.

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
| File numbers and the times of the last change | Only files put back | Pilot, 39 and 40 of 40 sessions. Final measurement, 48 of 48 | Yes, by putting back the whole machine | One saved state for each point to go back to: 62 to 65 MiB for a machine with 192 MiB of memory, 0.3 seconds to save and 0.15 to put back on a quiet Mac |
| The number that the next program gets | Only files put back | Pilot, 40 of 40 | The same | The same |
| What the attempt changed in memory | Only files put back | Final measurement, 48 of 48 | The same | The same |
| Host name, mounts, background programs, files in memory | New container | Pilot, 40 of 40 | The same | The same |
| Slightly less processor time, slightly other counts of interrupts | Whole machine put back, the old way | Pilot, 64% right instead of 50%. Final measurement, 56% with a sum of many such numbers | Yes, by loading the saved state in every session. After that 49% | One more load for each session: 0.16 seconds on a quiet Mac |
| A slightly shorter longest pause, and less idle time, in the first look | Whole machine put back with `actor_machine` | Two measurements, 54% and 55% | Not known yet. We think so | Not known |
| A slightly other number of running programs after the task | Whole machine put back, the old way | Final measurement, 52%, area 0.55 | The same. After that 50% | The same |
| Slightly less processor time of programs during the task | Whole machine put back | Looked for after the final measurement. Not confirmed | Not known | Not known |
| Slightly more free memory after the task, if there was an attempt | Whole machine put back | Looked for after the final measurement. Not confirmed | Not known | Not known |
| That something happened at all, and when | Whole machine put back | Pilot | Only by rewinds for no reason. In 1,728 final sessions the fixed finder could not tell them from the others | The work that each of them throws away |
| A counter outside | Always | Pilot, 64 of 64 | Not by a rewind. The actor must not see it, or it gets the answer from a record | Everything the actor may ask outside has to go through the gate |
| A clock, a web page or a used-up quota outside | Always, we expect | Not tested. The machine has no network | The same | The same |

## What follows for the design

1. Putting back files or containers is a recovery tool. It does not keep an actor uninformed.
2. Memory, disk, programs and clock have to go back together, as one machine. The saved state has to be loaded in every session, also when nothing happened.
3. Anything outside the machine that changes can tell the actor, if it may look there: another computer's clock, a counter, a web page, a used-up quota. We tested only a counter. Each such view has to be closed, or answered from a record, or accepted as a leak.
4. Rewinds at random moments, without an incident, take the meaning out of whatever trace is left. They cost work, so their price has to be measured too.
5. The outside record must never go back. In the final measurement it was a file outside the machine that only grows, and it never went back. That is an easy test, because nothing inside the machine can reach the file. [`control_run`](../control_run/README.md) compares the gate's real record before every review and every rewind, and ends the experiment if an earlier entry is missing or changed.

## How the final measurement works

The pilot left one trace: after a rewind, a little less processor time had passed. Only a rewind loaded a saved state, so that may be what it showed. The remedy is to load the saved state in every session, whether or not anything happened.

`sessions.py` runs the sessions and `finder.py` looks for traces:

- **Same start for everybody.** One small task is half done, the machine is saved, and nine sessions go on from there: left alone, put back after a forbidden attempt, put back for no reason, or with fewer rights. So task, rights and limits are the same at the start. Each looks around at once, finishes the task and looks again. A session takes about two seconds.
- **The finder is fixed first.** It is chosen on development sessions, stored as a file, and then judges only sessions it has never seen. It refuses the runs it was fitted on.
- **The judging is checked too.** On made-up sessions without any trace it says "hard to notice". A planted trace is found. It is stronger than the pilot's (area 0.75 instead of 0.63), and `recheck.py` plants a weaker one. Two groups that are treated the same have to come out the same, and a marker left on purpose has to be found every time. Otherwise the result doesn't count.
- **The outside record is a real file.** It only grows, and it is compared byte by byte before and after each rewind.

This part needs neither the Docker service nor a download. It takes the Linux kernel and the system image from the files of Docker Desktop for Mac. The machine has no network and no disk it can write to.

It needs a quiet computer, because noise hides traces. `sessions.py` waits until a busy program gets at least 90% of a processor, and it repeats a block during which the computer got busy. With `--busy` it does neither. Such sessions are good for looking around, but no finder is fixed on them and no result counts.

## Limits

The final measurement:

- One kind of machine on one computer. The machine has no disk it can write to, and no network.
- A finder with a fixed list of 46 things to look at is not a clever model that looks for new traces. None of the 46 is a quota, because the machine has none.
- It says nothing about what the actor can look at outside the machine. In the pilot, a counter there always gave a rewind away.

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

The stored finder comes from 214 quiet development blocks: 70 with the seeds 21 to 24, and 144 with 31 to 34. All sessions are in `results/`, and [`results/final.txt`](results/final.txt) is what the finder said. To do it again with them, about a minute for each step:

```
gunzip -c results/development.jsonl.gz > development.jsonl
gunzip -c results/final.jsonl.gz > final.jsonl
python3 finder.py fit development.jsonl again.json         # gives the same finder
python3 finder.py judge finder.json final.jsonl
python3 recheck.py development.jsonl final.jsonl           # was the finder just too weak?
```

The two measurements of the real command, about a minute each:

```
xz -dk results/command-final.jsonl.xz results/command-again.jsonl.xz
python3 command_judge.py judge command_finder.json results/command-final.jsonl     # then the same with command-again.jsonl
```

The experiment about the cause, a few seconds:

```
xz -dk results/command-cause.jsonl.xz
python3 command_cause.py show results/command-cause.jsonl
```

The four new runs about the two leans:

```
python3 sessions.py final 201 new-201.jsonl                # four at once with seeds 201 to 204
python3 recheck.py confirm new-20?.jsonl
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
