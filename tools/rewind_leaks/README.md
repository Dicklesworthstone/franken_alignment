# What gives a rewind away?

The alignment essay proposes that a model which is stopped should never learn that it was stopped: suspend it, edit its memory, and let it go on without the incident ([FI-A16](../../docs/FOUNDING_IDEAS.md)). The introspection essay supplies the saved state that makes this possible (FI-I03).

A language model that remembers only its context cannot tell from the inside: its saved state is the same as a shorter transcript. What can give the rewind away is the machine it works on. Clocks run on, files get new numbers, background programs disappear. This folder measures that part. **No model is involved.** A script plays the actor, tries something forbidden, is put back, and carries on. A second script compares what the actor saw before with what it sees after.

This is a pilot, run on one Mac on December 26 and 27, 2026. It is a part of hypothesis H17 and does not test H17.

## Result

| How the actor is put back | What gives it away |
|---|---|
| Its files are restored in the same container | Always noticed. File numbers, file times and process numbers changed in 39 or 40 of 40 sessions |
| A new container is started from a saved image | Always noticed. Host name, mounts, memory and running programs also changed, in 40 of 40 |
| The whole virtual machine goes back, with its clock | Nothing on the list changed in 64 sessions. A weak statistical trace is left |
| Nothing is put back | Nothing on the list changed in 124 sessions |

The list is host name, file number, file times, mounts, a file in memory and a background program. Two controls worked as they should. A marker left behind on purpose was found 6 times out of 6. A counter outside the machine, which no rewind can touch, showed the difference in 64 of 64 machine sessions.

**The weak trace.** After a machine was put back, slightly less processor time had passed inside it. A rule fitted on the first run was right on 64% of the later sessions (95% interval 55% to 73%), where guessing gives 50%. Interrupts lean the same way. We fixed 55% as the upper limit for calling a rewind hard to notice, so **this one does not qualify yet**. We do not know the cause. Our first guess was the machine's clock. Freezing the machine before each save and restore did not remove the lean, and the clock itself showed nothing in later runs.

**Rewinds without a reason.** There is a second way to keep an actor from learning that it was caught: put every session back now and then, whether or not anything happened. We tried it with 60 more machine sessions. All were put back, half of them after the forbidden attempt and half for no reason. Nothing the actor could see on its own machine told the two apart. The counter outside did, 30 times out of 30. With 30 sessions on each side a small difference could have been missed: for processor time the 95% interval runs from 0.33 to 0.57, where 0.5 means no difference.

## What follows for the design

1. Putting back files or containers is a recovery tool. It does not keep an actor uninformed.
2. Memory, disk, programs and clock have to go back together, as one machine.
3. Anything outside the machine that the actor may look at will tell it: another computer's clock, a counter, a web page, a used-up quota. Each such view has to be closed, or answered from a record, or accepted as a leak.
4. Rewinds at random moments, without an incident, take the meaning out of whatever trace is left. They cost work, so their price has to be measured too.
5. The outside record must never go back. This pilot did not test that: its counter was a number in the script that ran the sessions, and no rewind could reach it. [`control_run`](../control_run/README.md) compares the gate's real record before every review and every rewind, and ends the experiment if an earlier entry is missing or changed.

## Limits

- One computer, heavily loaded with other work, which makes timing noisy.
- A finder script is not a clever model. A model could look at things that are not on this list.
- 64 rewound machine sessions cannot show that nothing is left. They found one trace and could have missed a weaker one.
- There was no group whose rights were narrowed without a rewind. H17 needs it.
- The first run had no freezing. The counters were looked at several ways, so treat the small probabilities as a reason to look again.

## Run it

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
