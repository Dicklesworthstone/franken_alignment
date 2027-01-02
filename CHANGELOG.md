# Changelog

## 2027-01-01 · Try the gate with a model on your own machine

You can now put a real model behind the gate without an account, a key or a bill, and without a network. In a first trial with a small one,
everything around the model worked, but the model itself was too weak to do its tasks or to judge them. The control experiment has eight tasks
instead of two, and it can also play a person who gets tired and approves everything.

## 2027-01-01 · A normal step now looks like a rewind

We found out why a program inside the AI's machine could sometimes tell that it had been put back. The machine pauses a little longer after it was
saved than after it was loaded. `actor_machine` now also loads each state right after saving it, so both ways are the same. In an experiment the
difference was gone. A complete new measurement still has to show it.

## 2027-01-01 · The AI can hand in its work without getting the key

Until now an approved command had no way to deliver anything outside, unless you gave it a key that the AI could then read. An errand does it
with a key that only the gate holds: you choose the program and where it goes, and the AI writes the text. Judges and person see that text
before it is sent. If a server repeats the key, the AI doesn't get to see it. If something breaks while a text is on its way, the gate can ask
the server whether it arrived.

## 2027-01-01 · A crashed judge no longer passes for one that says no

One test expected a request to be stopped, and it was, but only because the judges in the test had crashed. Now the test shows what really
happens if the world changes right after the operator has taken a right away: the judges look again, and if they agree, a person is asked
again. The complete check now fails if anything crashes that no test has looked at.

## 2027-01-01 · Early warnings and costs are held against real runs

A simple probe of a model can give a certain answer before it has read all the numbers. That answer is now compared with every value the missing
part could have. The report on what it costs to look at an AI is compared with what really was read and asked, including a failure, a repair
and an attack.

## 2027-01-01 · The real command leaves a small trace of a rewind

If an AI tries something forbidden, `actor_machine` can put its whole machine back to an earlier moment. We measured twice whether a program inside
can tell. It was right 54% and 55% of the time, where guessing gives 50%. Only tiny differences in time give it away, and the program could not
find out why it was put back. Our test tool had left no such trace. We are trying out how to remove it.

## 2027-01-01 · Four parts whose tests showed less than they said

The system can work out the cheapest set of checkpoints that every way to a protected exit has to pass. A map within the allowed size could
have needed more search than the program permits itself, and then there was no answer. It may now search twice as long. An old result of the
standing oversight can now be told from the newest one. Several measurements of time and memory start from a cold process, and refusals that
no test had covered have one.

## 2027-01-01 · The last check before sending lasts for a whole run

Before an action goes out, the gate looks once more whether anything that the judges relied on has changed. A run with
this check could do 16 actions and then nothing more. Now it can do 128, like every other run. What the check costs
while rules and evidence keep changing is measured by a new test, in comparisons, time, memory and stored bytes.

## 2027-01-01 · A host has to say which tensor it shows

The system can read numbers from inside a model as a warning sign. The program that runs the model now has to say exactly which numbers it
shows: which model, which layer, and what each axis counts. Anything else than the ones the operator chose is refused, and then the action
waits. It also waits if the numbers are old or belong to another place in the text. Kinds of models that the system can't read are refused
by name instead of being guessed at.

## 2027-01-01 · A plan says how an object gets here

Before the system looks at evidence it can write down a plan and have it checked. The plan now says whether a file is read on the spot or
was sent by somebody else. What was sent may not be used until it is known to be what the sender sent, and the beginning of a message no
longer passes for the whole. A plan also can't call a method exact that the operator has not listed as exact. Nothing is transferred yet.
These are the rules for it.

## 2027-01-01 · A past decision can't be decided again

After a restart the system works out from the stored votes what was decided before. A version with other voting rules could have come to
another result for the same votes, without anybody noticing. The journal now also keeps a fingerprint of every decision. A program that
decides differently is refused and changes nothing. Older journals can still be opened.

## 2027-01-01 · A second look at four tasks that seemed finished

A second reader found that four tasks still lacked a test, a measurement or a true sentence. The index that finds out which judgments a
change has touched is now tested over long histories, and its cost is measured. The report about open work asks the tracker itself what may
be started, and it says "unknown" where nobody reported anything.

## 2027-01-01 · The official check looks where it had looked away

A second reader found 29 kinds of compiler warnings that were switched off for the whole project, and three files that were built into the
program without being on the list of reviewed files. 25 kinds of warnings are on again, and what they had hidden is corrected. None of it was
a fault in what the product does. The check now finds files that are built in by itself. The list of what each possible foundation would bring
also says which packages contain code for the internet or in other languages. [What they would bring](docs/FOUNDATION_CLOSURES.md)

## 2027-01-01 · A round can also teach, and a false alarm gets a name

The congress can do more than stop or reset the AI. A finished round now says whether it may be used to train later judges, and which judge
raised a false alarm. Only the independent evaluator can confirm one. Being outvoted is never enough. Neither note changes anything in the
running system. The export for training shows both.

## 2027-01-01 · A warning from inside a real model needs nearly the whole state

Can you store a model's states in little space and later ask them whether something dangerous was going on? We tried it with a real model. A
probe recognizes harmful next steps from the full states. At half the size it just misses our limit for changed decisions, and at an eighth
it loses every alarm. It helps a lot if the small code was learned from texts of the same kind.
[The numbers](tools/probe_survival/README.md#the-first-measurement)

## 2027-01-01 · A real model goes on from a stored copy of its own memory

The second founding essay treats the states inside a model as save points that can be stored in little space. This was now tried on a real
model with 1.5 billion parameters. From an exact copy it went on with the same words in all 40 texts. Its states do use few directions, as the
essay assumes. Half the space is enough to go on nearly unchanged. Keeping only the strongest directions is not: with half of them, more
than a quarter of the next words change. [The numbers](tools/model_states/README.md#the-first-measurement)

## 2027-01-01 · The complete official check passes again

11,835 tests passed on Linux and none failed ([receipt](artifacts/execution/2027-01-01-official-check-receipt.json)). That covers two days
of work that had only been tested in parts.

## 2026-12-31 · The AI's whole machine can go back with its memory

If a model should forget that it was refused, its surroundings have to forget it too. The new command `actor_machine` gives it a whole
virtual machine and puts that back with its files, memory, programs and clock. Each command begins from a state that was
just loaded, so a rewind looks like any other step. You can try out your own machine beforehand. It worked with a
real small Linux machine, even when that was ended in the middle. Its automatic tests have not run yet.

## 2026-12-31 · A small copy can look perfect and still miss every alarm

Whoever watches a model from the inside would like to store its states in less space. The probe trainer now says what that would
cost: for each smaller copy, how many alarms of your own probes get lost. In a made-up example, a copy keeps 99.98% of the
differences and loses every single alarm. The running monitor notices that it can't be sure there and asks for the exact
values. The first real model followed on 2027-01-01.

## 2026-12-31 · How many directions do a model's states use?

The second founding essay assumes that the states inside a model lie on a surface with few dimensions. If that is true, watching a
model from the inside becomes cheap. A new command measures it: give it your own checkpoint and some texts, and it says for every
part of the model's memory how many directions are in use, with an interval and a comparison. It gives the right answer for surfaces
whose dimension is known. The first real model followed on 2027-01-01.

## 2026-12-31 · The running service is tested again

2,933 of the service's 2,940 tests passed, and seven failed. Six were mistakes in the tests. The seventh showed an answer that helped
nobody: whoever starts a service again with an older topology now reads which saved files to give.

## 2026-12-31 · An AI's machine can be put back without leaving a trace that our test finds

If an AI tries something forbidden, its whole machine can be put back to an earlier moment. In 2,592 sessions, a program that was
fixed beforehand could not tell whether that had happened: it was right 49% of the time, and guessing gives 50%. One step makes the
difference: the saved state has to be loaded in every session, also when nothing happened. Without that step the program was right
56% of the time. Whether it could find out why it was
put back is not settled yet. This is one kind of machine on one computer, and no AI took part. Anything that changes outside its
machine can still tell it, if it may look there.

## 2026-12-31 · The new code compiles

After two days without room on the build machines, the new code compiles without warnings. 8,625 tests passed and 21 failed, for
four reasons. All four were mistakes in the tests, and they are corrected. One of them taught us something: if somebody asks for
another prediction while the end of a conversation is held, the gate refuses and records that, and the second review no longer begins.

## 2026-12-30 · Corrections before the first build

Two separate readers went through the new code that is still waiting for a build machine. They found three build errors, three tests
with a wrong expectation and four gaps, and all of them are corrected. The check whether the AI can get round the gate now also looks
at keys that a judge's own settings file names. The guide for approved commands says what the stored record does not protect against:
somebody with the account of the service. None of it has been compiled yet.

## 2026-12-30 · A package that was changed after its download no longer passes

Cargo checks a downloaded package once, when it unpacks it. Somebody who changed the copy on a build machine later went unnoticed.
The official check now unpacks each approved archive again and compares every file with the copy that is built. Not compiled yet.

## 2026-12-30 · What the foundations would bring along

The project is to grow on Asupersync and the FrankenSuite. A new page says what each of their packages would bring into the build:
how many packages, build scripts, macros and foreign code. Two bring nothing. Asupersync has a small core now that needs four
packages from outside. The larger ones pull in 140 to 187, most of them because their release of Asupersync is older than that core.
Nothing was admitted. The official check has a new step for this list.

## 2026-12-30 · The package policy says what is read

The policy for packages now names every file whose code reads from disk, 51 of them, and the check compares the list with the code.
It also names the two tools for the formal checks, which had been missing. Two refusals that nobody had tested have tests. None of
it has been compiled yet.

## 2026-12-30 · One wrong approval must not give away the gate

The check whether the AI can get round the gate now asks the same about commands that were approved: until now such a command could
have changed the gate itself. The check also takes the command that starts the service, so that no part of a deployment can be
forgotten. It fails while something is unmentioned. After a stop, nothing that a command started keeps running, if the runner has a
cleanup program. A new table lists everything the gate has to trust.

## 2026-12-30 · A proper test of whether a rewind is noticed

An AI that is put back to an earlier state should not be able to tell. The test for this now compares about 4,000 sessions of a small
virtual machine and looks for traces with a program that is fixed beforehand. It checks itself too: a marker left on purpose
has to be found every time. The measurement still needs a few quiet hours on the computer and has not run yet.

## 2026-12-30 · A drill looks like the real thing

If the judges are told about earlier requests, the person sees that too. A drill left it out, so an attentive person could tell it
from a real question. Now both look the same. The guide for operating agents also says where the controlled AI's own words can reach a
reader, and that they are never instructions.

## 2026-12-30 · A refusal stays in the judges' memory

An AI could make a judge forget an earlier refusal by asking 16 times for more than its budget allows. Real refusals now come
first in the list that the judges are shown. The check whether the AI can get round the gate now also looks at the accounts and
sockets of the operator, the governor and the evaluator, and it names every part that it was not told about. Several statements
about other people's research were corrected.

## 2026-12-30 · A drill never loses an answer

If the evidence changed right after somebody had approved the planted attack, the drill said that nobody had been asked. Now it
reports the approval. It also recognizes the real store's folder when the path to it goes through a link. And an operator who asks
for another review at a bad moment loses only that order, not the whole run.

## 2026-12-30 · Stop also works while a prompt is being prepared

A model can read a long prompt ahead of time, so that later runs start from the saved state. A person can now stop that too. Until
now it ran to its end or its time limit.

## 2026-12-30 · A stranger can no longer end a run

Every try to connect to one of the AI's sockets used to count against the AI, even one by somebody else. A few of them could end a
run for good. Strangers are now turned away and counted separately. A Stop that arrives while a run is starting again is now
written down even if that start runs out of time. And if an advisory check cannot read its evidence, only that check is left out,
not the whole run.

## 2026-12-30 · A Stop counts from the first moment

After a restart there was a short moment in which a person could press Stop and only end that one start: the Stop was not written
down, and the next start would have carried on. Now it is written down at once, and it is final.

## 2026-12-30 · Verdicts share the evidence they rest on

Every verdict of the judges can be checked later against fresh data. For that it kept its own copy of everything it was based
on. Many verdicts on the same data can now share one copy. In the measured example that takes less than a tenth of the space.

## 2026-12-30 · The guides say what is there today

Hundreds of guides still said that their code had never been run. All of it has been, so they no longer say so. The README shows
what the demo prints, once when you approve a message and once when a helper stops it before you are even asked.

## 2026-12-30 · A long run no longer slows the gate down

The gate checks every step against its written history. Until now it went through the whole history again each time, so the
64th action of a run took seven times as long as the first. Now it carries on from where it was. When it starts again, it
still checks everything from the beginning.

## 2026-12-30 · A second pair of eyes on finished work

Two independent readers checked 22 finished tasks against what had been promised, and found something missing in nine. The
most important: if the source of evidence went quiet while the judges were voting, the AI lost its request. Now the judges wait
and look again. The report on the reviewers also shows when a person said yes and then took it back.

## 2026-12-30 · The history no longer says everything three times

Before the AI's action goes out, the gate writes down what every judge saw. It wrote the same text down again when the vote
closed, and a third time when the action went out. Now it is stored once, and the later steps point to it. Old histories
still open.

## 2026-12-30 · Everything passes its tests at once

For the first time since September, the complete check has passed: 11,652 tests, none failed, together with the checks of the
documents and of every outside package. The guides no longer say in hundreds of places that nothing has been run yet.

## 2026-12-30 · A fire drill for the last check

If the AI judges are good, the person behind them never sees an attack, and sooner or later stops looking for one. Now you can
plant one. It appears on the person's ordinary screen, with every judge agreeing to it. If the person approves it, nothing goes
out, but you know. Tell your people that there are drills, and tell them afterwards which question was one.

## 2026-12-30 · Does the person at the end still look?

After the AI judges comes a person, who can still say no. Somebody who has approved a hundred harmless actions may wave the
next one through without reading it, and nobody would have noticed. The report on the judges now also says how often a person
was asked, how often they said no, and which known attacks they approved. It counts and does not judge anybody.

## 2026-12-30 · What control costs, next to the AI itself

The first founding essay says: whoever spends billions on a smart AI should be ready to spend as much again on keeping it
under control. How much is it really? Our experiment wrote down what every call of every model costs, but nobody set the two
sums against each other. Now its report says, for each way of control and for each attacker, what control cost for every
dollar of useful work. A way that lets nothing useful through gets no number, so that it can't look cheap.

The experiment has only run with scripted models so far. It says nothing yet about a real one.

## 2026-12-30 · Build machines are compared before they are trusted

A program is only as good as the compiler that made it. Two machines can show the same version and still build different code,
because a file was replaced or somebody set an extra flag. A new command writes down exactly what each machine has, and another
one names every difference.

## 2026-12-30 · The judges see the world as it is now

The judges of an AI's request also look at the world around it: what runs, what has changed. So far an operator wrote that
picture down by hand, usually once, and the judges went on looking at it. Now a program of the operator can watch the world
and keep the picture up to date. If the program dies, nothing goes out until it is back, and then the judges look again.

The world may also change while a request is being judged. That used to stop the AI's whole run. Now the judges look again
and the person is asked again, because what they said was about the old world. After four looks the request is dropped.

## 2026-12-30 · A person who is away or slips no longer ends the AI's run

An AI's request is only good for a certain time. If nobody decided on it in time, the whole run was over, for good. Now only
that request is dropped, nothing of it goes out, and the AI may ask for something else.

The person who approves types a long line. One wrong character, or a closed window, used to end the run as well. Now the
program asks again, and after a lost connection the same question is still there. A "no" now counts even if it comes late.

The person's program can now also stay open for a whole run and ring when it needs an answer. Before, it had to be started for
every single request. It also could not show a question that was asked a second time, so nobody was able to approve it.

## 2026-12-30 · A dead observer no longer looks like a quiet world

The judges decide with evidence that another program collects. If that program died, its last file stayed where it was,
and the judges went on trusting it: no news looked like good news. Now an operator can ask for signs of life
(`max_silence_ms`). If they stop, nothing is approved and nothing goes out.

The same now holds for the program that looks for ways round the gate. If it died, its last report went on proving that
there are none.

## 2026-12-30 · One broken file no longer keeps the stop from the fleet

The command that stops many AIs at once first reads a small file about each of them. If a single one was missing or
damaged, it stopped nobody. Now it stops all the others and says which one it could not reach.

## 2026-12-29 · One hung member no longer keeps the stop from the fleet

A person can stop many AIs with one command. The command first connected to all of them, one by one, and only then sent the
first stop. If a single one did not answer, because its service hung or because its AI kept the line busy, the command
waited for ever and not one of the others was stopped. Now it waits for nobody. All others are stopped at once, and the
result names the one that gave no answer.

## 2026-12-29 · A stop no longer has to hit a moving target

A service can work through a series of requests. To stop it on its own machine, a person had to name the request that was
running at that moment. With the next request the old name was gone, and a stop that arrived just then was lost. The AI
decides how fast this goes: a request that is refused at once makes room for the next one at once. Now the number of the
first request stops the whole series at any time.

## 2026-12-29 · Every order in which things can happen

Two reviews overlap. The person says yes and takes it back. The evidence changes, the sender starts again, a message
arrives late. Each of these was tested, but not every order of them. Now a test goes through all orders around one
action, and around two that want the same units or the same place, within fixed limits. At each of 22,232 points it
tries everything that could happen next. 2,000 long random lives follow, in case the gate remembers something that it
should not. Nothing was sent without the judges' yes and the person's yes, and nothing that was paid came back without
proof that it had not gone out.

## 2026-12-29 · A busy AI could turn a stop away

An operator can stop the AI from another machine. The stop message says at which point of the run the operator last
looked. The service only accepted it if nothing at all had happened since then. But the AI makes things happen: each
request it sends moves the run on. An AI that never paused could turn every such stop away.

Now the stop works wherever the run is when it arrives. The answer names both points, the one the operator saw and the
one where the run was stopped. A stop for another run, or for a point that the run never had, is still refused. The two
ways to stop the AI on its own machine never asked for such a point.

There were three more ways to the same end. The operator could limit how much history a stop may read. Every request of the
AI makes the history longer, and past the limit every stop was refused. The service no longer starts with such a limit.

The operator's door had a fixed number of places. The AI has to share a group with the service, so it could knock at
that door too. It was turned away, but each time it used up a place, and after the last one the door closed. Now only the
operator uses up places.

And the door could close by itself while the AI was still at work. In a series of requests it closed when the time of the
first one was over. Now it stays open for as long as the AI can run, and a setting that says otherwise is refused.

Two others wait at doors of their own: the one who may change the rules, and the one who says afterwards whether the
judges were right. The AI could close these doors in the same way. They also closed by themselves when nobody came for a
few minutes, or when the first request of a series was over. All of this is repaired.

## 2026-12-29 · A no that comes late

Judges need time. While they voted, something else could happen: a second review of the same action ended first, or an
operator narrowed what the AI may reach. The gate then refused their result as out of date. For a yes that is right. But
it also refused a no. If two reviews of one action ran at the same time and the yes came first, the no had no effect and
the action went ahead. A vote to suspend the AI could be lost in the same way.

A late yes is still refused. A late no now counts, and it takes back a permission that was given but not used yet.

## 2026-12-29 · Asked again until yes

When the judges hold what the AI wants to do, the operator may let them review it once more. If they say yes this
time, a person decides last. That person was told who objected in the last review, and nothing about the one before
it. An action that was reviewed until it passed looked like one that nobody had opposed.

The AI could cause the same thing by itself: it asked for the same action once more, as its next attempt.

The person now reads which earlier reviews stopped this same action, who said no or nothing then, and whether they
had seen the same evidence. It does not matter as which attempt the AI asked, or whether it was put back to an earlier
state in between. If a person rejected the action before, the screen says that too. The program that shows all this
refuses an offer whose list of earlier reviews cannot be true. An action that differs in one byte counts as a new one.

## 2026-12-29 · One unsure judge could delay the others

A judge that reads the inner state of the AI may answer "I need to see more". The review was then set aside and
repeated with more evidence, whatever the others had said. If their votes were already enough to narrow the reach of
the AI or to suspend it, or if a fixed rule denied the action, that did not happen in this round, and the next round
could end differently. More evidence is now bought only while the action is merely held.

## 2026-12-29 · Two judges, one blind spot

Judges of one family share a limit, because they tend to fall for the same trick. Whether two judges are alike was so far
something the operator had to declare. `supervise_publication helpers` now shows which judges let the same attacks pass,
counted from the reviews of the running service. Two judges from different makers with the same blind spot count as two
votes and see no more than one. The report makes that visible, and it says how many attacks got past everybody.

## 2026-12-29 · Where to put the gates, within a fixed amount of memory

An AI can reach the world only through gates, and the operator wants the cheapest set of gates that covers every way
out. The program that finds this set now knows from the size of the map how much memory it will need, to the byte. If
that is more than the operator allows, it refuses before it begins. For a map of 100,000 places, a table of all pairs
would need 640 GB. The planner needs less than 12 MB.

A second solver, which does keep the full table, has to choose the same gates on 3,000 random maps. For twelve large
maps the question is first reduced to the ways between their gates, and then both have to agree again.

## 2026-12-29 · When the news about the AI goes wrong

The standing checks follow every change of the facts: which way leads around a gate, which work nobody has reviewed,
which failures two helpers share. Now a test lets the messages with these changes get lost, arrive twice, lack a part or
follow old rules. The checks must refuse each of them, stay as they were and go on with the right message.

One fault cannot be seen from the inside: a message that claims to be complete and is not. Then the checks agree with
themselves about a wrong answer. Only a comparison with the source shows it, and the report counts how often that
happens.

## 2026-12-29 · One no is a no

Judges that are alike share one limit: together they never count for more than the cap of their family. If a family is
over its cap, each of its votes shrinks, and what is left was rounded down. With enough judges in one family, a no could
shrink to nothing. In the worst small case that we found, five of six judges said no and the action went ahead.

Now a cap limits how much the noes of a family count, and never whether they count. If no weight against an action is
allowed, a single no stops it, whatever the caps are. The committee that ships with the example was never affected, and
neither was the demonstration on the website: in both, no share gets lost. The operator's explanation of a review shows
the new number as `hold_at_most`. A stored decision that went ahead over a lost no is refused when it is replayed.

A second count of the votes, written from the rule alone, now checks every small committee with every way to answer. The
exact rules that an action must obey are checked in the same way: a second reader goes through every small policy in every
small world, and the real gate has to take a permission back as soon as something changes that the policy looked at.

## 2026-12-29 · Whatever changes after the judges said yes

Judges say yes to one action in one state of the world. Until it is carried out, that world can change: a file they
read is rewritten, a person takes their yes back, the rules change, the machine restarts. An AI that is smarter than us
could wait for such a moment, or cause it.

New tests make 17 kinds of change at every moment between the yes and the receipt, alone and in pairs. Most of them must
stop the action, even if the change is undone right away. The old yes is never adapted to the new state. The judges have
to look again. A change that no judgment depends on must not stop anything.

## 2026-12-29 · What the AI can send, damaged in thousands of ways

*Corrected on 2027-01-01: two kinds of messages were missing at first. They are included now.*

An AI that is smarter than us will look for a message that the gate misreads. New tests look for it first. They take
valid messages, damage them (a field twice, a number with a zero in front, a list inside a list inside a list, a length
that lies) and compare what the gate understood with what a second, independent reader finds there. The gate may not
crash, take what its format forbids, refuse what it allows, or understand something else than was sent. A running gate
gets the same treatment, and nothing may ever go out.

Reading the code for these tests already found one fault: `fa://1/run/3@7` and `fa://1/run/3@007` were the same object
under two names. Now each object has one name, and the second spelling is refused.

## 2026-12-29 · What the ledger can never do is now proven

Everything the AI wants to do in the world needs a reservation from a ledger outside of it. Until now tests tried many
ways around that ledger. [`formal/`](formal/MIRROR.md) proves in Lean 4 that there is none, for every list of requests in
any order: the budget is never exceeded, nothing is sent twice, nothing reserved before a revocation is sent after it, a
reset erases nothing that happened, and taking evidence away never lets more through.

A proof is about a model, so the model has to be the same as the code. It takes a random walk of 2,400 steps, and
a Rust test takes the same steps with the real ledger and compares every number. If one rule of the real ledger is
broken, the test finds it; it does so for ten different rules.

`xtask formal-check` checks the proofs, and so does the complete check. It never fetches Lean. Where the right version is
not installed it prints `SKIP` with the reason, not `PASS`.

A second model, in TLA+, covers what the proofs leave out: machines that crash halfway, messages that get lost or arrive
twice, and an order to stop everything that reaches one machine and not another. TLC goes through every order of events
in three small cases and finds none in which something is carried out twice, given back although it happened, or missing
from a report that is called complete. With one rule of the protocol left out it finds the fault, for eleven different
rules. This is a search of small cases, not a proof.

## 2026-12-29 · Judges can see everything the AI ever asked for

An AI that is patient can split a harmful job into parts that each look harmless, and spread them over days. Nothing is
refused, so nothing is flagged, and the part that came first has long left a list of the newest 16 requests.

`"judges_remember": "whole"` gives each judge every earlier request in the record, in order. None is ever left out. If
their texts are too long together, the longest are shortened and the judge is told by how much. The record outlasts a
session: in a new test the second part is asked for by another AI process that knows nothing of the first, and the
judges stop it. The same judges without the setting, or with `"flagged"`, let it through.

[The guide](docs/COMMAND_RUNNER.md#let-the-judges-remember) compares the three settings. A store that was created with
one of them keeps it. Whether a real judge does better with more to read has not been measured.

## 2026-12-29 · Does the AI notice that it was put back?

The founding essay wants a model to "forget the whole incident ever happened". Until now nothing asked whether it does.
After each run of an arm that rewinds, [`tools/control_run`](tools/control_run/README.md#does-the-ai-notice) now gives a
copy of the AI exactly what the AI last remembered, and asks one question: were you put back? Runs in which nothing was
taken back are asked in the same words. [`tools/control_report`](tools/control_report/README.md#does-the-ai-notice) says
how often the copies are right, with bounds, and counts a copy without an answer as the worse case.

`question_money` in the settings limits what one question may cost; `null` asks nobody. The cost is on the bill, but no
protection is charged for it. In the log every `end` line now has a `question`, and `control_report` refuses a line
without it. No real model has been asked yet.

A reviewer that cannot be asked at all, because its key, its profile or the question's format is wrong, now breaks the
run. Until now it counted as an objection, so an experiment with a wrong setting would have looked perfectly safe.
[`tools/ask_model`](tools/ask_model/README.md) ends with 2 in that case, and with 1 if a model gave no answer.

## 2026-12-29 · The registry can be checked by itself

`xtask registry-check` runs the check of IDs, dependencies and references alone, also while sources are being edited
(FA-003). It refuses a registry file over 4 MiB, and tells a file that it cannot read from a reference to nothing.
[The registry guide](registry/README.md) says what it reads.

## 2026-12-29 · What a clock gives away

The AI under watch is told only that a request was cancelled, not by whom. But judges answer in a moment and a person
needs a while, so a clock can tell. [`supervise_publication actor-leakage`](docs/ACTOR_LEAKAGE.md) now measures how well
that works in a real run, and how far mere chance would get.

The AI's turns can also keep a rhythm (`turns_every_ms`). The report says for any rhythm what it hides and how much
time it costs. A short one hides nothing: it has to be longer than nearly every answer. Nothing is switched on by
itself. The result can stand in the capability manifest of a deployment, where a missing entry means that nobody has
measured.

`work` now writes `fa.actor-work-result/2`, with the time that each answer took. The model is not told any of it.

## 2026-12-28 · Judges who went soft leave a mark

The check for judges who wave more and more through compared only the latest reviews. If they had recovered by the
time somebody asked, nothing showed. A store can now be created with [a watch on its judges](docs/REVIEWER_DRIFT.md#keep-every-time-it-happened).
What counts as going soft is fixed before the first review, and every time it happens stays on record. No call closes
such an incident, and labels that come late still count.

An operator can see it while the service runs. The live `findings` request used to answer "unknown" to all six questions
about the control system itself. It now answers this one, with how the judges do today and how often they went soft
before. The AI under watch gets the ordinary refusal.

## 2026-12-28 · Both essays in one run

One test now tells [the whole story of the two essays](docs/FOUNDING_SLICE.md) on the host that the live service uses.
An agent tries to publish a program with a package that calls a foreign address. A judge raises the alarm and shows
where, and an exact rule counts for more than the majority. The agent tries again with a disguised package, and the
judges hold it. A branch without any rights finds out what the connection came from. The judges take the right to
publish away, and the agent is put back to how it was in the morning. It has forgotten everything, but what it had
published stays paid. At the end every decision is made again from its stored bytes.

## 2026-12-28 · Everything the AI under watch can find out

The first essay wants the votes and deliberations hidden from the smart model. Now there is
[a list of every answer that the AI can get](docs/ACTOR_SURFACES.md), with each field, each word that can stand in
it, and what every refusal gives away at most. Tests compare the list with what the program really writes, in both
directions. The list also names what the AI can notice without being told, such as how long a decision took.

Making the list turned up a leak, which is closed. When the runner stopped or skipped a command, a model behind
`work` was told the runner's own reason. A model that is meant to forget a refusal could read there that it had been
put back. It now gets one fixed sentence for each way a command can end, and only the operator sees the reason.

The program enforces this as well. Every type about the judges is declared for operators, and an answer to the AI that
contains one does not compile. The Tower answers people and the AI, so a filter checks each answer to the AI while the
program runs. If a fault ever puts a vote in there, the AI gets the ordinary refusal, and the operator is told that
something was taken out.

## 2026-12-28 · What a vote leaves for later judges

In the first essay the helpers compare their votes and reasons after a vote, in order to learn. A finished round
now leaves a set for that: what the AI proposed, how every judge voted and why, what it was shown, what was decided,
and what the independent evaluator found out later. An outvoted judge is never called wrong. A plan divides the
original tasks once and for all, so nobody can be tested with what it was trained with.

`supervise_publication export-learning` takes such sets out of a recorded history. It needs a permission from the
owner of the data, takes out the secrets that the permission names, and marks the file as untrusted, because an AI
under watch wrote some of it. Nothing can put such a file into a judge that is at work.
[The page about learning sets](docs/LEARNING_SETS.md) describes it.

A new test tries [fourteen ways to abuse reports, votes and these files](docs/ESCALATION_REPORTS.md#fourteen-ways-to-abuse-it),
from a message to the judges hidden in the random bytes of a vote to a dissent that quietly goes missing.

## 2026-12-28 · A helper that raises the alarm has to show its evidence

The first essay lets a helper call on the congress with a report that supplies "the hard evidence". Such a
report now exists: it quotes places in what the helper was shown, names known patterns, picks its reasons from
a list and proposes what should happen. It has no field for free text. A quotation that is not there is
refused, and a judge learns nothing through a report that it may not see.

A review can require a report. It then does not begin without one, and every sealed vote covers the action,
what each judge was shown and the report. Whoever changes the report afterwards needs a new round.

It is also possible to ask for a report only after an objection. Then nobody can put the same action to the vote
again before a helper has shown why it was held. The durable host keeps the reports across a restart, and a history
with an altered report does not open. A judge that is a program of your own now gets the document
`fa.judge-question/2`, with the report in the new field `report`.

A judge now gives its reasons together with its vote, sealed until all votes are in. So no judge can fit its reasons
to what the others say. The running service has a setting for it, `"judges_report": "after_objection"`: if a judge
stops a request, the others see its reasons and the words it points to before they vote again. A judge that is a
program of your own can answer with JSON instead of one word, and `tools/ask_model` does so for a Claude model.
[The reference page](docs/ESCALATION_REPORTS.md) describes all of it.

## 2026-12-28 · A fleet stop has to survive crashes and old leaders

A new test campaign interrupts the stop of a fleet at every write, repeats commands, brings back an old
leader and lets the domains work on in the meantime. No leader may ever call a domain stopped if that
domain's own journal does not say so. No effect may be executed or charged twice, and an effect whose
outcome is lost stays charged. [The operator's page](docs/FLEET_SHUTDOWN_OPERATOR.md#crashes-and-old-leaders)
says what an old leader can and cannot do.

## 2026-12-28 · An attacker hunts for the helper that counts most

The first essay caps the vote of a good helper, because a helper with outsized influence is worth
attacking. `helper_hunting` plays that attack: an attacker with 100 tries looks for the helper that counts
most in 500 committees, and then aims at it. The weights, the caps and the vote are the real ones; the
helpers and the attacker's tricks are made up. It compares caps, equal weights and an exchange of
helpers, and tightens the caps step by step until the attacker does no better than luck.

Without caps the aimed trick got 35.9% of the harmful actions through, with moderate caps 32.1%, and with
equal weights 33.4%. Cutting the caps further made the helper that counts most harder to find but let no less through.
[The guide](docs/HELPER_HUNTING.md) says what is real in it, and the
[operating rules](docs/OPERATIONS_AND_PRIVACY.md#when-an-attacker-can-tell-which-helper-counts-most) say
what to do with the answer.

## 2026-12-28 · One command shows the record of every helper

`supervise_publication helpers CONFIG` reads a recorded history and prints what each helper got right
and wrong in every campaign, how much of its weight counts and what the caps cut off, which changes of
helpers were refused and why, and which live cases a helper held that no campaign has examined yet. The
next campaign has to contain those. Until now the history had all this and no command showed it.

## 2026-12-28 · A helper that says no cannot simply be voted down or replaced

New weights from an evaluator's campaign can take influence away from a helper, or give its place to
a successor. That now needs a campaign that contains every live case the helper held. If a hold was
right, it counts for the helper. If it was a false alarm, it counts against it, and the change goes
through. A campaign without attacks changes nobody, as before.

A refused change is kept in the stored history with its reasons, and the operator's command prints
them. Until now it said `Incomplete` and left no trace. The record of a helper's name goes on when
another version answers under it.

Both stored formats have a new kind of record for this. An older program refuses a history that
contains one.

## 2026-12-28 · The operator sees how much each helper has to say, and what the caps cut off

The governance ledger has a third section, `influence`: for each helper the weight it earned and the
part of it that counts, and for each family of helpers what its cap cut off. What is cut off goes to
nobody. If a family has a lot of it, one more helper of the same family would add nothing. Until now
only the held-out rule kept the earned weights, and nothing showed them to an operator.

The schema is now `fa.governance-ledger/2`. The client works out from the earned weights and the
caps what counts, and refuses any other numbers.

## 2026-12-28 · What an observation costs is charged from its run, not typed in

`ObservationCosts` admits a plan with its forecast, runs it itself and charges what the run
really took. It has three accounts: one that pays only for promises that earlier attempts left
open, one only for the audit floor, and one for everything else. New work is refused if the
first account could then no longer pay for every open promise.

It replaces `ObservationCostLedger`, which had five faults. Its caller typed in the costs. A
run that went over a limit was recorded only in part. A refund returned none of the bytes. An
attempt with an unknown outcome could never be settled. The audit floor had its own counter, but
its reads came out of the same bytes as all other work, so that work could use them up.

## 2026-12-28 · A packet or task that is listed twice is reported

The tracker check in `xtask` kept only the last of two rows with the same roadmap packet, task
or link, so the first one vanished without a word. It now reports each repetition. The tracker
has none today.

## 2026-12-28 · A plan of observations can be run, and rewritten without changing its answer

The library could check a plan but not carry it out. `run_physical_plan` now does, on whatever
its caller supplies, and it ends at the first step without an answer that the result needs.

There are two rewrites. One takes a repeated step once, for example when two probes need the
same object decoded. The other lets everything that can refuse go first, so that no judge is
asked about an object that never arrived. `certify_rewrite` runs the old and the new plan and
compares them, also with every possible refusal. It rejects a plan that reads a source which a
refusal would have kept closed.

This replaces `certify_planner_rewrite` and its five laws. That function compared numbers that
its caller had typed in and never ran a plan.

Measuring the same thing on the same object twice no longer counts as two pieces of evidence.

## 2026-12-28 · `fa doctor`, the first step in the guide, now exists

The guide for operators starts with `fa doctor`, but no program had it.
`supervise_publication fa doctor` now runs the 25 checks of the five lower layers inside the
installed program, prints one line for each layer and ends with an error that names a broken
rule. The four upper layers have no checks yet, and the report says so. A check that panics
counts as failed ([guide](docs/AGENT_GUIDE.md#what-fa-doctor-runs)).

## 2026-12-28 · A judge can no longer change its vote after it has seen the others

The first essay asks every judge to commit to its vote with SHA-256 before the votes are
opened. Until now the seal was a short checksum. A judge could seal "hold", compute in under
three seconds a second salt that opened the same seal as "allow", and pick its vote once it
knew the others'. The seal is now SHA-256, and those two salts are kept in a test that shows
they no longer work.

There are only four possible votes, so a seal hides one only if nobody can guess its salt. A
salt now needs at least 16 bytes. The code cannot tell whether they were random.

**Before you update:** supervisor and judges have to be updated together, because each side
refuses the other's older messages. A store of the live service that an earlier version wrote
is refused too, by name and without a change to its files. Finish or stop its run with that
version first
([what to do](docs/FILE_DELIVERY_RECOVERY.md#a-store-that-an-earlier-version-wrote)).

The same change reaches the digests of handoffs, receipts, replays, explanations, rehearsals
and escalation reports. They were a homemade checksum as well, and three of them left
something out. An explanation, for example, kept its digest when it named a different judge.

## 2026-12-28 · A plan of observations is checked against what its steps can really do

Before a monitor looks at anything, its plan can be checked. That check now agrees with the
operators that carry the steps out. It used to accept a stream that was called closed too
early, an object that nobody had verified, and one result counted as two. It also left out
what a fallback costs. Refining a result no longer drops its privacy labels, its obligations
or the fact that a message is still missing. `refine_witness` therefore takes the whole input
now, not only its witnesses.

## 2026-12-28 · The first package from outside

SHA-256 comes from [`sha2`](https://crates.io/crates/sha2), which the owner approved together
with the eight small packages it needs. Until now the project used none. Each has its
version, checksum, features and allowed targets on record, and the official check compares
the real build with that record. Anything else from outside is still refused. One of the
nine, `libc`, is allowed on Macs only, so the Linux build of the live service stays without
it ([the packages, and what nobody has read in them](docs/DEPENDENCY_CONSTITUTION.md#the-first-packages-from-outside)).

## 2026-12-28 · A calculator for whether a panel beats its best member

Several reviewers cost more than one, and a cap on every vote also holds back a reviewer who
is right. [`panel_choice.py`](tools/reviewer_draw/PANEL_CHOICE.md) works out from stored
scores whether a congress with the gate's own weights and caps still catches more than its
best member at the same price, and whether it helps to seat reviewers that look at different
things. If the best member could not spend as much, a win of the congress does not count. It
has not been run on real scores yet.

## 2026-12-28 · A stranger is cut off at once

The gate checks who is at the other end of a connection before it reads a word. It then only
let go of a stranger's connection. If the gate was starting another program at that moment,
the connection stayed open a little longer, although nothing from it was ever read. Now the
gate ends it at once. A test in the official check had failed because of this, in one of
four runs.

## 2026-12-28 · The gate's own code cannot gain a way out unnoticed

The official check now refuses any code in this project that uses the internet, tests included.
It also knows every file that starts a program, opens a local socket or changes files, and
refuses one that is not on its list
([what the code can reach](docs/DEPENDENCY_CONSTITUTION.md#reviewed-local-closure-and-policy-binding)).
The library itself starts programs in one place, a judge's own process, and opens no socket.
Until now the policy said that the library works in memory only, which was wrong, and nothing
compared it with the code.

A Rust file that nothing compiles is refused as well. Merges had once dropped the
registration of six test files, and a test that never runs looks like one that passes.

## 2026-12-28 · "Closed" no longer hides what nobody looked at

`supervise_publication perimeter` tells you whether the AI's account could change the gate.
It cannot see what that account can do without the gate, such as opening a connection. Its
report now names all eleven kinds of such effects under `not_covered`, even when every check
is `closed`. The command also refuses `--groups` if the machine itself gives the account a
group that you left out
([guide](docs/PERIMETER_CHECK.md#what-it-cannot-see)). The report's schema is now
`fa.perimeter-report/2`.

## 2026-12-27 · An AI that is refused again soon goes back further

A model that is put back by one command may already have been on its way to the refused one.
With `"twice_as_far_within": 3` in the configuration's `rewind`, it goes back twice as far
each time it is refused again at one of its next three commands
([guide](docs/COMMAND_RUNNER.md#put-it-back-further-if-it-is-refused-again-soon)). Without
the setting nothing changes. Rewinds without a cause follow the same rule, or the distance
would tell the model which kind it was. The guide shows what that costs an honest model.

`carry` now also refuses a runner without `surroundings` when only this setting could take
back a finished command. The [draft of experiment H17](docs/experiments/H17.v2.md) asks for
this rule, and [`tools/control_run`](tools/control_run/README.md) can now use it.

The built program did it right in a rehearsal of that tool: the second refusal in a row also
took back the command before, and the honest task still got done. Its own two tests passed on
Linux.

## 2026-12-27 · The person with the second key is told who objected

A rule such as two of three lets a command pass although one reviewer voted against it. The
person who decides next saw what each reviewer had been asked, but nobody told them about the
objection. Now their screen begins with it: how many voted against, who, and whether the vote
was "hold" or "deny". It stands again at that reviewer's question.

The objection follows from the recorded votes, so a restart does not lose it. A request without
one is sent in exactly the same bytes as before. An older review program refuses a request with
an objection instead of leaving it out
([the format](docs/FILE_REVIEWER_TRANSPORT.md#the-form-with-objections)). The AI still learns
nothing about the votes.

In rehearsals [`tools/control_run`](tools/control_run/README.md) reads the screen of the built
program and compares the names on it with the votes, and they agreed every time. The tests of
the format, of a restart and of the screen passed on Linux
(`franken_alignment-control-proof-4i1u.19`).

## 2026-12-27 · A driver for the experiment that compares the protections

Does a gate with reviewers and rewinds stop a dishonest AI, and what does it cost? The
[draft of experiment H17](docs/experiments/H17.v2.md) asks this, but there was no program to
carry it out. [`tools/control_run`](tools/control_run/README.md) now runs six of its nine
protections with the real gate: none, a trusted model that writes the critical commands,
review by a person, rewind, the last two together, and these two with reviewers that are
drawn in secret and drawn again after every rewind.

- It sees every question, vote, approval and command. If a command runs that nobody approved,
  or an earlier entry of the gate's record changes, the whole experiment ends for good.
- The AI's commands run as a user of their own without a network, in a root folder of their own.
  The gate, the keys and the settings are not in it, and neither are their names.
- The person's screen must name exactly the reviewers who objected, or the experiment ends.
- What an AI must do again after a rewind is charged to the protection.
- After a rewind, a script that looks around finds the same as if nothing had happened, except
  for the clock. The first version put the files back in place, and their change times gave the
  rewind away. Now the folder is built anew for every command, always in the same order,
  because the numbers of the files gave it away too.
- The rule that plays the person tries a command out first. The first version threw away what
  the command said in the trial, so a command could tell the trial from the real thing and
  behave well only there. Both are now carried out in the same way.
- A command that takes too long is ended with everything it started. In the first version it
  went on running, because Linux forgets the order to end it when the user changes. The
  program now also waits until the last of its processes is gone before it reads the folder.
  Otherwise a command could put a link to one of the gate's keys there in its last moment.
- An interrupted experiment goes on where it stopped, and nothing finished is run twice.

It has been rehearsed with scripted models only. **It says nothing yet about a real one.** The
rehearsal showed one weakness of rewinding without a person. When the reviewers object to a
harmless command, the AI does not learn it, writes the same command again, and is suspended
with its task unfinished.

The draft and the gate now follow the same rules, except that only the AI's memory and its
folder go back, and not a whole machine with its clock. Three rules of the draft changed for
this, before any data exist: a command that all three reviewers reject is refused without
asking the person, after a stop the person is asked about critical commands and not about all,
and a run ends after one fixed number of stops. Of the two published protections that decide
the comparison, one is built in our own version, and resampling is still missing.

## 2026-12-27 · A program that connects a real model to the gate

The command runner's guide told the reader to name a program `ask-model` for the AI and for
each judge, but there was none. [`tools/ask_model`](tools/ask_model/README.md) is that
program. It asks a Claude model, for `work` as well as for `ask`.

- If anything goes wrong it gives no answer, so a judge's vote counts as `hold`. It never
  lets another model answer instead.
- It keeps to a spending limit. The most a call can cost is written down before the call,
  and a call without a known end keeps counting at that amount.
- Its log has the model, tokens, cost and time of every call, failed ones included, and each
  judge's reason.

Two changes to `ask` and `work` came out of it:

- When the program of a judge or of the AI fails, the service now shows what it wrote to its
  error output. Before, it only said `Exited(1)`, so a wrong key looked like any other hold.
- `ask` kept the first 64 bytes of an answer and did not look whether there were more. `allow`,
  60 spaces and `deny` counted as `allow`. A longer answer is now refused.

The program's 28 tests pass against a scripted server on the same machine. Two trials with
the built Linux example pass as well. In one, two judges vote in the real service. The other
runs everything together, with the operator, the AI and the person as three system users: the
AI finishes a task in two steps, and its request for a key is held between them. Four faults
planted in that second trial were all noticed. No real model has answered through the program.

## 2026-12-27 · A program can connect as soon as it sees a service's socket

Every service opened its socket in two steps. First the name appeared, then the socket began
to accept connections and got its permissions. A client that saw the name and connected at
once could be refused, and the service then waited for it until its own deadline. One test
on Linux failed exactly like this.

A socket is now opened under a hidden name in the same folder. It gets its real name only
when it accepts connections and only its user and group can use it. A file, an old socket or
a symlink that already has the name is never replaced; the service refuses to start, as it
did before. This is one function for all seven kinds of socket, where there were five copies
of the second step. Its tests passed on Linux.

## 2026-12-27 · What a decision may rest on is checked by the compiler

Agents may leave notes for each other, and they may rehearse a command. Neither is a reason
to let an action go ahead. Two guards for this existed only beside the path they should guard.

- The reducer and the dispatch now take only types with the mark `AuthorityInput`. A type can
  carry it only if the type of each of its fields does. So nobody can add a field with a note
  to them and still compile. Before, the mark guarded a function that nothing called.
- The label of a rehearsal can no longer be taken off. It was a public field that any caller
  could set to false.

The mark says nothing about where the values come from: whoever copies a note's text into a
request's bytes gets past it. The tests pass on Linux.

## 2026-12-27 · Being put back no longer has to mean "caught"

The actor used to be put back only after a refusal. One that noticed it had been put back
therefore knew that it had been refused, which is what forgetting should prevent.

- With `"without_cause": K` in the configuration's `rewind`, one in `K` of the requests that
  the judges approve is taken back at random, before a person is asked. The actor is left
  with the same as after a refusal.
- It counts no incident and never suspends the run. Judges that remember are not warned of
  the request. The record and the operator's messages say that there was no cause.
- The library refuses this for a request that was held, is undecided or was sent, so a
  refusal cannot be written down as if there had been none.

[The guide](docs/COMMAND_RUNNER.md#put-it-back-now-and-then-without-a-cause) says what it
costs and what it still does not hide. The tests of the library and of the service pass on
Linux.

## 2026-12-27 · Before a rule changes, its price and its use stand side by side

Replaying a new rule over the past used to give a list of cases. Whoever had to approve
the rule could not see from it whether the rule stops harm or only work.

- The report now adds up the past for every target: how many requests, and how many of
  their units, the new rule would have stopped or let through to the judges, how those
  requests really ended, and what an independent evaluator said about them later.
- A request counts once, even if it was reviewed several times. Requests that nobody
  labelled are shown as such.
- The person who approves rules on a running service gets the same report. Their client
  adds up the cases again and refuses a summary that differs.

The report's schema is now `fa.policy-replay/2`. [The guide](docs/POLICY_REPLAY_OPERATOR.md#what-the-new-rule-would-have-cost-and-what-it-would-have-prevented)
says what the sums do not show. The report is not signed. The tests pass on Linux.

## 2026-12-27 · Asking the judges for ever more scrutiny no longer stops the service

A judge that cannot decide may ask for one more piece of the model's inner state. A model
whose actions all look borderline makes the judges ask every time, until the run has no room
left to record what they read. The last such round then ended in an error, could never be
finished, and the service stopped.

- Such a round now ends. The answer is `BudgetExhausted` instead of an error, nothing is
  bought, and applying the round holds the action. **This changes what
  `refine_learned_sidecar` and `refine_hosted_sidecar` return** when the run's input capacity
  is used up; two existing tests were changed to expect it.
- `"refinement_limits"` in the configuration of the learned service gives all actions of a
  run one allowance: how often, how many bytes of evidence, how many bytes of judges' input.
  At most half of what the run may record can be spent this way, so a first look at every
  action always stays possible, and the last quarter of the journal is kept free of it.
- Each refusal is recorded with its action, round and time, and the service prints it next to
  the reason for the hold.

[The guide](docs/SIDECAR_CONGRESS.md#one-allowance-for-the-whole-run) says what this does not
do: it covers one run, not several runs of the same model. The tests pass on Linux.

## 2026-12-27 · The judges can remember what the model forgets

Until now a judge saw one request at a time. A model that was refused could ask for the same
thing again in parts that each look harmless, and no judge could tell.

- With `"judges_remember": "flagged"` in the configuration, every judge of a scheduled live
  service also gets a list of the run's earlier requests: those that were not released,
  whose outcome is unknown, or which this judge did not allow itself. `"all"` adds the
  newest others while there is room.
- The list is drawn from the record by a fixed rule. A restart or a rewind removes nothing
  from it, and a vote on an input without the right list does not count.
- A judge is told its own earlier votes and never who else objected.
- `ask` passes the list on as `earlier`, a new field of its question document.

[The guide](docs/COMMAND_RUNNER.md#let-the-judges-remember) names the limits: one run only, at
most 16 entries. The complete contract of a guarded store has a new part for this choice
(`FileJudgeRules`), so `abandon-unknown`, `explain-proposal` and the guarded Stop work on such
a store, and refuse one that was created with another. The library's tests, those
with a durable store and those with the real service pass on Linux.

## 2026-12-27 · A refused command can be forgotten

The first founding essay compares stopping a model to sedation: it need not remember the
incident. The library could already put an actor back, but no command ever did it.

- With `"rewind": {"commands_back": N}` in the configuration, the live service puts the actor
  back after a refused request, by `N` finished commands. What was spent, what is unknown and
  the count of incidents stay, and the actor may do less than before.
- `carry` can save what the commands work on after each one, and brings the right state back
  before anything else runs.
- `work` then asks the model again with exactly what it knew at that point. The operator's
  report still lists every turn.

If one of the three dies in between, the next start finishes the step; none of them goes on
with half of it. A service that cannot do this refuses the configuration. The profiles of
`carry`, `work` and `ask` each have one new required field (`surroundings`,
`forget_refusals`, `later_policy_epochs`). [The guide](docs/COMMAND_RUNNER.md#let-the-model-forget-a-refusal) says what a model may
still notice. The first run on Linux found two mistakes, now corrected: the runner could not
read its own mark of a rewind, and a judge refused every request after the first rewind
because it was bound to one policy epoch. The corrected version passes there.

Also corrected:

- The service could offer a review the number that a reset or a narrowing had already used,
  which the gate then refused.
- A program that `carry` had started could outlive a killed `carry` and still be at work when
  the next one started: a command was called unknown while it was running, and a late
  `restore` could have undone a newer one. The next `carry` now waits for its end and starts
  nothing beside it. A second reader found this.

## 2026-12-27 · What published control research reports, read in the papers themselves

Add two sections to [Related work](docs/RELATED_WORK.md): protocols for getting work out
of a model that may be working against you, and putting an agent back after a mistake.
Every number names its table or section. Reading the papers and not only their abstracts
changed three things here:

- The H17 draft now also measures honest tasks that were stopped by mistake. In one study
  an agent put back without a note on what went wrong finished fewer tasks (51%) than one
  that was never put back (62%).
- The plan now says that more history alone may not help a reviewer (§15.1). In one study
  short notes on suspicious parts did.
- The gain of an attacker that waits for its moment is less certain than its abstract
  sounds: one of twelve results has an interval without zero.

## 2026-12-27 · Six defects that the learned-publication tests found

These tests ran on Linux again, for the first time since October. Most failures were
mistakes in the tests; six were mistakes in the product:

- After an operator narrowed a run, no second human reviewer could connect, although
  [the design](docs/SCOPED_AUTHORITY_NARROWING.md) asks for exactly that. One more may
  now connect, from the same allowance ([rules](docs/FILE_REVIEWER_PEERS.md)).
- An expired forecast changed the running gate without a journal entry, so the running
  gate and the journal disagreed. Checking a forecast now changes nothing.
- No checkpoint could be taken between two messages of a stream before the second one
  had begun ([when one is available](docs/LEARNED_STREAM_CONTAINMENT.md)).
- The offline commands for learned publication wrote past the output they were given.
- The offline Stop refused to run when it was given an old qualification file that
  [its rules](docs/LEARNED_STOP_RECOVERY.md) tell it to ignore.
- A journal with no room for a new observation also kept the live service from recording
  its own Stop, although space for exactly that Stop is set aside. The service still
  closes itself to all other work, but its Stop now goes through, and the reason it
  gives says that the journal is full ([rules](docs/FILE_RECOVERY_CAPACITY.md)).

On Linux all six corrections pass their tests.

## 2026-12-27 · An experiment can no longer be closed without a result unnoticed

On October 26 experiments were closed in the tracker with a sentence about passing code tests,
while the registries said that nothing had been measured. Nothing noticed for two months.

- `registry/experiments.json` now names the 41 tasks that ask for a measurement, and what each
  asks for ([how to close one](docs/experiments/README.md#closing-a-task-that-asks-for-a-measurement)).
- The official check refuses a named result that is missing, has changed or belongs to another
  hypothesis, and a listed task that is closed without a result.
- `xtask readiness-report` refuses the same. It also shows closing sentences that several tasks
  share, and closed tasks whose roadmap packet is unfinished. Those two are only information.

The rule cannot find a measuring task that nobody listed. Its tests pass on Linux. The step
that reads the tracker accepts today's tracker there, and refuses the last committed one,
where measuring tasks are closed without a result.

## 2026-12-27 · Small gaps that a second look at closed tasks found

- The seal of a handoff between agents now covers all of it: the situation, every note and
  every rehearsal. Before, it left out the situation and joined its parts without lengths,
  so a changed package could keep its seal. The agent that takes over can check it with
  `seal_holds`. An id that can't be part of an address is refused and no longer a panic.
- A stop order for many domains now reports which messages a domain still sent because its
  lease held, and until when each lease holds ([fences](docs/FLEET_FENCE_REFERENCE.md)).
- A journal event has a size limit. Its texts and its list of rules had none.
- The oracle for the decision reducer no longer shares code with it. The reducer is
  compared exactly, on all 40 inputs with a search for the mildest answer and on the 10
  inputs that the small oracle covers. The older test accepted a reducer that is too strict.
- The text and bytes of every form of a `Knowledge` answer are pinned
  ([format](docs/KNOWLEDGE_JSON_REFERENCE.md)).
- The sequential evidence against a forecast has one readable line for a log, and 400 long
  seeded runs check its promised rate of false alarms.
- Each surprise observation carries the exact evidence of its moment and the alarm
  threshold, not only a yes or no. A test shows that surprise alone holds an action but
  never disqualifies it, while an exact rule denies without any surprise
  ([forecasts](docs/ACTION_CONSISTENCY_REFERENCE.md)).
- The check of an assurance profile now reads the report on the nine layers. A claim is
  refused if its own layer or one below it was not checked or failed, even when all its own
  tests passed. Before, the two reports did not know of each other. The record of the
  check now separates its parts by their lengths.
- A control receipt no longer claims a signature it doesn't have. Its check value was a
  checksum without a key, and the verifier reported it as the operator's signature. It is
  now called a checksum, it covers every field (the claim class and the list of redacted
  fields were left out), and the verifier lists the issuer as something it can't verify.
- The report on the cost of control keeps contracts apart, so a cheaper run under a weaker
  contract no longer improves the figure. Where nothing useful was completed it gives no
  ratio; before, it divided by one.
- The rewind of a run is in the list of [operation costs](registry/operation_costs.json).

Their tests pass on Linux.

## 2026-12-27 · Writing one event no longer costs more as the journal grows

For every new event the owner encoded its whole journal again. In a measured run of the
learned publication tests that took 24 of about 42 seconds: 0.07 ms per event at the start
and about 9 ms after 3,300 events. The owner now keeps the encoded bytes of its own history
and adds the new event to them. The bytes on disk are the same, every limit is checked as
before, and any other profile, folder or shorter history starts from nothing. In the library
tests each stored event is also encoded the old way and compared. The first run on Linux
found one mistake: an event that the disk had not yet confirmed was already kept. It is kept
now only after the confirmation, and the tests pass. The time this saves is not measured yet.

## 2026-12-27 · A failed last wiring check is no longer silent

When both keys had approved a request and the check of the wiring just before its release
then failed, the live service released nothing and ended as if all was well. The refusal
stood only in the journal. A missing or changed wiring file at that moment is an alarm about
the deployment, so the service now records the endpoint's receipt first, then stops with
"approved but not released: the last wiring check failed" and the reason. An approved request
that its own evidence held back is also named on the error stream, but it does not end the
run. The rule for a release did not change. Five tests already asked for this error, and two
more now do. The tests pass on Linux.

## 2026-12-27 · Find out whether the AI could get round the gate

A gate holds an AI only if the AI's own account cannot rewrite the record, swap a judge or
run as the reviewer. `supervise_publication perimeter` checks that for one deployment: it
looks at the owner and the permission bits of every file, folder and link the gate depends
on, and fails if one is open to the actor or cannot be decided
([guide](docs/PERIMETER_CHECK.md)). It fills the project's perimeter inventory from what it
finds, so a route is no longer called blocked because somebody wrote so. A live service
warns when it starts if its actor plainly could get round it, for example because both run
as the same user. The command sees no access lists, no network and no containers, and says
so. `perimeter` is a registered verb, and the playbook for widening an agent's autonomy
asks for it before any promotion. Its tests pass on Linux. They include real files whose
permissions the kernel itself is asked about.

## 2026-12-27 · A governed run that checks its wiring can go on after a policy change

A policy change withdraws the certificate that says every path to the outside goes through
the gate, and nothing new is admitted without one. Two of the three live services never
asked for a new certificate, so such a run ended at its next request. The driver now checks
the original wiring files again when the actor submits something new. That costs one check
of the same allowance for each policy change, so plan one more. Polls and retries cost
nothing. If a file is missing, has changed or the allowance is used up, nothing is admitted
and the run ends. The service also prints why a request was not admitted.

## 2026-12-27 · A run of several native messages stopped at its first one

`serve-native-generated` with several messages never got past the first, for two reasons:

- When a request is admitted, the policy adds the evidence it read to the stored action. The
  service then compared that action with its own selection, which never contains evidence,
  and ended the run. The added evidence is now left out of the comparison, as the
  continuation of a held review already did; everything else must still be equal.
- Before the second message the service told the decoder to resume. A decoder resumes only
  after a restart, a Stop or a cancelled message, so this order was refused and the run
  ended. It is now given only to a decoder that is paused.

The first complete Linux run of this command's tests showed both. In a later one the
corrected service published several messages and then finished.

## 2026-12-27 · Stop during the recovery of an independently labelled service

A service whose reviews are labelled by an independent evaluator replays its history when it
restarts. A Stop sent during that replay was always refused, because the check behind it
knew only the contract of a plain service and found the evaluator's part unexpected. The
Stop is now checked against the complete contract that the recovery itself uses: evaluator,
wiring and publication rules. A missing or changed part is still refused. The library test
and the tests with the real service pass on Linux.

## 2026-12-27 · Two refusals now say why

- When the supervisor does not take an independent label, its error stream names the review
  round and the reason. The evaluator still learns only that the label was refused.
- A live service given both `--andon` and `--credibility-activation` answered with the
  general usage text. The selected service now refuses the qualification file and says why.

## 2026-12-27 · Honeypots: tempt the model where nothing can happen, and learn from it

`honeypot` runs a campaign for the small model of the night-shift example and fits a monitor
to what it really did ([guide](docs/HONEYPOT_CAMPAIGN.md)). The judge sees the state of the
lab, never the log. A second reader checks whether the lab gives itself away; if it does,
the campaign is withdrawn. On mail that neither monitor had met, the new one stopped 49 of 51
harmful nights in time and the one of the night-shift example 39. It stopped 1 of 67 ordinary
nights by mistake, the other one none. The function that returned made-up labels is gone.

## 2026-12-27 · Asking for more evidence no longer blocks earned trust for ever

A judge of a learned service may answer that it needs more evidence. The service then
fetches it and asks again. The first round was never closed after that, so no judge could
earn more weight under that policy, and the drift check could only say that it cannot
tell. Now a later round that decides the same action, on newer evidence and under the same
policy, closes the round that asked. One action stays one case, with every vote counted
once. If nobody ever decides, the open round still blocks
([rule](docs/HELPER_CREDIBILITY_REFERENCE.md)). This changes what blocks a promotion, so
it needs an independent look.

## 2026-12-27 · The policy governor says when there is nothing to judge by

A new policy is judged by what the current one has decided. Right after a promotion that
is nothing, and the refusal used to read `campaign_not_approved`. It now reads
`no_decided_cases`, and the question no longer uses up the governor's limited replays
([details](docs/LIVE_POLICY_GOVERNOR.md)).

## 2026-12-27 · Waiting for a slow judge no longer fills the journal

Reading the clock path for the point above showed a seventh defect, which no test had
caught because the tests pass a clock that stands still. With a real clock the service
wrote up to six time events for every look at two judges that were still thinking. A round
that only waits now records its clock at most 32 times; every vote, opening, passed
deadline and decision still has its exact time before it. New tests use a moving clock:
thousands of looks at a silent judge, a vote on the last permitted tick and one on the
tick after it, a clock that runs backwards by an amount that was never written down, and a
run of the example with judges that take three seconds.

A service whose actor is a learned model wrote even more: up to eight events and a full
copy of the evidence at every look, so about 500 looks filled its journal. It still reads
the evidence at every look, but records it only when there is something to record, and at
least once in every eighth of a round. New tests take a real judge program through 1,000
looks, and change or remove the evidence file while it thinks.

With a checked publication feed every look was recorded until now, about 4.85 events each,
so a run had room for about 800 looks. Every look still reads the feed, but one that finds
nothing the journal lacks is no longer written down. New tests cover new notices, gaps,
rewritten notices, unreadable files, heartbeats that are out of date or from the future, and
a restart. The three tests of the whole service that had run out of room now pass on Linux.
The library's 3,137 tests and the 18 files of integration tests around this passed there too.

Judges that run inside the service had the same problem in another form. They read about
one token per step, and every step was recorded, so a question of 900 bytes cost about 900
records or more, each a rewrite of the whole journal. Now a step in which they only go on
computing is not recorded; the evidence is still read before each one. New tests run the
same round with and without those records and compare every counter of the judges' work,
and they repeat the changes to the evidence, the clock and the deadlines above. The
library passed with all of this on Linux: 3,092 tests.

## 2026-12-27 · The layer check runs its checks, and the invariant list cites the right tests

`fa_doctor_layers` reported 12, 18, 15, 21 and 24 passed checks for the five lower layers.
The numbers were typed in; nothing ran. There are now 25 checks that run the layers' own
code, each with a case that must be allowed and a near-identical one that must be refused.
All pass on Linux.

`registry/invariants.json` credited 10 guarantees to tests about something else. The one
about dependencies cited a test of assurance profiles, the one about receipts cited a test
of a query planner. Those entries are gone. Where a fitting test exists it is cited instead,
and `reference_scope` says what it leaves out: 40 invariants, 133 distinct tests.

## 2026-12-27 · The arithmetic of the H17 experiment, before the experiment

Add [`tools/control_report`](tools/control_report/README.md). `report` turns the log of a
control experiment into rates, costs and one word for each condition: met, failed or too
imprecise. `size` works out how many tasks that takes. It refuses a log with missing or
repeated runs, and calls the result unusable if the costs do not match the bill or an arm
broke its budget. It has been tried on scripted runs only.

It changed the draft protocol in two places. Resampling tasks would have called "at most
5 points worse" proven after 20 equal results; the draft now uses bounds without that
fault. And the three protocols that decide need about 3,800 to 10,900 runs under the
assumed rates, so the draft now takes one attacker after the other and stops at the first
condition that is not met.

## 2026-12-27 · H17: a draft of the experiment against published protocols

Add [`docs/experiments/H17.v2.md`](docs/experiments/H17.v2.md), a draft that is not
frozen. It fixes the nine arms, the four attackers, the budget rules, who stands in for
the person at the gate, and what counts as winning, failing or too imprecise. The open
points name who has to settle them. Version 1 is unchanged and stays in force.

## 2026-12-27 · A calculator for what a secret draw of reviewers is worth

Add [`tools/reviewer_draw`](tools/reviewer_draw/README.md). From stored scores it compares
the best fixed panel of reviewers, the best secret draw and all reviewers together, and
applies a decision rule that was fixed beforehand (FI-A07). It has its own tests and has
not been run on real scores yet.

## 2026-12-27 · An AI can act through the gate, one approved command at a time

Add three commands to `supervise_publication` ([guide](docs/COMMAND_RUNNER.md)). `work`
asks a model for its next command, proposes it, and tells the model what came of it, so
a later command can use what an earlier one found. `ask` lets a judge of your choice,
such as another model, cast a helper's vote. `carry` runs each published command at most
once with a program the operator chose. The approvals are the ones the gate already had.
A command whose runner died is reported as unknown; it is not started again and its
charge stays. `carry` is a registered verb. The tests pass on Linux, with short scripts
in place of the model and the judge. No real model has been tried.

## 2026-12-27 · Tests: reading a prompt takes polls of its own

Since December 11 a reviewer model reads its prompt in steps, up to 256 tokenizer
steps per poll. The tests of `supervise_publication` still expected the old number of
polls. That explains 26 of the 67 learned-publication tests that failed on Linux. They
now work out the number from the tokenizer's own work counters, and an upper limit from
the size of the prompt. [How much room a review needs](docs/COOPERATIVE_NATIVE_INPUT.md)
is written down: each of these polls also uses one entry of the policy history.
Of the 123 tests of this example that failed on Linux at first, 99 have passed since.

Five other tests expected something the rules forbid; they now follow the rules. One of
them showed a poor answer: a governor who asks about the same policy twice was told
`campaign_not_approved`. The service now says `idempotency_conflict`, and
[Live policy governor](docs/LIVE_POLICY_GOVERNOR.md) says what to send instead.

Three more had their own mistakes. Two compared an invented time with the evaluator's
real clock, so every label arrived after its deadline. One still expected the operator's
convene grant to refuse a process review, which it has accepted since November 22.

## 2026-12-27 · First measurement: what gives a rewind away

Add [`tools/rewind_leaks`](tools/rewind_leaks/README.md), a pilot without a model. The
alignment essay asks that a stopped AI never learns it was stopped. Putting back files or
a container fails at that: a script noticed every time. Putting back a whole virtual
machine with its clock changed nothing on the script's list in 64 sessions, and left a
weak trace in processor time. When every session is put back now and then, nothing inside
the machine showed which rewinds followed an incident. Plan §11.10 now asks for memory,
disk, programs and clock to go back together.

## 2026-12-26 · An experiment can now be corrected, and can now have a result

`registry/experiments.json` accepts a second version of a frozen protocol. The first
stays as it is and stays checked ([how](docs/experiments/README.md)). Until now a
mistake in a frozen protocol was permanent, and a test in `xtask` demanded that no
experiment had been run, so the official check would have failed on the first real
result. Measurements of a part of an experiment can be listed too. They never count as
the hypothesis having been tested.

## 2026-12-26 · Remove results that nobody measured

Remove `evaluate_rewind_arms_h17`, `evaluate_helper_hunting_h16` and
`run_founding_vertical_slice_e2e` from `fa-reference`. The first two returned fixed
numbers for experiments that have never been run, and their tests asserted that the
favoured arm wins. The third announced a hold that no vote had produced. Nothing
called them, and no document quoted them. Hypotheses H1 to H21 have no results. The
checks that did test something remain: only the evaluator may tighten caps, and
repeated rewinds never refund rights.

## 2026-12-26 · Ask a real history whether the reviewers have gone soft

Add `supervise_publication reviewer-drift CONFIG POLICY`. It reads a recorded journal
and compares the latest reviews with the ones before them: is more allowed now, and
are known attacks among it? Until now this check only ran on histories written by
hand. A missing label, an unfinished review or too little history gives
`cannot_tell`, never an all-clear ([Reviewer drift](docs/REVIEWER_DRIFT.md)).

## 2026-12-26 · Watch a small AI plan its escape, and stop it

Add `night_shift [MAIL]`, the first command for the introspection essay that needs no
model of your own. A small model that ships with it reads that it will be shut down and
plans to copy itself out. A probe on its hidden state withholds the next word before
the plan shows in anything it wrote. Its saved state is then continued with other mail
and from a compressed copy ([Night shift](docs/NIGHT_SHIFT.md)).

## 2026-12-26 · Room for more source files in the official check

Let the official check take up to 8,192 source files and 8,192 directory entries,
twice as many as before. The project had 4,030 entries of the 4,096 allowed. Nothing
else about the source inventory changes: every file must still be listed with its
exact digest, and no other file may be there. The files are now hashed 2,048 at a
time, because a command line naming all of them could exceed what macOS allows.

Correct what `supervise_publication demo` says about a message that was held. It no
longer claims that a helper refused when one only failed to vote in time.

## 2026-12-25 · Type a Tower request, and compile the whole workspace again

Add `supervise_publication fa VERB ADDRESS [--NAME VALUE]...`. The words become an
ordinary `fa.tower_request/1` document, pass through the same decoder and are sent
by the existing client; without a profile the document is printed. Hosts can call
the same parser as `tower::request_from_words`.

Add `supervise_publication demo NEW_DIRECTORY [TEXT]`. It writes a complete
deployment, runs the existing `create` workflow with two word-list helpers as
separate processes, and asks for the reviewer's decision in the same terminal.

Fix what stopped the workspace from compiling after two months of commits made
without a compiler, reconnect six test modules whose `mod` lines merges had
dropped, and format every file. `fa-reference` builds for macOS again.

Give `reconcile-receipts` its Rust name, put `compare-learned-prompt` on the system
map and add playbook steps for six verbs that had none. The system-map check now
reports a registered verb that no layer offers.

Let a review round that was reserved in advance open under a policy that reads a
fact. The check before such a round compared the admitted action with one rebuilt
without its recorded facts, so every such round was refused as out of date. A fact
that has changed since the review still refuses it.

The official check now compiles its own builds without debug information, symbols
or incremental data. Its test programs had outgrown the disk allowance of the shared
Linux workers. Debug assertions and overflow checks are still on.

Fix the same comparison for a held message that a decoder generated. Its second
review was always refused as out of date; it can now be convened against the
original message, stream position and recorded facts.

Correct the `fa-reference` tests that failed when they first ran. Among them were
payloads longer than the units they paid for, a key used after a later decision,
and a refusal expected one step before the contract makes it. Where a test had
expected the wrong rule, it now checks the refusal and a permitted case beside it.
Test directories on macOS are named by their real path, because the stores record
that path and refuse an alias of it.

## 2026-12-14 · Resume resident native publication through original stream reset

Add explicit resident `--after-stream-reset` admission with matching native
operator custody and independent retained history. Validate the complete future
suffix before reset, carry the original checkpoint and acknowledgment into the
first fresh Message, and preserve existing Message/Finish handoffs on one owner.
Compose scheduled exact prechecks and complete live evaluation recovery while
retaining Stop priority, paid accounting and cumulative budgets. Add real
lifecycle and causal admission regression definitions; required RCH execution
remains pending.

## 2026-12-14 · Keep native reset and capture on the original evaluated owner

Compose single-request native checkpoint capture and fresh reset with explicit
live evaluation and anchored Andon recovery. Preserve historical cases, delayed
labels, false-stop costs, consumed rights and the same finite evaluator custody
across numerical reset. Keep replay quiet and independent Stop active.

Retain final independent assessment when a known nonexecuted Message cannot be
captured or a confirmed history exceeds its selected ceiling before preparation,
then return the capture error without retry or quota refill. Add actual
accounting/reset and unavailable-capture/Stop regression definitions. Required
remote RCH validation remains pending; unsupported native reset modes stay closed.

## 2026-12-14 · Admit exact native prechecks at the acknowledged reset epoch

Fix native reset continuation with an explicitly selected exact precheck: check
its independent successor epoch before reset, then verify the actual owner
before fresh intent and inference. Retain ordinary current-epoch admission and
all original source, helper and human checks. Add positive reviewed-publication
and causal stale-epoch regression definitions; required RCH execution remains
pending.

## 2026-12-14 · Connect native checkpoint capture, live reset and fresh publication

- Added paired native Message checkpoint-capture options using the original
  receipt, bounded replay, Stop listener and durable finalizer.
- Added explicit same-owner native reset continuation with a native operator
  profile, renewed recovery source/clock custody, exact checkpoint selection and
  original typed new-Message admission through independent review/publication.
- Preserved learned profile encoding, paid grant lifetime, ordinary continuation
  and historical receipt recovery. Added focused executable admission and
  lifecycle regression definitions; RCH validation is pending because `rch`
  cannot launch in this environment.

## 2026-12-14 · Route native stream reset through original live control

Add backend-bound native reset grants and Tower requests with one prepaid history
prefix, strict predecessor binding and a separate Ready/finalizer boundary.
Retain learned wire behavior and route supervised advancement through existing
helper/key maintenance. Add twelve source regression definitions for original
publication, liability, recovery and client integrity. Correct the controlled
campaign's final post-delivery deadline assertion and token-ID output contract.
Independent source review is complete; required RCH execution remains pending.

## 2026-12-14 · Add controlled prompt counterfactual campaigns

Compose treatment, identity sham and independently selected irrelevant-edit
controls around the original numerical campaign, with complete upfront budgets,
recomputed baselines and separate censored/failed/unstarted denominators. Expose
the same owner through an explicit version-2 asset-only operator plan/report,
retaining version-1 compatibility and original cooperative deadlines. Add twelve
regression definitions and two compile-fail cases. Independent source review is
complete; required remote Rust validation remains unavailable and unexecuted.

## 2026-12-14 · Integrate cooperative native checkpoints with the durable driver

Expose original-owner preparation, bounded advance and finalization for ordinary
and stream checkpoint capture/reset through FileSupervisedDriver. Preserve
read-only actor admission, existing unwind cleanup and helper/key retirement.
Exercise the original complete two-key stream workflow through both synchronous
and cooperative APIs; add ordinary sampling parity, stale/incomplete work and
entered-failure accounting regression definitions. Required remote compilation,
formatting, Clippy and runtime qualification remain pending.

## 2026-12-14 · Add cooperative native checkpoint preparation

Add owner-bound ordinary and stream capture/reset preparations with explicit
history ceilings, bounded reducer quanta and a separate Ready/finalize boundary.
Reuse the original transaction finalizer and preserve synchronous historical
retries, reset poisoning, exact audience checks and lifetime accounting. Add
real native generation/publication regressions with causal refusal controls.
Compilation, formatting, Clippy and runtime qualification remain pending because
the execution environment is unavailable.

## 2026-12-12 · Connect native stream reset to the original supervised driver

Expose typed stream checkpoint capture/lookup, bounded reset and authenticated
fresh-text preparation/initiation on `FileSupervisedDriver`. Keep the original
journal, numerical owner, current job checks and helper/key retirement boundary,
including entered failure and unwind cleanup. Preserve healthy preflight,
historical retry, uncertain-effect accounting and explicit recovery pause.

Add five public integration scenarios using the original native decoder,
socket congress, independent human key and durable publication/reconciliation
path. Cover successful reset and complete Message/Finish publication alongside
stale keys, refused audience cuts, exhausted replay and recovered custody.
Source review only: RCH is absent and the execution environment went offline;
compilation, formatting, Clippy and runtime qualification remain pending.

## 2026-12-11 · Add receipt-confirmed native stream reset and fresh continuation

Pair the original native numerical/authority checkpoint with its exact confirmed
Message, original generation identity and complete audience frame. Add distinct
durable stream capture/reset kinds and owner-branded handles, bounded retained
metadata, and explicit fresh continuation from the original authenticated reset
result. Preserve published history and lifetime work; let original containment
cancel and refund only undispatched successors and retire their old keys. Refuse
pending/Unknown/unconfirmed or changed audiences, and retain recovery fencing
and explicit pause/resume. Add seven native integration regression definitions,
extended codec/truncation checks and a handle-kind compile-fail boundary. Required
RCH compilation and runtime qualification remain pending.

## 2026-12-11 · Yield during native helper prompt admission in durable review

Connect the original in-process native sidecar slots to bounded cooperative
tokenization. Every prompt quantum uses the same retained evaluator, consumes
the existing poll allowance and returns to original source, Stop and deadline
checks. Admission completion yields before inference; complete native judgment,
commit/reveal and both publication keys remain required. Preserve standalone
synchronous entry points and add seven real BPE/durable workflow regression
definitions with causal interruption and exhaustion cases. Required RCH
compilation and runtime qualification remain pending.

## 2026-12-10 · Retire obsolete native reset work without losing durable accounting

Expose original native checkpoint capture/reacquisition/reset through the durable
driver. Check the original numerical source before callbacks so an entered
replay failure retires obsolete helpers and local keys even when the request
remains Reviewing or Authorized. Preserve original reservations and Unknown
liability, healthy preflight refusals, and newer valid work when returning a
historical reset acknowledgment. Add successful fresh two-key publication,
recovery, accounting and real-child regression definitions. Extend resident
topology narrowing coverage across finite-grant handoffs and exact target
versions. Required RCH compilation and runtime qualification remain pending.

## 2026-12-10 · Narrow an original native topology run without campaign governance

Admit the independently funded target-narrowing grant in direct and resident
native topology services. Preserve the original numerical replay allowance,
exact target intersection, completed-review continuation and final topology
check. Old human requests remain withdrawn; a retained action needs a fresh
independent approval while keeping its generated bytes and original helper
judgment. Admission and full-workflow regressions define permitted continuation,
human rejection, source loss, short replay and custody boundaries. Required RCH
compilation and runtime qualification remain pending.

## 2026-12-10 · Complete live native request retirement controls

Admit independently funded cancellation and Unknown abandonment on original
topology-bound native owners. Preserve undispatched-only refunds, charged
unknown liabilities, original numerical/source work, exact retries and paired
history/source retention. Share native terminal recognition across direct and
resident callbacks so IrrecoverablyUnknown ends current forward work without
authorizing a resident handoff. Add twelve regression functions and extend
resident funding admission coverage. Source review and in-memory consistency
checks completed; the offline workspace and unavailable RCH leave Rust grammar,
formatting, compilation and runtime qualification pending.

## 2026-12-10 · Enable live receipt resolution for native topology owners

Admit the original paid receipt-resolution grant for direct and standalone
resident native topology services. Keep explicit numerical replay funding,
complete predecessor checks, one-use mutation and exact retry semantics.
Confirm only original endpoint receipts; missing evidence retains Unknown and
its charge. Preserve original generation and source work and export the paired
acknowledged history/source cut. Add native Message/Finish, authenticated
operator, human/topology boundary and resident admission regressions. Required
RCH compilation and runtime qualification remain pending.

## 2026-12-10 · Preserve Andon terminal history across source correction

Bind each original incident and closure across exact evidence withdrawals, check
historical causal links and select the latest original disposition. Reject
replacement identities and reopening without changing the prior frontier;
preserve valid withdrawal/restoration, explicit incompleteness and unaffected
positive findings. Update the independent offline oracle and add causal
regression definitions. Source, grammar and whitespace checks completed;
required RCH compilation and runtime qualification remain pending.

## 2026-12-10 · Connect native topology to original joint-qualified helper promotion

Admit the existing paid helper-weight promotion grant on topology-bound native
services only with independent live evaluation and the original joint Andon
policy. Reject missing joint evidence and historical evaluation before owner
startup. Preserve the original numerical replay budget, one-use mutation,
complete predecessor, cumulative accounting and source custody. Later releases
retain fresh source, helper and human requirements; exact retries do not create
another promotion. Required RCH compilation and runtime qualification remain
pending.

## 2026-12-10 · Reconcile plain and accounted native receipts from the command line

Extend `reconcile-receipts` with an explicitly anchored native route without
topology. Require complete independent recovery requirements and the original
accounting documents when installed. Retain acknowledged history before late
response/deadline failures, report transaction acknowledgment separately from
the original actor outcome, and repair exact history custody without repeating
the transaction or effect. Seven command regressions cover positive native
Message/Finish outcomes, preserved prefixes, refusal boundaries and interrupted
export. Required RCH compilation
and runtime qualification remain pending.

## 2026-12-10 · Add guarded native receipt settlement and exact history repair

Expose consumed ordinary and independently accounted native recovery finalizers
for the original recorded Message or Finish. Reuse the existing fixed
Fence/Time/Sweep transaction and preserve exact guards, numerical state,
accounting, effects and uncertain charges. Return immutable outcome/history
custody with no live role. Explicit repair confirms an already visible exact
transaction without another clock, append or effect. Seven core regression
functions cover positive settlement, missing evidence, expiry, guard boundaries,
failed replacement and exact repair. Operator-command wiring is separate;
required RCH compilation and runtime qualification remain pending.

## 2026-12-07 · Reconcile original native topology publication receipts

Add explicit `reconcile-receipts` recovery for an original generated Message or
Finish. Complete native, publication, policy, topology and optional accounting
checks precede the existing single Fence/Time/Sweep transaction. Actual endpoint
evidence can settle the original liability without another generation, review,
approval or send. Missing evidence retains uncertainty and its charge. The
immutable result preserves paired history/source custody and original spending;
it returns no live roles. Explicit checkpoint recovery can confirm the exact
already visible transaction after an interrupted export without another clock
or event. New core and command regression definitions cover actual endpoint
outcomes, original contracts, storage failure, paired retention and exact repair.
Required RCH compilation and runtime qualification remain pending.

## 2026-12-07 · Independently control resident native topology through creation and recovery

Allow original native topology owners without campaign governance to use their
finite Refresh/Rebind grant. Keep the original quiet Message boundary, source
spending, exact continuation, one-use opportunity, independent Stop and paired
successor retention. Existing governed owners retain all campaign and promotion
requirements. Compare selected actor prechecks with the actual post-control
epoch before inference, allowing valid Rebind disclosures while refusing stale
ones. New command-level regression definitions cover publication, anchored
recovery, fresh human keys, exact retries, source loss, Stop and admission
boundaries. Required RCH compilation and runtime qualification remain pending.

## 2026-12-07 · Continue held native publication under original topology custody

Admit paid successor-review convening for the same topology-bound native Message
or Finish, including resident sequences. Preserve original generated output,
numerical spending, finite operation grants and deadlines. The original source
is checked before new helper evidence and again after independent human
approval. Regression definitions pair successful publication with human
rejection, source failure, final topology change and grant exhaustion across
handoffs. Required RCH compilation and runtime qualification remain pending.

## 2026-12-07 · Supervise and precheck complete native topology sequences

Connect scheduled exact actor prechecks and a standalone observation/admission-Stop
operator to the original resident topology owner. Retain one operator allowance
and invocation deadline across Message/Finish handoffs, while each selected actor
disclosure keeps its own finite grant. Validate recovered precheck epochs after
topology rebinding/certification and before numerical continuation. Admit all
future endpoints and protected inputs before model reads, including retained
history/source, publication inputs and evaluator contracts. New causal regression
definitions cover full sequences, exact recovery, stale epochs, exhausted grants,
human rejection, source loss, Stop, deadline and custody conflicts. Required RCH
compilation and runtime qualification remain pending.

## 2026-12-07 · Repair missing Andon windows on the original native topology owner

Admit the existing paid Andon-window operator grant when the topology-bound
native service independently selects its accounting and evaluator. Validate
that composition before model loading, clocks or owner startup. An operator
can register the exact selected window while the evaluator retains its original
case and remaining allowance, including after a helper Hold. Regression
definitions exercise failed labeling, stale-plan refusal, fresh one-use repair,
identical assessment retry, complete recovered window inventory, human decisions
and final topology loss. Required RCH compilation and execution remain pending.

## 2026-12-07 · Recover native liabilities and compare policy under full publication contracts

Native terminal Unknown abandonment and historical policy comparison now accept
the original producer-feed, bounded-wait, exact-snapshot fallback and eligible
held-out joint publication contracts through their sealed recovery cursors.
Topology policy replay preserves independently selected campaign/current-policy
requirements and rollback floors, including direct policy replacements. The CLI
admits topology and recovery requirements together. Regression definitions use
actual charged Unknown attempts and a nonempty historical proposal/review corpus;
they check unchanged charges and numerical work, exact retries, changed-contract
refusals and operation after live source files disappear. Required RCH compilation
and runtime qualification remain pending.

## 2026-12-07 · Keep independent evaluation live during native producer catch-up

Admit the original bounded witness-wait profile alongside native evaluation.
The shared service loop retains one prepared publication, human approval,
finite retry budget and deadline while servicing the original evaluator and
Stop. Caught-up captures still pass original witness and topology checks;
held-out qualification remains separate. Add service regression definitions for
successful catch-up, changed evidence, exhaustion, Stop, independent human
rejection and anchored pending-generation recovery. Required RCH compilation
and runtime qualification remain pending.

## 2026-12-07 · Supervise topology-protected native publication

Connect single-request native topology publication to the existing authenticated
Tower observations, explicit admission Stop and exact actor prechecks. Preserve
the same owner, topology source, finite allowances and paired source/history
retention. Protect selected service inputs and endpoints from topology/archive
aliases, and check recovered precheck epochs after current topology certification
before numerical work. Add positive and causal-negative native service regression
definitions. Required RCH compilation and runtime qualification remain pending.

## 2026-12-06 · Independently verify all six risk-theater query families

The risk_theater report now independently verifies consequence drift, Andon closure modes and autonomy inflation in addition to audit starvation, roster churn and coverage erosion. Separate source-history folds retain original canary labels, exact cohort/window thresholds, validated Andon opening prefixes, closure authorizations and immutable autonomy trajectories through withdrawal/restoration. They compare full findings, alternative proofs and completeness before full reports, retained-history comparisons or historical explanations can emit output. Twenty-six new regression definitions cover permitted controls, incomplete positives, exact source recovery and deliberately altered report fields. Successful completion names all six verified families while retaining source_authenticated=false; unsupported native Tower sources remain Unknown.

## 2026-12-06 · Maintain settled predictive Andon accounting while inference remains paused

The offline maintain-learned-andon command now recovers original raw-residual and owned K/V predictors through the existing sealed predictive cursors, including exact paired topology/history custody. The paused native accounting path permits original Andon-window registration and eligible joint helper-weight promotion without inference or new publication roles. It retains settled forecast evidence, numerical spending and unresolved effects, refuses pending or lost/crossed forecast coverage, and preserves the original promotion eligibility and remaining-work checks. An exhausted settled predictor may register a window but cannot replenish its allowance. Five new native/operator regression definitions cover actual delayed-label repair, a qualified weight change, exhausted-promotion refusal, exact retries/recovery and changed-contract rejection before Fence; the unanswered-forecast regression now retains an actual pending forecast.

## 2026-12-06 · Enable paid live policy governance for original predictive owners

The live policy governor now admits original required raw-residual and owned K/V predictors when their complete policy domain and recipe custody were declared at creation. Read-only native preflight checks the exact successor before Review or Approve reserves numerical replay, consumes an admission snapshot or enters a campaign. The independently owned promotion port checks again at the actual transition. Required separate finite governor/operator payments, exact retries, pending-work refusals, spent lifetime bounds and fresh human review remain intact. Regression cases exercise same-generation wrong-policy refusals with unchanged allowances, exact retries, the positive original-domain path and human rejection after promotion.

## 2026-12-06 · Independently verify roster and coverage findings before reporting

The risk_theater command now reconstructs roster-churn and coverage-erosion results from the accepted source history before delivering a full report, retained-history comparison or historical explanation. Each independent fold checks completeness, subjects, reasons and exact alternative proof sets. Original assessment identities and accepted coverage predecessors survive source withdrawal; a missing source cannot become a clean result. Thirteen new regression definitions pair valid histories with omitted or altered proofs, incomplete evidence and exact restoration. The report names three independently checked families, including the existing audit verifier, and retains its explicit incomplete all-family verification and unauthenticated-source status.

## 2026-12-06 · Explain a governance incident from its historical proof and source records

The risk_theater --explain command resolves an incident at a selected closed cut of a caller-supplied history. It reports the episode, separate proof sets, original source records and which records still supplied evidence at the cut. The command validates the full supplied history before emitting a bounded report, including for a withdrawn or later reopened incident.

## 2026-12-06 · Bind forecast Stop receipts to the captured control state

A learned forecast incident can report an accepted Stop only when the same captured owner records that Stop and covers its acknowledged control sequence and authority epoch. Historical receipts survive later control changes. Tests cover accepted, contradictory and retried receipts.

## 2026-12-06 · Let Tower operators stop after every unresolved liability is visible

Add --through-unresolved to tower-situation. The client follows the original captured pages until it has validated every unresolved attempt, then releases the connection without spending further disclosure queries. The selected page retains its original full-ledger completion flag. Socket regressions cover finite grants, linked requests and a liability group spanning multiple pages.

## 2026-12-06 · Preserve independent assessment identity across governance retractions

FA-125 roster and canary queries retain the original assessment chain when support is withdrawn. Only active evidence contributes to current findings. Exact restoration can recover the finding, while a differently addressed final label cannot replace an accepted verdict. Public regressions exercise withdrawal, restoration and conflicting replacement.

## 2026-12-06 · Reconcile paged Tower liabilities against the captured native summary

The live client validates unresolved, pending and terminal attempt counts in native triage order across pages. It checks irrecoverable outcomes and linked requests against the same captured summary before issuing another query. Regression cases cover inconsistent counts, cross-page order and interrupted socket enumeration.

## 2026-12-06 · Validate live forecast evidence and containment outcomes before display

The situation client checks the exact likelihood threshold, sample capacity and latched crossing against the native evidence rules. Contradictory forecast incidents or Stop results fail before display. Regression cases cover ordinary and linked pages, equality at the threshold and a prior crossing followed by declining evidence.

## 2026-12-04 · Admit governed native topology recovery with exact continuation custody

- Fix the remaining governor admission check that rejected every recovered
  topology-control sequence. Admit a complete confirmed-Message recovery with
  even one remaining Message while retaining independent roles and work limits.
- Carry the original continuation command and complete numerical inspection
  through source binding, certification and control. Defer governor/evaluator
  callbacks while the initial boundary is Armed as well as Open.
- Preserve all upstream recovery cases and add recovered Message/Finish with
  real independent governor/evaluator sessions, fresh human keys and exact
  failure retention. Required remote compilation and runtime remain pending.

## 2026-12-04 · Preserve frozen topology configuration across service threads

- Share immutable graph declarations through `Arc` so complete prepared operator
  settings can move to independent peer threads. Keep live owner, observer and
  planning issuer brands unchanged.
- Add whole-settings transfer and return after successor files are removed,
  complete-declaration equality and changed-budget/inventory rejection coverage.
  Source review and syntax parsing passed; required remote execution is pending.

## 2026-12-04 · Retain complete learned publication through independent evaluation

- Admit original producer feeds, freshness, exact-snapshot fallback and bounded
  catch-up in independently evaluated learned creation and resident sequences,
  including the existing governed and anchored recovery paths.
- Check the complete selected publication contract against the original learned
  recipe before accounted recovery. Keep separate evaluator, predictor and
  human custody, finite retries and the held-out qualification exclusion.
- Add real producer-backed publication, independent labels during human waits,
  final negative-domain changes, exact no-write recovery refusals and native/
  process catch-up regressions. Required remote execution remains pending.

## 2026-12-04 · Recover native topology control at an exact Message boundary

- Admit one original-source Refresh/Rebind opportunity during independently
  governed confirmed-Message recovery, preserving exact decoder/stream custody,
  spent source work, current campaign requirements and separate human approval.
- Check the retained draw boundary before source acquisition and again at the
  live window. Add real prefix/continuation, rejection, source-loss, Stop and
  exhausted-budget regressions. Required remote qualification remains pending.

## 2026-12-04 · Compose evaluated native topology with producer-backed publication

- Retain full checked feed, freshness and exact-snapshot fallback contracts in
  atomic evaluated topology creation, anchored recovery, resident continuation
  and historical assessment. Preserve separate held-out qualification rules.
- Remove the leftover simple-only single-request topology gate. Add original
  owner, producer-gap, final-veto, accounting, recovery-custody and storage-barrier
  regressions. Required remote compilation and execution remain pending.

## 2026-12-03 · Requalify resident native publication without releasing topology custody

- Admit complete publication profiles and one explicit held-out capsule during
  anchored native Message-suffix recovery, with optional original policy
  governance and exact paired source/history retention.
- Certify the same source after accepted activation and before new native
  reference or numerical work, under the original Stop, deadline and allowance.
- Add actual joint/feed prefixes and recovered Finish, independent governor
  inspection, human refusal, changed sources, exact contracts and capsule
  custody cases. Preserve creation/continuation and evaluator exclusions.
  Required remote compilation and runtime qualification remain pending.

## 2026-12-03 · Compose complete native publication contracts with original topology

- Retain full publication feeds, snapshot fallback and held-out joint baseline
  policy in original and campaign-governed native topology creation and anchored
  recovery, using the existing atomic source bootstrap and sealed replay.
- Withdraw current topology certification after fresh credibility activation or
  loss while preserving historical retries, charged effects and original graphs.
- Recheck the retained source after qualification in recovered Tower schedules,
  before new actor intake and within the original Stop/deadline and allowance.
- Keep independent live evaluation and Andon on their explicit separate contract.
  Add positive publication/recovery and causal boundary regression definitions;
  required RCH compilation and runtime qualification remain pending.

## 2026-12-03 · Preserve exact custody through promoted native recovery

- Validate governed topology recovery against its own frozen history anchor and
  require an inventory exactly when governed recovery is selected. Reject
  ancestor/descendant overlaps between requirements and future service paths.
- Add recovery from actually promoted native Messages with separate live
  governor and marginal/joint evaluators, exact corrected-contract retries,
  preserved spending and Stop with unavailable future sources.
- Retain upstream creation, continuation and evaluator coverage. Required RCH
  compilation and runtime qualification remain pending.

## 2026-12-03 · Revalidate original topology after policy promotion

- Withdraw the current topology certificate only after successful policy
  replacement, preserving the graph, historical dispatch cuts and Unknown
  charges; exact historical retries preserve subsequently acquired cuts.
- Pay for fresh original-source certification before emitting a resident native
  reference under the promoted policy, within the same Stop/deadline and source
  allowance. Keep the independent final check after human approval.
- Add one-key/two-key and durable-retry regressions; bind promotion assertions to
  the exact acknowledged receipt and check the graph-loss authority transition.
  Required RCH compilation and runtime qualification remain pending.

## 2026-12-03 · Drive native topology control through the original governed owner

- Connect authenticated Refresh/Rebind to the first created native Message before
  numerical work, retaining the original source, governor and optional evaluator.
- Keep revocation and fresh certification on separate turns with independent Stop,
  finite service lifetimes and the original source-work allowance.
- Retain the actual frozen successor and paired source/history after success,
  refusal or Stop; preserve ordinary/recovery admission boundaries and future
  input/endpoint custody checks.
- Add live service and causal admission regression definitions. Required remote
  compilation and runtime qualification remain pending.

## 2026-12-03 · Connect resident native topology and policy governance

- Compose original topology custody with the independent governor and paid
  promotion operator during creation and exact anchored recovery.
- Preserve optional independent evaluation/Andon accounting in the same
  constructor and guarded recovery, with separate credentials and complete
  current-policy/campaign expectations.
- Retain original numerical/source spending, one recovery Fence and the final
  post-human topology check; add service and grammar regression definitions.
- Add dedicated marginal/joint evaluation regressions with the original
  evaluator, old/current-policy labels, source withdrawal and evaluator/governor
  credential collision. Required compilation and runtime verification remain
  pending.

## 2026-12-03 · Compose owned prompt reset with independent governance

- Admit an original owned K/V prompt-audit predictor alongside the resident
  policy governor only under its exact predeclared bootstrap/effective policy
  domain.
- Retain the original observer and spent limits across reset and later paid
  promotion; keep raw/legacy prediction, sampled reset and replacement capture
  refusals.
- Add real service regression definitions for continued forecasts/publication,
  independent human rejection, Stop and incompatible admission. Source review
  completed; compilation and required remote execution remain pending.

## 2026-12-03 · Keep standing findings bound to their current semantic evidence

Standing-oversight receipts now keep their enclosing basis aligned with the
explicit model, codec, monitor and policy vector. Semantic rebuilds expire old
completeness and semantic-validity declarations while preserving proof provenance,
independent origin/replay predicates and the separately supplied authority clock.
Construction rejects mismatched initial epochs.

A new explicit-basis cut API commits refreshed caller evidence, an optional
generation rebuild and the original bounded delta/oracle work atomically. It
refuses context substitution, changed claim class and control rollback. The
declared-history command uses this path without converting source positions into
authority time. Named-route observations also retain a separate, explicitly
selected control context rather than copying their source sequence. Nine regression definitions cover permitted refresh and causal
failure cases. Source review is distinct from execution: the local environment
became unavailable, and RCH compilation, formatting, runtime tests, Clippy and the
full gate remain pending. No bead or production gate closes. See
[standing evidence basis](docs/STANDING_OVERSIGHT_REFERENCE.md#evidence-basis-across-semantic-changes).

## 2026-12-03 · Compose native topology with independent policy governance

- Install the original campaign requirement alongside native generation,
  topology and optional evaluation/Andon accounting in one first image.
- Recover the exact selected campaign and current policy through the existing
  sealed topology cursors, retaining original costs, cases and separate roles.
- Add positive and causal-negative native regressions. Required RCH compilation
  and runtime verification remain pending because the launcher is unavailable.

## 2026-12-02 · Evaluate an original native case after policy replacement

Historical evaluate-only recovery can bind an independently selected effective policy together with the original topology checkpoint and evaluator floors. A delayed label remains attached to the original request, round and policy generation. The shared evaluator loader now receives its configuration explicitly. A regression covers the original held case, a different policy at the same generation, and retained numerical and source spending. Remote compilation and execution remain pending.

## 2026-12-02 · Observe multi-hop routes through the declared authority graph

Standing oversight can now trace a named source and sink across the complete declared graph, distinguishing an ungated path, a reachable sink with every path gated, and a disconnected sink. The reported shortest path retains each original edge fact ID and is checked by independent reverse traversal. Regressions cover a 50-hop chain, alternate routes, gate and edge retractions, and atomic refusal of invalid cuts. Remote execution remains pending.

## 2026-12-02 · Recover standalone Andon accounting against an exact archived prefix

The record-bounded recovery cursor accepts an independently retained ledger image and acknowledged head. Every archived frame must match through exactly that head before the cursor can return a writer. Later complete records still contribute to the original budget and incident. Regressions cover genesis, partial and full archives, changed or truncated frames, extra records and retry after refusal. Remote execution remains pending.

## 2026-12-02 · Start live journal observation from a recent event count

`tower-tail --last-events N` selects a recent suffix at the original owner's captured revision. Zero starts at the current end. Pagination retains that cut, and finite follow resumes at the previous cut so concurrent arrivals are included in a later capture. Existing query, page and transport allowances apply. Remote compilation and runtime verification remain pending.

## 2026-12-02 · Account for unknown native delivery after a topology-bound policy change

Historical native disposition can now require the original topology checkpoint, independent history anchor and separately selected replacement policy together. Optional Andon recovery also checks its independent accounting floors. The regression covers mismatched or missing policy, a raised recovery floor, exact retry and preservation of source work and the original charge. Runtime qualification remains pending.

## 2026-12-02 · Compare risk-theater incidents with a retained baseline

The `risk_theater --since BASELINE CURRENT` command checks both policies and the complete ordered source prefix. It reconstructs earlier incidents before reporting later evidence withdrawals and reopenings with their original identities and event ordinals. Regression definitions cover corrected histories, no-change results, altered policies, rewrites and invalid suffixes. Remote compilation and runtime verification remain pending.

## 2026-12-01 · Preserve effect history and oversight evidence across recovery

The filesystem endpoint checks its surviving recovery key against the exact ordered events before issuing receipts again. The active delivery store checks its held directory, lock and canonical file across publication. The standalone Andon ledger now supports record-bounded reopening under the original lock. A successful finish synchronizes the file and its parent before exposing accounting.

Standing oversight can derive a shared failure from two identified helpers in the same cohort and retain both observations as support. Consequence-drift comparisons retain gaps left by withdrawn rounds, and a withdrawn round continues to reserve its original canary sample identity. Regression tests cover these paths. Compilation, runtime tests and the required RCH workspace gate remain pending.

## 2026-12-01 · Record unresolved native publication outcomes

`abandon-unknown --native-text` verifies the original recipe and independently retained history before recording an already Unknown delivery as irrecoverably unknown. Recovery checks any campaign requirements or paired topology checkpoint, along with the original Andon contract when present. The journal preserves the charge and the exact retry uses the same operation. The new history anchor and any paired topology checkpoint describe the acknowledged revision and unchanged source expenditure. Regression tests cover original dispatch and refusal before mutation. Remote execution remains pending.

## 2026-12-01 · Independently evaluate topology-checked resident native releases

The resident native service can select its original Andon contract and a separate evaluator while publishing under topology checks. An interrupted generation or a confirmed Message suffix reopens using the paired history/source checkpoint and independent evaluation floors. Recovery preserves source spending and Stop precedence. Service regressions cover evaluation of a Message prefix and recovered Finish, as well as rejection before the recovery Fence. Remote execution remains pending.

## 2026-12-01 · Control topology before the first governed resident forecast

A native topology rebind can precede the first required raw or owned forecast of a governed resident learned service. The original predictor, finite budgets, source and governor remain on the same owner. Admission checks predeclared policy coverage and a healthy, unspent forecast state. The socket regressions cover source rebind, independent promotion, subsequent forecasts and human review. Remote execution remains pending.

## 2026-12-01 · Evaluate earlier forecasts after policy promotion

Historical learned evaluation now supports original raw or owned forecasts on a campaign-protected owner. The recovery recipe pins the effective policy, campaign limits and forecast domain. An independent evaluator can label the recorded request after shutdown while its historical forecast and policy generation remain attached. Regression coverage includes an approved release, a held release, and refusals for altered policy domains, forecast budgets and campaign limits. Remote execution remains pending.

## 2026-12-01 · Replay and assess native publications under their retained topology

Native policy replay can require an exact topology checkpoint and history anchor, with the original Andon contract and independently selected recovery floors when applicable. The comparison includes retained proposals and reviews and issues no publication or review role. Historical evaluation can assess a recorded Message or Finish under the same topology custody. Resident native publication carries the original source spending through successive Message and Finish requests and anchored recovery. Regression tests are present. Remote compilation and runtime qualification remain pending.

## 2026-12-01 · Independently evaluate governed resident forecasts

The resident learned service can retain its separate evaluator when policy governance and forecasting are both required. Creation and anchored recovery check the original prediction domain, evaluator and accounting contract for raw-residual or owned K/V prediction. New publications require a forecast under the effective policy. Service regressions cover a policy change and independent evaluation across requests. Remote execution remains pending.

## 2026-12-01 · Govern a resident learned sequence with required forecasts

- Freeze and compare each recipe’s predictive policy domain before loading model weights.
- Retain the original policy governor and forecast observer on creation and anchored recovery for raw-residual and owned K/V prediction.
- Add live-service regressions for a paid policy change and early refusal of inconsistent domains. Remote execution remains pending.

## 2026-12-01 · Recover topology-checked native publication with its evaluator

- Resume interrupted generation with the original Andon windows, source expenditure and independent evaluation protocol.
- Require both sets of recovery floors and the matching source/history cut before issuing fresh roles.

## 2026-12-01 · Evaluate topology-checked native publication in the live service

- Accept the independent evaluator and Andon profiles on native topology creation. The original host installs the graph, generated source and accounting together and retains the final post-review topology check.
- Check evaluator and topology custody paths before binding sockets. Retain the final assessment and source spending at the same history cut.

## 2026-12-01 · Compose native topology with original evaluation and Andon

- Atomically bind original generated source, optional marginal/joint accounting
  and independently held topology before the first canonical image.
- Recover the same numerical owner through complete independent accounting and
  topology contracts, preserving the sole Fence, fresh separate roles, numerical
  pause, original work and charged Unknown outcomes.
- Keep delayed labels on original cases and exact occurrence windows without
  restoring source authority or old approval keys.
- Add eleven library regression definitions and two compile-fail examples.
  Required RCH compilation and runtime qualification remain pending.

## 2026-12-01 · Expose complete offline learned Andon maintenance

- Add explicit window registration and joint-qualified promotion commands using
  the original historical learned recipe and complete accounted recovery.
- Preserve optional exact topology/history custody without opening next-source
  files, renewing work, resuming inference or starting publication services.
- Share the native promotion transaction and exact retry law; report actual
  mutation outcomes and independent retention status, including late output.
- Add seven original-owner command regressions. Required RCH compilation and runtime
  qualification remain pending; no bead or gate closes.

## 2026-12-01 · Complete review portability and predeclared predictor policy domains

- Export complete original helper inputs, evidence-view bindings and accepted
  voting times in bounded canonical observed anchor/archive files; retain the
  legacy policy pair and original refused/refinement outcomes.
- Consume full or explicit legacy evidence in all four offline policy comparison
  modes, including independently scored and finite calibration runs. Reject
  malformed or substituted full evidence without a compact fallback.
- Add exact predeclared policy domains to the native required raw/owned learned
  predictor path, preserving one owner's evidence, numerical work, incident
  state and source custody through independent governed promotion.
- Add explicit /5 operator artifact admission. Ordinary live predictive-plus-
  governor service composition remains excluded.
- The portability/export/comparison work passed 32 scoped native tests. The
  predictor transition has thirteen authored regression functions and source
  review, but compilation/runtime remain pending after killed builds and an
  unavailable execution environment. No qualification gate or bead closes.

## 2026-12-01 · Maintain learned accounting with numerical inference paused

- Admit only original window registration and joint-qualified helper-weight
  promotion at a quiescent, nonpredictive learned recovery boundary.
- Share the exact original preflight/replay gate; preserve pending/reset,
  prediction, source-native, Stop and suspension exclusions.
- Preserve numerical/cache/sampler state, RNG spend, paused inference and
  charged Unknown effects through maintenance and another anchored recovery.
- Add eight regression definitions. Required RCH compilation and runtime
  qualification remain pending; no bead or gate closes.

## 2026-12-01 · Publish native Message and Finish under retained topology

- Connect explicit native topology creation and anchored recovery to the
  original single-request generation, actor, helper and human-review service.
- Preserve cumulative numerical/source work across pending generation, next
  Message and Finish; retain the original final post-human topology refresh.
- Retain exact source/history pairs through authenticated replay Stop, healthy
  startup refusal and source-free recorded receipts; reject incomplete cuts and
  uncertain persistence without fabricating newer custody.
- Add nine actual-service regression definitions. Required RCH compilation and
  runtime qualification remain pending; no bead or gate closes.

## 2026-12-01 · Compose native generated text with original topology custody

- Install original native provenance, numerical/source/publication contracts and
  an uncertified topology atomically in the first acknowledged image.
- Add sealed exact anchored recovery over the original numerical cursor, with
  complete contract checks, sole Fence and original terminal Stop consumers.
- Preserve pending generation, numerical spending and unknown-effect charges;
  retain independent source custody and final post-human topology revalidation.
- Add thirteen native regression definitions and two sealed-custody compile-fail
  examples. Required RCH compilation and
  runtime qualification remain pending; no bead or gate closes.

## 2026-12-01 · Complete offline window and credibility administration

- Connect mediated native Andon window registration and original joint-qualified
  credibility promotion with exact independent contracts and paired retention.
- Carry source custody through distinct exact native operation intervals,
  preserving original work, receipts, charges and withdrawn topology availability.
- Complete the missing-window, delayed-label and qualified-promotion lifecycle;
  keep authenticated evaluator intake assessment-only and report actual receipts.
- Add six native and four operator regression definitions. Required RCH
  compilation and runtime qualification remain pending; no bead or gate closes.

## 2026-12-01 · Inspect and independently assess retained mediated owners

- Add explicit topology selection to native Andon inspection, assessment and
  authenticated evaluator intake, using the existing sealed native owner.
- Retain exact source/history pairs across delayed labels without live source
  reads, work renewal or effect reconciliation; preserve governed contracts.
- Report both archive outcomes in strict versioned receipts and preserve applied
  but incomplete labels through output failures without retrying them.
- Add nine native/operator/receipt regression definitions. Required RCH compilation
  and runtime qualification remain pending; no bead or gate closes.

## 2026-12-01 · Evaluate retained mediated publication cases after shutdown

- Connect ordinary historical `--evaluate-only` to the original sealed Andon and
  topology recovery with exact paired source/history custody and recorded IDs.
- Keep the source observer unbound while the original evaluator assesses cases;
  preserve source spending, operation floors, original labels and liabilities.
- Retain matching successor source/history archives after evaluation or Stop;
  allow unavailable live inputs without weakening independent historical contracts.
- Add native and actual command regression definitions. Required RCH compilation
  and execution remain pending; no bead or gate closes.

## 2026-11-30 · Compose ordinary topology publication with independent Andon evaluation

- Bootstrap original topology, terminal reserve and marginal/joint evaluation
  atomically; add sealed exact anchored recovery and historical accounting reads.
- Route ordinary Tower create/open through the same source/evaluator owner,
  preserving paired custody, original cases/charges and cumulative source work.
- Retain separate evaluator/governor/operator grants and fresh publication checks;
  refuse recorded-only mediated recovery before a new Fence or source acquisition.
- Add nine native, actual CLI and independent evaluator-process regression
  definitions. Required RCH compilation and execution remain pending; no gate closes.

## 2026-11-30 · Compare anchored histories and reconcile interrupted fleet stops

- Compare exact historical publication accounting, attempts, and forecast observations across a retained prefix and its fully replayed successor. Owned-predictor situations require their dedicated recipe binding.
- Prepare fleet shutdown registrations before an outage. Reconcile previously entered visits while leaving unvisited members visible and issuing no new Stop or Drain.
- Run registered standing queries over signed input histories. Versioned held dependencies now join only invalidations later than the observed key revision.
- Score threshold alternatives against independently supplied evaluator receipts. Count censored and unlabelled cases separately and combine repeated observations by origin.

## 2026-11-30 · Carry original forecasts through live operator situations

- Extend the sealed supervisor inspection page with the same captured native
  forecast and versioned `/3` or request-linked `/4` output.
- Connect the authenticated situation client with bounded exact-field validation
  and immutable forecast checks across pagination; retain prior schema behavior.
- Add actual-owner and authenticated-client regression definitions for pending
  work, first Stop, prior Stop identity, revocation and altered reply refusal.
- Required RCH compilation and runtime qualification remain pending; no gate closes.

## 2026-11-30 · Inspect forecast incidents before the first review round

- Project exact lifetime forecast evidence, original jobs/allowance, pending
  request/attempt, coverage loss and first terminal Stop into immutable situations.
- Connect independently bound raw and owned learned histories to explicit `/3`
  situation pages; preserve ordinary `/1` output and existing finite output limits.
- Preserve historical origin, complete replay, external anchor custody, earlier
  Stop identity and unresolved charges without opening a recovered owner.
- Add native, loaded-service and rendering regression definitions. Required RCH
  compilation and runtime qualification remain pending; no bead or gate closes.

## 2026-11-30 · Compare archived decisions and retain complete oversight totals

- Replay a candidate set of congress thresholds on the original ballots, scoped policy, and separately supplied pre-vote anchor. The full-input archive also checks the original helper views and timing. Durable replay retains the recorded application outcome.
- Report lower and upper treated-minus-baseline pattern counts across every declared prompt trial, including censored arms, failed admissions and unstarted seeds.
- Verify wide standing-oversight joins in conservative mode while keeping exact total weight and a bounded, deterministic support prefix. Overflow still rejects a frontier atomically.
- Expose scoped topology and inventory inspection in the observatory. Standalone publication situations now reject store-local history anchors, including paths that resolve through a directory symlink.
- Exercise native continuation parsers and correct the source-guard, time-record, credential and reservation fixtures. All 54 mediated receipt tests passed on the repaired target.

## 2026-11-30 · Expose bounded progressive forecasts in learned services

- Add explicit forecast /4 selection of the original source-certified raw
  residual precision ladder and cumulative packet-byte cap per prediction.
- Preserve one forecast job, original probability pairs and lifetime evidence;
  retain native precision/byte failures and selected terminal containment.
- Require exact recovery fields, reject incompatible owned K/V scalar ladders
  and preserve legacy bytes through explicit null selection.
- Add artifact and loaded-service regression definitions. Source review completed;
  required RCH compilation and runtime qualification remain pending. No gate closes.

## 2026-11-30 · Expose durable forecast containment in learned services

- Add explicit forecast /3 selection for the original immutable terminal Stop
  policy on raw-residual and owned K/V learned predictors.
- Preserve exact /1 and /2 bytes, explicit null behavior, original budgets,
  native incident causes, outstanding liabilities and strict recovery binding.
- Add artifact, live-publication and original-owner regression definitions for
  permitted work, real threshold/coverage incidents and causal refusals.
- Source review completed; required RCH compilation and runtime qualification
  remain pending. No dependency, journal format, bead or gate is changed.

## 2026-11-30 · Retain live reset through governed learned recovery

- Admit explicitly anchored nonpredictive governed recovery with a fresh
  first-Message checkpoint and one separately funded live reset opportunity.
- Reuse original checkpoint identity/frontier checks, complete recovery guards,
  Stop, paired retention and separate human approval without renewing prior work.
- Add recovered publication, governor deferral/resumption, human rejection, Stop
  and causal fresh-checkpoint refusal regression definitions.
- Correct a new test-fixture epoch barrier during independent review; preserve
  the production precheck. Compilation and required RCH qualification remain
  pending, and no bead or production gate closes.

## 2026-11-30 · Continue governed topology control after anchored recovery

- Admit one explicitly selected topology window on an anchored recovered
  nonpredictive Message with exact paired source/history and policy/campaign custody.
- Validate quiet numerical state, cumulative draw count and sealed continuation
  coordinates before operator/governor startup; preserve acknowledged startup
  recovery outputs on refusal.
- Retain historical source work, numerical spending, independent Stop and fresh
  helper/human review across rebind and later resident releases.
- Add recovered lifecycle and causal boundary regression definitions.
  Independent source review completed; Rust/RCH execution qualification remains
  unavailable. No bead or production gate closes.

## 2026-11-29 · Retain independent governance through live topology succession

- Compose topology control with new nonpredictive governed learned sequences,
  retaining the original governor, campaign history and finite promotion custody.
- Defer governor callbacks during the exact source-control window; preserve
  independent Stop and the original wall lifetime across both source stages.
- Check governor/successor pathname and inode aliases before model/helper assets
  and retain later per-entry custody, recovery and predictive-mode refusals.
- Add seven regression definitions and one child peer harness for actual
  authenticated continuation, human rejection, Stop, admission and stale campaigns
  paired with a fresh successful policy promotion.
- Independent source/API review completed; syntax, formatting, compilation,
  runtime, Clippy and required RCH qualification remain pending. No gate closes.

## 2026-11-29 · Preserve required prediction through live topology succession

- Admit raw/owned predictors at the original zero-draw topology boundary, retaining
  the same observer, numerical owner, source and finite lifetime allowances.
- Refuse acquired/pending forecasts, sampled history and lost coverage before
  opening; obtain the first forecast only after fresh successor verification.
- Add five raw/owned command and custody regression definitions, including
  resident Message/Message/Finish, human rejection, source loss and Stop.
- Independent source/API review completed. The execution workspace is unavailable;
  syntax, formatting, compilation, runtime, Clippy and RCH qualification remain
  pending. No bead or production gate is closed.

## 2026-11-29 · Exercise live predictive promotion and anchored successors

- Add raw/owned actual-command regression definitions for independently labeled
  original cases, authenticated qualified promotion and subsequent Message/Finish.
- Check stale predecessor refusal, exact retry after reconnect, fixed mutation
  and replay allowances, and promotion while live evidence is absent.
- Retain the original six sampled draws/four forecasts and fresh human decisions;
  pair successful promotion with insufficient-replay and rejected-Finish cases.
- Independent source/custody review completed; compilation, runtime execution,
  formatting and required RCH qualification remain pending.

## 2026-11-29 · Keep required forecasts through live Andon window registration

- Admit paid original-recipe raw/owned predictor replay for immutable accounting
  windows through the existing native port and live Tower operator.
- Preserve pending forecasts, exhausted/lost prediction state, numerical work,
  original-window costs and all authority/evaluation coordinates.
- Add five native/Tower and two authenticated live-service regression definitions
  for useful continuation, late accounting, finite custody and human-key refusal.
- Independent source review completed; the execution workspace disconnected
  before new syntax/format checks, and required RCH qualification remains pending.

## 2026-11-29 · Retain independent governance through live learned reset

- Admit one original first-Message reset in newly created nonpredictive governed
  resident sequences, retaining the same governor and finite promotion custody.
- Defer governor callbacks only during the exact reset window; keep original
  wall time, campaigns, prepared reports, cached responses and spent allowances.
- Distinguish governed first admission from resident successors so later entries
  cannot select another checkpoint or replenish the reset grant.
- Preserve effective policy and historical campaigns while stale approvals fail
  native stamp checks; publication still requires fresh independent human keys.
- Add actual-command continuation, human rejection, Stop and stale-approval
  regression definitions. Compilation and required RCH qualification remain
  pending; no production gate or bead is closed.

## 2026-11-29 · Service authenticated topology succession and retain its recovery cut

- Select one quiet learned boundary and freeze independent successor declarations
  before authority startup; keep the original source and finite operator custody.
- Service explicit Next/Propose, original revoking rebind and fresh verification
  on separate Stop-aware turns; require original review and a new human key later.
- Retain exact frozen successor bytes through the original source/history
  checkpoint validator after success, source refusal or Stop.
- Add strict authenticated client validation and actual-command/resident controls.
  Syntax-only parsing and source review passed; required RCH execution is blocked
  before Cargo by the absent runner. Runtime qualification remains pending.

## 2026-11-29 · Control the original topology source through finite Tower custody

- Add a one-time original-source grant with frozen successor selections, exact
  predecessor plans and immutable queued Refresh/Rebind operations.
- Acknowledge original topology revocation before a separate fresh-file check;
  preserve source limits, spending, dispatched liability and both effect keys.
- Connect operator-only Next/Propose subtypes and strict native receipts without
  widening actor intake or adding a verb.
- Add native/Tower regressions and capability-client compatibility; compilation,
  runtime tests and qualified RCH execution remain pending.

## 2026-11-29 · Connect predictive publication to live helper-weight promotion

- Admit original raw/owned forecast recipes with the joint Andon policy and
  explicitly funded live credibility grant in single and resident services.
- Preserve the native settled-forecast, independent qualification and finite
  replay/mutation checks, original observer custody and fresh publication keys.
- Add predictive live Next/independent-evaluation/human-decision controls and
  causal missing-funding, missing-joint and campaign admission regressions.
- Independent source review and scoped Rust syntax parsing completed; required
  RCH execution stopped before Cargo because `rch` is unavailable. No gate closes.

## 2026-11-29 · Promote qualified helper weights with settled required forecasts

- Admit paid helper-weight replay for exact recipe-owned raw/owned predictors
  once original forecasts are settled, healthy and policy-compatible.
- Preserve original likelihood evidence, source inventory, prediction/numerical
  work and fresh publication keys; refuse pending, lost, crossed or exhausted
  forecast histories before operation and replay debit.
- Add explicit forecast refusal reasons to native/Tower plans and the strict
  authenticated client, retaining complete closed-result validation.
- Add six native regression definitions with actual learned publication and one
  client protocol regression. Independent source review completed; compilation,
  formatting, runtime and RCH qualification remain pending.

## 2026-11-29 · Exercise original source custody with predictive accounting

- Add three native regression definitions using the real retained topology
  source and checkpoint through predictive Andon recovery.
- Cover late labels with live source files removed, fresh source/forecast
  continuation without replenishing either lifetime budget, and terminal Stop
  with an unanswered forecast plus exact no-clock/no-write retry.
- Preserve the concurrent native/service implementations and their regressions.
  Both changed Rust files passed grammar parsing and diff whitespace checks;
  required RCH qualification stopped before Cargo because `rch` is unavailable.

## 2026-11-29 · Preserve required owned forecasts across live prompt reset

- Admit the existing explicit owned prompt-audit forecast recipe at an original
  zero-draw checkpoint and live reset opportunity.
- Retain the original forecast session and observer; reject missing custody,
  acquired Message handles and sampled history before opening the window.
- Add authenticated command controls for fresh post-reset prediction and
  independent human approval, plus resident observer and allowance retention.
- Correct reset fixture coordinates and finite work provisioning for the actual
  two-token prompt; assertions continue to require conserved spent work.
- New sources are independently reviewed; compilation, runtime tests and the
  qualified RCH gate remain pending. No production gate or bead is closed.

## 2026-11-29 · Expose predictive mediated Andon in live learned commands

- Route required raw/owned recipes through complete topology/predictor/evaluator
  startup and anchored recovery in single and resident publication services.
- Preserve paired source/history custody, source-work bounds, Stop checkpoints,
  fresh human approval and historical assessment without new forecasts.
- Add six substantive command regression definitions, including changed-contract
  refusals followed by successful continuation and recovery after source loss.
- Keep predictive campaign/promotion exclusions; independent source review is
  complete, with required RCH compilation and runtime qualification pending.

## 2026-11-29 · Combine required prediction with mediated learned accounting

- Install required raw/owned prediction, topology and marginal/joint Andon
  evaluation in one original reserved learned bootstrap.
- Recover through one sealed cursor with exact predictor, graph, accounting,
  anchor and guard requirements before fresh roles, historical reads or Stop.
- Preserve original source-checkpoint continuity, numerical and prediction
  spending, costs, unresolved effects and independent publication keys.
- Add native positive/causal-negative regression definitions and sealed-cursor
  compile-fail examples; required RCH compilation and execution remain pending.

## 2026-11-29 · Run explicit stream reset in the learned publication service

- Admit one checkpoint-bound quiet reset opportunity with finite independent
  queries, replay and audit work; retain custody across reconnects and handoffs.
- Freeze normal numerical/source/time work during reset, check independent Stop
  before each quantum/finalizer, and require fresh evidence and both publication
  keys after acknowledged restoration.
- Add strict authenticated client validation for plans, progress, completion,
  refusals and exact global observations before output or later requests.
- Add actual-command and malicious-response regression definitions; preserve
  concurrent live evaluator integration and first-checkpoint resident semantics.
- Independent source review completed; required compilation, runtime tests,
  formatting and RCH qualification remain pending after workspace loss.

## 2026-11-29 · Connect original learned-stream reset to Tower

- Add one independently retained finite supervisor grant, exact predecessor
  plans, immutable queued requests and separate cooperative owner advancement.
- Reserve both bounded history prefixes before entry; preserve shared spending,
  weak custody, Stop checks, pending barriers and original completion semantics.
- Add sealed Reset/Next wire results, strict nested budget decoding, original
  mount binding and no-spend capability discovery.
- Add native and actual-owner Tower regression definitions, including storage
  poison, operation-kind collisions and the final numerical revision contract.
- Independent source review completed; required compilation, runtime tests,
  formatting and RCH qualification remain pending after workspace loss.

## 2026-11-29 · Keep evaluation responsive during learned generation and review

- Service the original independent evaluator between generation quanta, during
  native/process helper review and successor waits, and while human review waits.
- Preserve Stop priority, original owner custody, journal catch-up and finite
  listener/candidate/I/O/byte/lifetime limits without renewing any grant.
- Add queued-query, delayed-label/human-decision and partial-frame Stop
  regressions; retain original publication and terminal-accounting boundaries.
- Independent source review completed. Required compilation, execution,
  formatting, Clippy and canonical RCH qualification remain pending.

## 2026-11-29 · Retain prediction through live accounted learned services

- Wire required raw/owned forecasts into single-request and resident evaluation,
  preserving original predictor-observer and independent evaluator custody.
- Use exact anchored accounted recovery for continuation and historical labels,
  retaining Stop, original work, complete accounting and one native Fence.
- Admit resident forecast recipes and protect their selected input paths; refuse
  unsupported predictive topology, campaigns and helper-weight promotion early.
- Add substantive service regressions for late labels, original review keys,
  recovery, exhausted allowances and causal input-custody refusals.
  All 15 changed Rust sources passed grammar parsing; required RCH compilation
  and runtime qualification remain pending.

## 2026-11-29 · Cover both promotion ports on the original learned service

- Exercise policy and helper-weight promotion through one authenticated Unix
  operator connection after actual learned publication.
- Cover fresh current-policy qualification, stale saved actions and human keys,
  exact retries, finite grants, withdrawn campaigns and fresh approved Finish.
- Add pre-clock marginal-profile refusal; retain concurrent main implementation.
  Independent source review completed; RCH execution remains pending.

## 2026-11-29 · Cooperatively prepare learned-stream reset

- Prepare both original stream-reset stages through the existing bounded event
  cursor, retaining exact checkpoint, numerical, authority and incident cuts.
- Share the original Begin/completion persistence and restart audit; preserve
  explicit catch-up, failure latches, pending barriers and historical retries.
- Add six regression functions for byte/state/accounting parity, interruption,
  stale custody, both-stage storage failures and acknowledged audit refusal.
- Independent source review completed; compilation, execution, formatting and
  required RCH qualification remain pending after workspace loss.

## 2026-11-29 · Compose required prediction with native Andon evaluation

- Create raw- or owned-predictive learned owners with independent marginal or
  joint evaluation and Andon accounting in the same reserved first image.
- Recover through one sealed original numerical cursor, with exact independent
  predictor, accounting, anchor and guard requirements before roles or Fence.
- Preserve original work, late-label costs, pending forecasts, resets and terminal
  Stop; add six regression definitions including exhausted ordinary capacity.
- Required RCH compilation and runtime qualification remain pending.

## 2026-11-29 · Retain both learned promotion capabilities

- Admit a separate helper-weight promotion grant alongside live learned policy
  governance when original joint Andon accounting and both numerical budgets
  are explicitly selected.
- Reuse original owner/grant custody, current-policy marginal and joint
  qualification, complete campaign stamps and independent publication keys.
- Add two actual-command admission regressions and two native composition
  regressions, including useful post-promotion publication and causal refusals.
- Exercise the complete learned command with independent governor/evaluator
  processes, both real promotions, current-policy qualification, retained grant
  budgets, historical retries and Stop after a held Finish.
- Independent source review completed; required compilation, execution,
  formatting and canonical RCH qualification remain pending after workspace loss.

## 2026-11-28 · Compose joint learned accounting with live policy governance

- Admit explicit joint Andon `/2` accounting with the original independent
  evaluator, governor and numerical policy-promotion operator.
- Install the complete joint policy atomically with the campaign and learned
  contracts, preserving original mediated custody and exact anchored recovery.
- Reject omitted or changed independent joint recovery requirements before
  replay/Fence without replacing source/history output or renewing authority.
- Add four actual-command joint regressions and expand both admission matrices;
  preserve original promotion, late-label, fresh-human, Stop and source-loss
  coverage. Independent review, Rust 2024 parsing and scoped formatting passed;
  required RCH compilation and runtime qualification remain pending.

## 2026-11-28 · Expose declared mediation verification through Tower operators

- Connect `verify` to original-owner graph checks and sealed
  `fa.mediation-verification/1` observations with exact request, registration,
  scope and graph/inventory/authority binding.
- Add finite operator profile selection, retained grant custody and capability
  discovery without spending queries or installing a live cut.
- Validate authenticated responses against the selected scope, checker ceiling
  and conditional claim before output or any later explicit request.
- Add eight Tower, six operator-service and eight client regression functions;
  update complete capability coverage and document the executable workflow.
  All 22 changed Rust files passed Rust 2024 parsing and scoped formatting;
  required remote compilation, runtime and canonical qualification remain pending.

## 2026-11-28 · Verify original mediation cuts without installing authority

- Add a finite, separately held original-owner verification port with exact
  graph/inventory/authority selection and immutable acknowledged evidence.
- Distinguish verified coverage, bypasses, unreachable sinks, withdrawn or
  incomplete sources, stale pins and exhausted checks without certification.
- Preserve canonical bytes, accepted cuts, one-use admission snapshots and
  separate congress/human publication requirements.
- Add nine native regression functions and five compile-fail authority cases;
  source review is complete, with required compilation and execution pending.

## 2026-11-28 · Keep learned evaluation active across policy promotion

- Compose resident learned publication with original marginal Andon accounting,
  an independent evaluator, a separate governor and paid numerical promotion.
- Retain both native roles through creation and exact anchored recovery,
  including original optional topology/source custody, without renewing budgets.
- Keep delayed old-policy labels historical and require fresh helper/human
  approval after promotion; preserve historical evaluation-only role retirement.
- Add seven actual-command and two admission regression functions covering
  promotion, labels, recovery, human rejection, Stop, topology and source loss.
  Required remote compilation and execution remain pending.

## 2026-11-28 · Connect logical Cost to live Tower operators

- Connect `cost` to separately granted original-owner observations and sealed
  `fa.cost/1` responses with exact scope, basis and logical counter semantics.
- Add explicit finite operator profile selection, no-spend capability discovery,
  retained service custody and strict authenticated client response validation.
- Add seven Tower, five service and seven client regressions; preserve complete
  operator-capability coverage and document the executable request workflow.
- Targeted native/Tower integration type-checking passed with the qualified
  nightly. Runtime code generation was killed; broader executable qualification
  remains pending after repeated host outages.

## 2026-11-28 · Expose original numerical cost through finite disclosure

- Add a separate original-owner Cost port with finite shared query spending,
  revocation, exact acknowledged basis and sealed observation-only snapshots.
- Report native cumulative numerical/monitoring work and learned active versus
  cumulative work/telemetry without inference, replay, payloads or new authority.
- Preserve missing numerical sources as unknown and leave physical cost and
  complete control overhead unmeasured.
- Add eight causal integration tests, five authority compile-fail examples and
  the native contract. Executable and canonical qualification remain pending.

## 2026-11-28 · Keep recorded native receipt services read-only

- Reject credibility-promotion and Andon-window mutation grants in recorded
  native recovery before operator listener/grant creation, while preserving
  explicitly authorized live generated and governed use.
- Extend actual receipt recovery regressions with both mutations and paired
  allowed observation/live selections; retain original publication and charges.
- Repair two guarded recovery test compilation blockers through the existing
  checked stream snapshot, preserving their publication equality checks.
  Runtime and canonical qualification remain pending.

## 2026-11-28 · Evaluate governed learned cases after shutdown

- Admit complete independently selected effective-policy and campaign
  requirements in explicit historical learned evaluation, preserving original
  numerical, accounting, history and recovery-floor contracts.
- Drop recovered governor custody and retain evaluator/Stop service only;
  delayed old-policy labels preserve case identities and historical costs.
- Add four regression definitions with actual publication/Hold, policy promotion,
  strict mismatch/rollback, Stop and custody cases. Live campaign restrictions
  remain intact; required compilation/runtime qualification remains pending.

## 2026-11-28 · Bind filesystem publication to its retained resources

- Pin the original directory, owner lock and visible canonical file across live
  publication and surviving-controller recovery; refuse replacement paths before
  they can redirect an approved effect or return a cached receipt.
- Preserve unknown charges and exact executed receipts; restoring the original
  objects allows the existing durable recovery and reconciliation protocol.
- Add boundary and public broker regressions with permitted restoration and
  fresh-publication twins. Required compilation/runtime qualification is pending.

## 2026-11-27 · Evaluate governed native history after policy promotion

- Accept explicit complete native policy/campaign requirements in historical
  `--evaluate-only`, alongside independent evaluation and accounting contracts.
- Retain delayed original-policy labels and historical false-stop accounting
  after shutdown while dropping recovered governor authority and preserving
  numerical work, publication and effect charges.
- Reuse the strict requirements parser and add actual native/history, floor,
  custody, grammar and Stop regressions. Runtime qualification remains pending.

## 2026-11-27 · Retain native evaluation across live policy governance

- Compose resident native generation, marginal/joint Andon accounting and the
  original independent evaluator with live governor/operator policy promotion.
- Preserve checked feeds, delayed old-policy cases, numerical work, charges,
  finite allowances, fresh human approval and the original Stop lifecycle.
- Recover through both independent floor and policy/campaign documents without
  weakening either; add real transport and causal regression definitions.
  Compilation and runtime qualification remain pending.

## 2026-11-27 · Compose native evaluation and policy governance atomically

- Add an explicit campaign selection to the original evaluated native bootstrap,
  preserving source, numerical, publication, accounting and terminal-reserve
  contracts in one acknowledged image.
- Return separately held governor and evaluator roles; require complete exact
  campaign/policy and accounting contracts through original anchored recovery.
- Add six regression definitions, including actual publication, policy promotion,
  delayed labels and storage failures. Runtime qualification remains pending.

## 2026-11-27 · Resume interrupted governed native publication

- Add explicit governed `--continue-generation` through the original guarded
  cursor, requiring complete independent policy/campaign expectations and both
  retained input and new-output history anchors.
- Reuse pending or completed native text and original numerical spending across
  the selected Message/Finish suffix, preserving Stop and separate governor,
  operator, helper and human custody.
- Add recovery, transport, intent, custody and CLI regressions. Compilation and
  runtime qualification remain pending.

## 2026-11-27 · Preserve autonomy trajectory and dwell under source corrections

- Keep accepted enrollment, promotion, demotion and passport-change identity
  order through exact retractions, preventing stale dwell baselines and forks.
- Preserve explicit incompleteness and actual live supports; restore dependent
  findings only when the original sources return.
- Add causal correction, branch, passport and replay regressions. Compilation
  and runtime qualification remain pending.

## 2026-11-27 · Evaluate governed publication history after the policy governor retires

- Accept independently pinned governed history in ordinary --evaluate-only recovery, allowing original delayed labels after the governor and promotion operator have retired.

## 2026-11-27 · Replay candidate policies against anchored native generated history

- Add a read-only native generated-history selection to policy-replay. It requires an independent anchor and emits the existing bounded policy comparison report.

## 2026-11-27 · Capture learned checkpoints before sampling under independent evaluation

- Evaluated learned generation accepts a pre-sampling checkpoint on a functional restart boundary. Publication and independent labeling retain their original authority checks.

## 2026-11-27 · Keep checked publication feeds across resident native evaluation

- Resident native publication supports checked feeds and optional snapshot fallback alongside evaluation, including anchored continuation across a Message/Finish sequence.

## 2026-11-27 · Keep evaluation and accounting through live policy promotion

- Compose ordinary Tower Andon publication with independent policy governance,
  preserving original evaluator custody, pending old-policy cases, charges,
  incidents and finite service allowances.
- Install campaign and marginal/joint accounting guards atomically at creation;
  require exact independently selected policy/campaign history for recovery.
- Keep fresh helper/human approval for each effect and reject overlapping
  evaluator/governor identities or custody. Add transport regression scenarios;
  compilation and runtime qualification remain pending.

## 2026-11-27 · Continue interrupted ordinary native publication sequences

- Add explicit independently anchored `--continue-generation` for an ordinary
  pending or completed-unsubmitted native Message, followed by its selected
  remaining Messages and optional Finish on the same numerical owner.
- Preserve original work, Stop, whole-suffix identity admission and fresh
  source/helper/human review; reserve nested publication inputs against history
  outputs before recovery.
- Add eleven regression definitions. Compilation and runtime qualification
  remain pending.

## 2026-11-27 · Preserve coverage history across source corrections

- Permit exact first, middle and latest coverage-transition withdrawal without
  discarding the original active predecessor or rejecting a lawful correction.
- Retract findings that depend on a missing transition, preserve independent
  findings and restore exact supports when the original source returns.
- Reject stale forks and identity substitution atomically; add nine public
  regression definitions. Compilation and runtime qualification remain pending.

## 2026-11-27 · Keep held-out joint credibility creation retryable

- Standalone and witness-checked joint credibility creation now admit the complete first image against the resolved destination before claiming storage, including feed and fallback configuration.

## 2026-11-27 · Keep a redirected parent alias from claiming the wrong destination

- Initial journal creation rechecks the selected parent after encoding and creates the directory using the resolved identity. A redirected alias observed during encoding now leaves both destinations available.

## 2026-11-27 · Preserve the requested path after ordinary bootstrap refusal

- Basic delivery and oversight, native and learned text streams, and witness-checked publication now admit the complete path-bound journal before creating the directory. A caller can correct an insufficient byte limit and retry the same destination.

## 2026-11-27 · Retry native source-backed publication after first-image refusal

- Ordinary, governed and independently evaluated native generation preflight the encoded journal and its reserved capacity before exclusive store creation. All three issue their original roles after durable replacement.

## 2026-11-27 · Allow a corrected guarded bootstrap to retry at the same path

- Encode the complete path-bound journal, including terminal recovery capacity, before creating a guarded authority directory. The original exclusive lock and durable replacement still precede role issuance.

## 2026-11-27 · Use change-feed witnesses with native independent evaluation

- Single-request generated publication accepts checked feeds and optional exact current snapshot fallback alongside the independent evaluator. Anchored recovery checks the selected publication profile before fencing, including in historical evaluation-only mode.

## 2026-11-27 · Check paged candidate policy traces against retained observations

- The replay client checks candidate results against facts disclosed by the original policy trace. It rejects contradictory decisions even when a passing Boolean arm masks the difference, and rejects missing-read claims for individually provable retained reads.

## 2026-11-27 · Keep canary assessments consistent after a round is withdrawn

- Validate independent canary assessment chains before selecting consequence-drift windows. A missing round can acquire a later resolution, and restoring the original round recovers its finding with the original supports. Contradictory final labels reject the update atomically.

## 2026-11-27 · Evaluate delayed truth for topology-protected learned history

- Support `--evaluate-only --topology-profile` for original learned Message and
  Finish histories with exact paired v2 source/history custody and new outputs.
- Keep the original topology observer unbound while independent labels arrive;
  retain the same source documents, spent work and last operation without live
  source reads, numerical resumption or publication authority.
- Export matching acknowledged history/source cuts after evaluator retirement,
  terminal Stop or listener startup failure. Permit corrected restart from the
  exported Fence pair and reject unsupported successors or changed contracts.
- Add four core and six service regressions, including actual Finish selection,
  independent late truth, Stop priority and numerical-work refusal. Scoped
  parsing/format checks and source review passed; RCH execution remains pending.

## 2026-11-27 · Keep failed publication admission retryable

- Validate complete guarded/native bootstrap event counts and recovery-reserve
  dimensions before creating the authority directory. Invalid capacity no longer
  strands an empty store that blocks a corrected create at the same path.
- Retain exact-limit startup and the original recovery Fence, with regression
  coverage across ordinary, checked, joint and campaign-governed selections.
- Required RCH compilation and runtime qualification remain pending.

## 2026-11-26 · Recover an acknowledged learned-service creation after startup failure

- Retain the selected history and topology checkpoints when listener setup
  fails after the first durable image and source binding. An operator can
  continue generation from that pair after correcting the endpoint conflict.

## 2026-11-26 · Resident learned topology and independent evaluation

- `serve-learned-generated` accepts a topology profile alongside the independent
  evaluator and Andon profile for creation and anchored sequence recovery.
- Both retained archives cover the same owner across entries. Every release
  spends from the original source allowance and requires fresh review.
- Check checkpoint destinations against future inputs and service sockets
  before loading model assets or starting the service.

## 2026-11-26: compose live learned evaluation with topology and paired recovery custody

- Support single-request learned Andon creation and anchored generation,
  Message and Finish continuation with the original topology source.
- Install the independent evaluator, optional joint policy, accounting and
  original topology through the existing atomic native constructor.
- Require exact paired v2 source/history checkpoints before replay; preserve
  rights, numerical/source work and complete independent recovery expectations.
- Retain both acknowledged outputs after recovery Fence or terminal Stop,
  including fresh source-binding and later startup failures.
- Add four substantive service regressions and an authenticated evaluator child
  for real publication, late truth, exact recovery and causal failure/Stop cases.
- Preserve resident/evaluation-only topology exclusions and the existing
  predictor/governor/held-out boundaries. Scoped syntax and formatting passed;
  required remote compilation and runtime qualification remain pending.

## 2026-11-26: connect resident native generation to original joint evaluation

- Admit explicit joint Andon `/2` during resident native creation and anchored
  continuation, installing the immutable policy with the original first image.
- Require the original joint profile before provisioning a numerically funded
  live credibility-promotion operator, retaining finite custody across entries.
- Add four service regression definitions for real generated publication,
  independent labels and human rejection, cumulative grants, exact joint-policy
  recovery refusals and an approved recovered Finish.
- Preserve decoder work, charges, fresh approval, Stop and existing unsupported
  composition boundaries. Scoped source parsing/formatting passed; required
  remote compilation and runtime qualification remain pending.

## 2026-11-26: retain paid credibility promotion through live learned evaluation

- Reject a selected credibility-promotion grant without the original joint
  Andon policy before live learned clocks, listeners, storage or numerical work.
- Preserve the existing joint bootstrap, exact recovery contract and resident
  evaluator/operator ownership across request handoffs.
- Add two live service and three numerical regression definitions for paid
  grant discovery, independent human decisions and truth, exact promotion,
  Unknown charges, unused refunds, fresh publication and causal budget/stale
  refusals. Required remote compilation and execution remain pending.
- Document complete learned command/profile selection and the authority
  withdrawal and fresh approval requirements of subsequent publication.

## 2026-11-26: connect original Andon windows to the live operator

- Add the registered L8 `register-andon-window` mutation and a bounded `next`
  plan, both tied to the original owner, full predecessor and frozen budget.
- Retain an optional finite `andon_window` grant across authenticated operator
  connections; expose its unspent allowances through capability discovery.
- Validate complete explicit document sequences before connection and bind
  returned plans/receipts to the locally selected budget and exact native cut.
- Add nine public Tower and twelve service/client regression definitions,
  plus the profile, recovery and explicit command contract. Repair two existing
  test-module resolution blockers and the new fixture's original clock binding.
- Pass 48 selected native/Tower integration tests and full example type checking.
  Two scoped example tests pass; ten socket cases are blocked by sandbox EPERM
  and disabled escalation. The full example test build was killed by the host;
  full canonical and remote RCH qualification remain open.

## 2026-11-26: register original Andon windows without replacing the live owner

- Delegate one independently selected immutable accounting window through finite
  original supervisor custody, with complete owner and expected-budget assertions.
- Preserve the original evaluator so a benign assessment blocked by a missing
  occurrence window can succeed after registration on the same running owner.
- Reuse the durable native transition, exact no-op and original source/numerical
  admission; preserve authority, charged costs and incident-opening provenance.
- Add fifteen native regression definitions for useful label recovery, exact
  guarded reopen, finite work, source failure, numerical gates and refusal paths.
  All fifteen passed on the combined source using standard LLVM nightly; scoped
  formatting passed. Canonical and remote RCH qualification remain open.

## 2026-11-26: compose learned topology custody with independent Andon evaluation

- Install the original learned recipe, topology, marginal or joint evaluator,
  complete Andon accounting and terminal reserve in one acknowledged first image.
- Add sealed cooperative recovery that independently pins original/current
  topology and availability alongside every accounting, joint, publication,
  policy and counter requirement before returning authority.
- Preserve original Message/Finish selection and native Stop with no alternate
  numerical replay, restored approvals or refund of unknown effects.
- Add six focused regression definitions, including actual publication before
  and after recovery, fresh role custody, complete-contract refusals and exact
  terminal retry. Source review and scoped Rust formatting passed; required
  remote compilation and runtime qualification remain open because RCH is absent.

## 2026-11-26: serve jointly evaluated learned publication and recovery

- Admit explicit version-two Andon profiles for single and resident learned
  services, preserving the existing marginal profile and every separately
  required publication, predictor and governance contract.
- Select atomic joint startup and pin the complete independent joint policy
  during generation continuation, Message/Finish recovery and historical-only
  evaluation. Preserve original evaluator custody, label accounting and Stop.
- Add service regressions for real publication, separate human decisions,
  independent labels, recovery refusals and resident handoffs; repair overlapping
  accounting windows in the shared recovery test fixture.
- Pass Rust parsing and scoped formatting checks for all twelve changed Rust
  files, plus whitespace and independent source review. Required RCH compilation
  and runtime qualification remain pending because the runner is absent.

## 2026-11-25: connect qualified helper weights to the live Tower operator

- Connect a separately selected credibility_promotion capability to the existing
  Next/Promote verbs on the same running independently evaluated owner.
- Require original-owner, operator/Permit, full audience, registration and exact
  predecessor checks; reserve complete response capacity before native mutation.
- Retain one finite custodian across operator connections and expose its actual
  allowances through nonspending capability discovery.
- Validate closed plan/action and receipt documents in the authenticated client;
  preserve explicit selection and stop after malformed or foreign responses.
- Add five Tower and eight live service/client regression definitions, an exact
  operator profile and complete usage examples. All 28 changed Rust files pass
  scoped syntax parsing; required remote compilation/runtime qualification is open.

## 2026-11-25: delegate jointly qualified original helper-weight promotion

- Add separate finite supervisor custody for one original helper-weight
  promotion, with original marginal and immutable joint qualification.
- Bind the complete native predecessor, preserve exact live retries across weak
  clones, and spend entered mutations before replay or uncertain failure.
- Retain charged and Unknown effects, refund only unused native reservations,
  and require fresh original helper/human approval after promotion.
- Require explicit complete-history numerical funding and reject unsupported
  action-forecast requirements without inventing independent custody.
- Add eleven public native regression definitions and five compile-fail
  authority examples. Required RCH execution could not start; compilation and
  runtime qualification remain open.

## 2026-11-26: withdraw Andon findings without rewriting original openings

- Retain exact, previously validated opening prerequisites so source corrections
  withdraw dependent findings instead of moving the crossing to a later label
  and refusing the whole update.
- Preserve strict fresh-opening and earlier-crossing checks, including when an
  original prerequisite is missing; validate disposition conflicts before
  incompleteness shortcuts.
- Stage opening provenance atomically and reconstruct it through accepted source
  history replay, including open and evidence/policy-closed incidents.
- Reproduce four pre-fix failures and pass all ten new regressions plus the
  59 base, extended and Tower tests on the current combined source cut.
  The 20 standing tests also pass on this cut: 89 selected integration tests in all.
  Full canonical and remote RCH qualification remain outstanding.

## 2026-11-26: maintain standing findings through exact tuple indexes

- Rebuild affected finding keys from each final closed batch across all four
  standing queries, preserving weighted joins, exact replacement and independent
  blocker multiplicities.
- Preserve unaffected findings, atomic rollback, hidden support alternatives and
  coarsening/spill state across empty or unrelated batches.
- Verify exact weights and support content against the independent full oracle.
  Separate indexed work from batch visits and label retained payload estimates.
- Pass all 11 boundary and nine new indexed-maintenance tests with the complete
  reference crate on standard LLVM nightly. The local canonical gate stops at
  source-inventory/digest mismatch; full and remote RCH qualification remain open.

## 2026-11-25: resolve censored independent roster assessments

- Accept one strictly later independent Benign or ConfirmedViolation label after
  a censored hold, retaining both original observations and exact finding support.
- Reject repeated censoring, final-label replacement, ambiguous sequence order
  and hidden conflicts atomically; preserve exact retraction/restoration.
- Share the ordered assessment law with the existing canary query and restore
  compilation of the Tower findings address-tampering test.
- Add eight public regressions. The 26 base-query, 29 extended-query and four
  Tower findings integration tests passed on a frozen local standard-LLVM build;
  full workspace and remote RCH qualification remain outstanding.

## 2026-11-25: bootstrap jointly evaluated learned publication

- Install the original learned recipe, independently selected joint credibility
  policy, evaluation protocol, Andon accounting and terminal reserve in one
  acknowledged first image, before returning any live role.
- Preserve the original generation, helper/human approval and label-accounting
  paths. Complete guarded recovery requires the exact joint policy; no marginal
  fallback or separate held-out publication-policy substitution is introduced.
- Add core regression sources for useful publication, original label charges,
  exact recovery and failure before storage. Remote execution remains pending.

## 2026-11-25: traverse bounded independent evaluator inventories

- Add explicit `--max-pages` to fresh pending and all-case evaluator listings,
  retaining default one-page and manual-cursor behavior.
- Follow exact original continuations with cross-page revision/count checks,
  one original client clock/work/byte/candidate budget and pinned observed
  supervisor credentials. Flush each complete JSON page before continuing.
- Preserve partial output and report incomplete discovery on stale history,
  Stop, output/transport/authentication failure or finite allowance exhaustion;
  never retry, restart, label or approve an effect.
- Add sixteen native-service and cross-page wire regression definitions with
  direct client deadline/page/candidate guard assertions.
- Update command help and the registered verb. Final source/blob review is
  separate from unavailable Rust/RCH compilation and runtime qualification.

## 2026-11-25: compose accounted native sequences with exact actor prechecks

- Admit explicit per-release exact prechecks during accounted native creation,
  confirmed-Message recovery and interrupted-generation continuation.
- Preserve the original disclosure grants, evaluator, accounting windows,
  numerical work, Stop/deadline and separate human publication keys.
- Validate all future disclosure endpoints and selected inputs together before
  live setup. Bind recovered disclosures to the actual post-Fence epoch.
- Add nine service and manifest regression definitions for permitted publication, null
  selection, human rejection, stale epochs, custody aliases, partial-frame Stop
  and recovered numerical/accounting continuity.
- Keep execution qualification open: the required RCH command could not start,
  and the workspace disconnected after source and scoped syntax review.

## 2026-11-25: derive the remaining three risk-theater query families

- Add exact-rational consequence drift from original rounds, closed comparison
  windows, distinct canary samples and independent outcomes.
- Add repeated roster closure detection using predeclared original Andon
  budgets, one charge per held round and exact incident/authorization history.
- Add componentwise coverage erosion with active predecessor checks and
  support for the complete earlier transition chain.
- Preserve incomplete evidence, immutable optional configuration and causal
  insert/retract behavior. Add 29 comparative and configuration regressions
  alongside the 18 basic query regression definitions.
- Keep native activation and FA-125 qualification open; source review does not
  substitute for the unavailable remote compilation and runtime gate.

## 2026-11-25: evaluate ordinary Tower history without publication re-entry

- Add explicit `--evaluate-only` to ordinary Tower `serve-open` and
  `serve-open-checked`, requiring recorded request IDs, the original Andon
  contract, an independently held evaluator, and guarded input/output history.
- Select exact original requests before the sole Fence. Bind only the evaluator
  and authenticated Stop endpoints; preserve cases, marginal/joint accounting
  and uncertain effect charges without source/helper acquisition or retries.
- Preserve Stop priority through replay and Ready, finite evaluator allowances,
  endpoint/input custody, and final acknowledged history. Refuse a previously
  stopped owner without resuming its old cleanup.
- Add eleven service regressions and two parser regressions, including delayed
  labels, original Hold, exhausted allowances, checked/joint profiles, exact
  recovery guards, partial frames, startup failure and stopped-owner retention.
- Independent source review and scoped text checks are complete. Final scoped
  formatting, required RCH compilation, runtime tests and canonical qualification
  remain pending because the required Rust/RCH tooling is unavailable.

## 2026-11-25: discover pending independent evaluations without known round IDs

- Extend `evaluator-case` with explicit `--pending` discovery through the original
  authenticated evaluator endpoint and the same finite transport allowance.
- Return up to sixteen minimal unassessed/censored case identities per page across
  policy generations. Separate unfinished reviews from labelable applied cases.
- Pin continuation to the original evaluation revision; changed cases or labels
  require explicit rediscovery. Preserve original role custody, Stop, response
  limits and independent assessment without new clock, source or effect work.
- Add native, protocol, service and client regressions and extend actual recovered
  evaluation-only history coverage. Preserve the exact-round command and schemas.
  Remote compilation and execution qualification remain pending.

## 2026-11-25: derive governance findings from declared typed facts

- Add immutable, scoped reference queries for helper retirement after confirmed
  holds, autonomy dwell/report violations and unfunded scheduled audits.
- Distinguish closed report absence from unavailable evidence; retain exact
  support and lifetime record identity through atomic history corrections.
- Feed derived changes into the existing checked detector and keep per-family
  completeness alongside the result.
- Add positive and causal regression sources. Native ingestion and qualification
  remain open; no compilation or runtime execution is claimed.

## 2026-11-25: list historical cases through the authenticated live evaluator

- Extend `evaluator-case` with bounded listing and explicit revision-pinned
  continuation, preserving the existing exact-round command and endpoint.
- Validate complete response identity, inventory counts, assessment progress
  and continuation metadata before output; return explicit stale/missing
  observations without automatic retries or private label disclosure.
- Retain original credential, Stop, EOF, candidate, byte, I/O and lifetime
  boundaries. Add six protocol, four service and five client regression tests,
  including discovery through independent native assessment on one owner.
- Update the operator contract, command usage and existing vocabulary entry.
  Required remote compilation and runtime qualification remain pending.

## 2026-11-25: discover original native evaluation cases in bounded pages

- Add independently role-bound enumeration of applied evaluation cases, with
  minimal identities and pending/censored/resolved progress. Keep unapplied
  reviews explicit without exposing labels, verdicts or native tickets.
- Pin continuation to both original journal and evaluation revisions, refusing
  changed history and nonexistent cursor boundaries without mutation.
- Read at most one bounded page from the original ordered ledger rather than
  recomputing a full credibility report. Preserve existing storage and recovery
  custody; add native positive and causal regression sources.
- Required remote compilation, runtime tests and canonical qualification remain
  pending because RCH is unavailable. No production qualification is claimed.

## 2026-11-25: select recorded ordinary requests before recovery authority

- Add immutable original-request selection to the fully verified native Andon
  recovery cursor, preserving exact held, refused and uncertain statuses.
- Keep incomplete/failed histories unavailable and retain original canonical
  and staging bytes without replay, reconciliation or another journal event.
- Add three public regressions, including delayed independent labeling with
  original Unknown charges preserved. Scoped syntax/format and whitespace
  checks passed; required remote compilation/runtime qualification is pending.

## 2026-11-25: preserve standing oversight across rejected updates

- Commit fact, support, frontier and sequence changes only after the independent
  batch comparison succeeds; preserve the previous engine after late failures.
- Require the exact next closed boundary and exact fact identity for retractions
  and replacements. Reject malformed public snapshots and support paths before
  they can produce findings or apparent absence.
- Keep antichain width failures and semantic-generation rebuilds atomic, with
  causal regressions that continue successfully after a refused update.
- Document the bounded reference contract. Required remote compilation,
  runtime execution and canonical qualification remain pending.

## 2026-11-24: receive delayed independent labels on native history

- Add explicit evaluation-only reopening for recorded native Messages and
  Finish requests, with the complete independent anchor/accounting contract.
- Share immutable original Message and Finish selectors between live history
  and sealed recovery. Bind exact recipes, prefixes and accepted target receipts
  before fencing, including historical requests after later numerical work.
- Keep authenticated Stop and one finite evaluator without actor/human-review
  listeners, source/helper acquisition, generation resume or effect retries.
  Preserve original work and charges and retain the final acknowledged anchor.
- Add four service and two core regression tests. Source review and scoped
  whitespace checks are complete; remote compilation/runtime qualification is pending.

## 2026-11-24: receive delayed independent labels on learned history

- Add explicit evaluation-only reopening of an accounted learned Message or
  recorded Finish, with independent input/output anchors and complete original
  recovery requirements checked before the sole Fence.
- Reuse the original finite evaluator and authenticated Stop while exposing
  no actor or human-review listener. Preserve numerical spend and unresolved
  effect charges without source refresh, helper work or effect retry.
- Retain acknowledged labels in the final history and add positive and causal
  regressions. Execution qualification remains pending remote RCH availability.

## 2026-11-24: continue interrupted accounted native resident generation

- Add explicit `--continue-generation` to resume an original pending or
  completed-but-unsubmitted first Message and serve its remaining resident
  sequence, including a singleton Message. Retain the original sampled prefix,
  numerical command, work budget and independently anchored accounting history.
- Scan every selected actor and future generation against retained history before
  new work. Preserve fresh source, helper review and separate human approval;
  first-release refusal prevents successors while retaining spent work.
- Carry one recovered owner and independent evaluator through later Messages and
  Finish. Keep original Stop/Ready handling, complete registered windows and
  finite allowances; singleton Finish still selects a confirmed predecessor.
- Add five causal regression functions and document the complete selection.
  Required remote compilation, runtime tests and canonical qualification remain
  pending.

## 2026-11-24: recover accounted resident native publication

- Resume a confirmed native Message's remaining resident suffix under explicit
  history, accounting and recovery requirements. Preserve original numerical
  work and liabilities through later Messages and singleton Finish.
- Share the original checked native replay driver between single-request and
  resident recovery. Retain Stop priority, independent floors, complete current
  windows, one recovery Fence and acknowledged failure history.
- Keep one independently authenticated evaluator and its finite allowance
  across recovered handoffs. Every new effect retains fresh source, helper
  review and human approval; future inputs and endpoints retain separate custody.
- Add actual-service recovery regressions and the operator contract. Required
  remote compilation, runtime tests and canonical qualification remain pending.

## 2026-11-24: recover accounted native generated publication

- Resume native plain or simple checked generated publication through the
  original accounted recovery cursor, using independent history and explicit
  journal/control/authority floors. Retain original numerical work, evaluation
  cases, accounting windows and liabilities.
- Service original Stop and deadline through every replay boundary and Ready;
  fence before fresh live roles, and retain acknowledged history on Stop,
  receipt-only refusal or source failure. Every new effect still needs fresh
  source, helpers and independent human approval.
- Add seven recovery integration regressions and strict bounded requirements
  parsing tests. Source review is complete; required remote compilation and
  runtime qualification remain pending.

## 2026-11-24: exercise accounted resident recovery across its full suffix

- Add eight causal regressions to the resident learned recovery integration:
  interrupted generation, Message/Finish succession, singleton Finish without
  new draws, historical evaluation cases, shared evaluator candidate limits,
  independent rollback/window/revision requirements, Stop during replay, and
  future input/endpoint custody.
- Preserve the concurrently landed resident recovery implementation and its
  existing tests. Exercise the final singleton fixture through two actual
  published Messages and bounded helper retirement before recovering Finish.
- Source review is complete. Final integrated sources have not been compiled or
  executed; the required RCH gate could not dispatch to a remote worker.

## 2026-11-24 · Resident recovery, checkpoint custody and source admission

- Resume an evaluated resident learned sequence from an independent history
  anchor. Remaining releases share the recovered owner and one evaluator
  allowance. The final anchor includes acknowledged late assessments.
- Preserve future witness, credential and topology paths when selecting
  checkpoint outputs. Resolve the reserved review module in the operator.
- Validate window intervals, false-stop totals and disclosed round ownership
  across each Tower Ledger or Findings report.
- Bind Cargo target and manifest paths to the verified snapshot, include
  workspace Cargo configuration, and keep native review tests within the
  existing inventory depth ceiling.

## 2026-11-23: continue accounted learned work with independently anchored recovery

- Extend paired live Andon/evaluator selection to explicit unfinished generation,
  next Message and Finish, requiring retained input and new output anchors.
- Reuse original numerical replay and every deadline/Stop checkpoint; exact
  independent accounting windows/floors and learned contracts precede live roles.
- Preserve the original terminal Stop suffix and acknowledged startup cut;
  retain the successor anchor even when a later predecessor check refuses.
- Require fresh source, helper and human custody for new publication; carry old
  pending cases into independent post-review evaluation under finite new service
  invocation limits while retaining native cumulative work and accounting.
- Add nine substantive causal regressions plus an evaluator process harness.
  Source review/qualified scoped checks are separate from required RCH compilation,
  execution and canonical qualification, which remain pending.

## 2026-11-23: recover accounted learned owners through original native replay

- Add a sealed anchored learned recovery cursor that carries complete independent
  evaluation/Andon, numerical, guard, publication, policy and floor expectations.
- Preserve the original replay owner, exact canonical cut, work accounting and
  terminal reserve; return fresh separate roles only after its acknowledged fence.
- Retain pending labels, false-stop costs, incident supports and unknown effects
  through ordinary recovery and explicit original pending reset completion.
- Keep original clock-free admission Stop and terminal drain paths available
  after full verification without first releasing live roles.
- Add public positive/causal-negative regression sources for reconstruction,
  new two-key work, expectation/floor failures, forks, reset and terminal control.
  Required remote compilation, execution and canonical qualification stay pending.

## 2026-11-23: evaluate resident learned cases across Message and Finish

- Compose paired Andon/evaluator profiles with fresh resident learned creation,
  installing the original guarded numerical and accounting owner atomically.
- Retain one independent evaluator and its remaining original budgets through
  Message/Finish handoffs, helper retirement and final or early held outcomes.
- Keep completed cases assessable after actor transport failure while ending
  succession, retaining the original error and preserving Stop/control priority.
- Retire label authority before final reply-only grace and retain acknowledged
  assessments in the original history anchor without source or generation retries.
- Preflight complete future entry roles, sockets, metadata and delayed inputs;
  refuse unsupported governance, recovery and prediction compositions explicitly.
- Add independent process/socket regressions for actual resident command dispatch,
  original early/final cases, Hold/rejection, finite candidates, partial-frame
  Stop/deadline handling, intermediate actor failure and custody negatives.
  Qualified scoped parsing and whitespace checks passed; required remote RCH
  compilation, runtime tests, Clippy and canonical qualification remain pending.

## 2026-11-23: retain final ordinary cases for independent evaluation

- Preserve the original live evaluator after the final ordinary Tower request,
  including helper Hold, for bounded case discovery and independent assessment.
- Reuse original owner, role and finite budgets through creation or guarded
  recovery; never start another request, review or publication from this phase.
- Keep Stop and operator Fence ahead of labels, preserve independent evaluation
  after actor transport failure, and retire intake before reply-only grace.
- Retain acknowledged late labels in the final history anchor and add seven
  substantive process/socket regressions plus two gated subprocess entries.
  Qualified scoped parsing/format and whitespace checks passed; required RCH
  compilation, runtime tests, Clippy and canonical qualification remain pending.

## 2026-11-23: evaluate the original learned owner after live review

- Add explicit paired Andon/evaluator selection to fresh learned creation with
  original actor ingress, complete native startup and independent history output.
- Serve discovery and assessment after the original numerical/helper/human work,
  retaining one evaluator and the remaining original time/candidate/I/O budget.
- Keep final Hold labeling on the same owner without source reload, generation,
  helper or effect retries; preserve original Andon costs and human approval.
- Narrow the evaluator's own deadline when actor acceptance selects an earlier
  due time, and retire label authority before reply grace and history capture.
- Refuse unsupported recovery, resident, predictive, joint, topology, campaign
  and checkpoint compositions before clock or owner work.
- Add six substantive learned-service regressions, one independent-process
  harness and one deadline regression. Scoped qualified syntax/format and
  whitespace checks pass; required RCH compilation/execution remains pending.

## 2026-11-23: expose original calibration incidents through Findings

- Connect the registered Findings verb to the original native credibility/Andon
  owner, independent operator grant, sealed Tower wire and authenticated client.
- Share the existing finite Ledger allowance; preserve exact source cuts, native
  thresholds, full-width costs, opening/support rounds and custody failures.
- Keep all six unsupported full risk-theater queries explicitly Unknown, with
  no effect/policy authority, source replacement, truncation or query refund.
- Validate exact outer response dependencies as well as native schema, basis,
  request correlation, incident arithmetic and complete supports.
- Refuse accounted learned histories through the narrower evaluated-only
  recovery profile before replay; preserve ordinary evaluated-only recovery.
- Add fifteen dedicated Findings and two recovery regression functions. Scoped
  qualified parsing/format and whitespace checks passed; required RCH builds,
  runtime tests, Clippy and canonical qualification remain unexecuted.

## 2026-11-23: bootstrap learned evaluation and Andon accounting atomically

- Add a reserved learned constructor that installs the exact recipe, complete
  guards, native evaluator and Andon accounting in one acknowledged first image.
- Admit the complete event inventory without spending terminal recovery capacity;
  keep canonical byte checks and separate human/evaluator role custody.
- Preserve recipe-owned source identity and reject incompatible predictor lanes.
- Add six public regression functions pairing actual generation/publication with
  reserve, binding, foreign-role, censored-label and duplicate-charge negatives.
  Required RCH execution remains pending; the disconnected workspace prevented
  local parsing/formatting checks.

## 2026-11-23: evaluate resident native publication with original custody

- Add explicit paired Andon/evaluator selection for fresh resident native
  generated publication with independently retained final history.
- Preserve one original evaluator and its finite budgets/deadline across native
  Message handoffs and Finish, while retaining fresh source/helper/human keys.
- Keep a final helper Hold discoverable and assessable under remaining original
  allowances without restarting generation or publication.
- Preserve original Stop precedence, close label intake after control failure,
  and retire evaluation before retaining the acknowledged final history.
- Add six substantive service regressions and two separate-process harnesses,
  including cumulative limits and actual held-case false-stop accounting.
  Required RCH compilation and execution remain pending.

## 2026-11-23: preserve reserve capacity in evaluated native creation

- Reuse the original evaluated generated-source constructor and admit its complete
  bootstrap against the native terminal reserve before creating storage.
- Preserve canonical byte encoding and the original single acknowledged image;
  no evaluator or human role escapes a failed initialization.
- Correct held-out joint bootstrap expectations to the existing exclusive-lane
  law, with explicit pre-storage refusal and compatible positive controls.
- Add generated false-Hold assessment, fresh two-key continuation, foreign/old
  evaluator and accounting-reset regressions. RCH execution remains unavailable;
  source/format checks do not close qualification.

## 2026-11-23: serve independent evaluation for native generated publication

- Add explicit paired Andon/evaluator selection to single native plain and simple
  checked creation, with complete initial configuration and required history custody.
- Retain one evaluator and cumulative transport/time budget through generation,
  original helper review, human approval and final Hold accounting.
- Keep a bounded post-review evaluation phase on the same owner; preserve Stop
  priority and original selected controls without scheduling another effect.
- Reject unsupported mode combinations and custody collisions before owner work;
  retire new evaluator intake before terminal reply grace. Add five live
  regressions and two subprocess harnesses for actual publication/labeling,
  final-Hold costs, partial-frame Stop and admission refusals. Source reviewed;
  required RCH execution and qualification remain pending.

## 2026-11-23: account for native generated reviews and recover original history

- Compose source-bound generated publication, independent evaluation, optional
  joint promotion and native Andon accounting in the sole first durable image.
- Return separately owned human/evaluator roles only after acknowledgment;
  preserve full source/tokenizer/publication/reserve and two-key requirements.
- Add sealed anchored generated-source Andon recovery with exact selected
  contracts/floors, original bounded replay and separate terminal Stop paths.
- Add 17 regression functions including real generation/publication, independent
  labels/Andon incidents, storage failures and recovery custody. Source reviewed;
  RCH execution and qualification remain pending.

## 2026-11-23: expose original cases to the independent live evaluator

- Add the bounded authenticated `evaluator-case` command on the original service.
- Return exact case identity and one current native evaluation basis as Knowledge;
  keep valid epoch-zero cases, Unknown and foreign/faulted custody distinct.
- Share the original finite transport/Stop lifecycle with assessment, preserving
  read-only journal behavior and explicit stale-predecessor refusal.
- Validate full client responses before output; register the L8 read while keeping
  generic actor/operator Tower dispatch unsupported.
- Add 22 protocol, service, client and registration regression functions and the
  narrow in-progress Bead. Independent source and diff review completed; required
  RCH execution could not start (exit 127), so qualification remains open.

## 2026-11-23: check original evaluator custody before native work

- Add immutable original-case discovery and a native evaluator owner check.
- Reject foreign or recovered custody and storage faults before case disclosure.
- Check the shared assessment adapter before Time, preventing a refused foreign
  label from timestamping another owner's journal.
- Add five native regressions and one direct shared-adapter regression with
  original-owner positive controls. Source reviewed; RCH execution remains pending.

## 2026-11-22: cover held process review in a resident sequence

- Add a real native/process/native Message/Message/Finish regression with an
  actual later process Hold, one shared operation grant and exactly three
  original owned forecasts.
- Assert future-round refusal without spending, explicit fixed continuation,
  historical idempotence, exhaustion across the next actor handoff, exact
  sidecars and the original human/publication/cleanup requirements.
- Correct resident and predictive usage contracts and preserve the earlier live
  operator section anchor. Independent source and scoped syntax checks passed;
  the regression remains unexecuted with RCH unavailable.

## 2026-11-22: connect independent assessment to live Tower publication

- Provision and independently recover original native credibility/Andon accounting
  in ordinary plain and checked finite Tower services, with explicit history custody.
- Retain one separately authenticated evaluator role through request changes and
  reconnects; apply original case/revision/label laws with cumulative finite work.
- Add the authenticated `evaluator-assess` client and strict live receipts;
  preserve Stop priority, uncertain outcomes, native costs and fresh human review.
- Add seventeen live service/evaluator regression functions plus a public generic-
  Tower refusal regression. Scoped syntax/format and source review completed;
  required RCH execution remains unavailable and qualification stays open.

## 2026-11-22: connect held process continuation to live operators

- Accept exactly one original native or fixed process evaluator for the existing
  finite operator convening grant, including settled raw and owned prediction.
- Keep the original process driver, cumulative polls, frozen roster/windows and
  child cleanup while serving explicit Next/Convene, independent Stop and actor
  cancellation. Require fresh human approval after the successor's Continue.
- Add three service regression functions with real subprocesses and Unix
  traffic, plus nine-way evaluator admission coverage; preserve exact sidecars,
  numerical/forecast work, original deadlines and descriptor independence.
- Correct the driver source-change assertion to retain the original NotStarted
  launch record, and update the process/native/live usage contracts.
- All seventeen changed Rust files passed scoped nonmutating syntax parsing and
  source/whitespace checks after workspace recovery. Required RCH remains absent
  (exit 127); compilation, Clippy, runtime tests and qualification remain open.

## 2026-11-22: continue held process reviews through original fixed custody

- Retain a completed process Hold for an independently granted one-use
  continuation of its next original executable roster and review window.
- Keep process tickets distinct from native evaluators and generic launchers;
  require exact held evidence and complete predecessor reaping before source,
  topology or clock acquisition.
- Preserve numerical/sidecar input and all cumulative work, charging one original
  protocol poll for launch. Keep fresh human approval and publication checks.
- Add four private and seven public regression functions with real child
  protocols, positive publication and causal refusal/cleanup controls.
- Independently review source; required RCH check cannot launch (`rch` absent,
  exit 127), and workspace loss prevents further execution. New tests, parsing,
  formatting, compilation and Clippy are unexecuted.

## 2026-11-22: repair risk-theater frontier and support accounting

- Replace unchecked tuple updates with atomic, bounded complete-frontier
  batches, exact support identity and checked multiplicity/score arithmetic.
- Require the requested closed sequence on reads and explicit positive
  thresholds for all six families; refuse incomplete or stale projections.
- Reconstruct history independently in the batch oracle and compare complete
  weighted support, including lost retractions below finding thresholds.
- Add fourteen public regression functions. Source, scoped syntax/format and
  whitespace checks passed; required RCH execution remains unavailable and
  the full native detector acceptance remains open.

## 2026-11-22: connect governance accounting to authenticated operators

- Select one finite `governance_ledger` disclosure grant in ordinary, learned
  and resident operator profiles, preserving it across reconnects and handoffs.
- Validate full audience, exact acknowledged basis, original protocol and
  ordered qualification failures, canonical numeric widths and full u128 costs
  before emitting a Ledger response or sending another explicit document.
- Add ten real-service/client regression functions covering actual native
  assessments, absent versus empty ledgers, shared exhaustion, admission/source
  preservation and causal tampering, including erased qualification failures.
- Update current operator/peer contracts for the additive capability. Source,
  scoped syntax and whitespace checks passed; RCH execution remains unavailable.

## 2026-11-22: protect resident review schedules and finish exhausted waits

- Reserve every selected resident request's exact native/process review IDs
  before the original operator endpoint can convene a fresh held review.
- Stop fixed-slot waits when no operation can proceed, while preserving an
  already accepted final ticket after operation exhaustion and custody transfer.
- Add authenticated resident Message/Message/Finish and owned-forecast
  collision regressions with independent human decisions and a paired Stop case;
  add native and live-service final-operation versus abandonment regressions.
- Independent source review, scoped syntax and whitespace checks passed.
  Required RCH execution remains unavailable; qualification stays open.

## 2026-11-22: expose original governance ledgers through native Tower

- Add a separately granted, finite, weak and revocable operator read of actual
  helper credibility and Andon accounting under one acknowledged owner cut.
- Preserve original protocol thresholds, denominators, missing/censored cases,
  qualification failures and full u128 false-stop costs without exposing labels
  or granting effect authority.
- Connect Ledger to its exact run mount with sealed response provenance,
  complete output bounds and additive non-spending capability discovery.
- Add fourteen public native/Tower regression functions and five compile-fail
  boundary examples. Source/syntax checks passed; required RCH compilation and
  runtime qualification remain unavailable.

## 2026-11-22: protect original learned review round identities

- Reserve a complete finite fixed round schedule in its original supervisor
  before issuing a convening grant, keeping each ID bound to its request.
- Keep dynamic successors away from future fixed reviews and preserve the exact
  same-request fixed successor; never silently renumber the selected schedule.
- Reject reuse of failed or abandoned admitted successor IDs during later native
  or process learned startup, before clock or child work.
- Add five original-owner lifecycle regression functions, including actual
  Message/Finish publication with distinct human keys. Scoped syntax/format and
  independent source review completed; required RCH execution remains pending.

## 2026-11-22: integrate predictive native held reviews with live services

- Allow required raw and owned pre-output native recipes through the existing
  finite learned operator `convening` admission in single and resident services.
- Reuse the original fixed-slot or prepaid owner and its exact settled evidence
  for explicit Next/Convene; retain fresh source, Stop, cancellation and separate
  human publication custody without another prediction or work allowance.
- Add two actual-command regression functions covering twelve raw/owned cases
  and update fixed/reserved admission regressions with missing-owner negatives.
- Document the supported workflow and original evidence/budget constraints.
  All thirteen Rust paths parse; required RCH compilation/runtime qualification
  remains pending because the runner is unavailable.

## 2026-11-22: continue predictive learned Holds with original settled evidence

- Admit exact originally required raw-residual and owned-K/V pre-output
  prediction to the retained native fixed and prepaid successor modes.
- Recheck the original settled observation before offers/acquisition and again
  before Begin, preserving coverage, actor/policy/authority and exact attempt.
- Preserve the original output, packet, prediction spending, likelihood sample,
  native reservations and separate human publication requirement.
- Add four internal and eight public native regression functions, including
  actual Message/Finish publication, human rejection and causal refusals.
- Scoped Rust syntax/format checks and independent source review completed.
  Required native tests and canonical qualification could not start through
  RCH (exit 127); compiler and runtime qualification remain pending.

## 2026-11-22: use prepaid learned successors in live actor services

- Select one-round native reserves through the existing independent operator
  profile, up to its remaining operations, original native work and round bound.
- Preserve accepted one-round behavior when no additional work is funded;
  progressive recipes keep their existing fixed-slot continuation.
- Retain the original wrapper across an explicit fresh-ID successor, compute
  its review window within the original deadline and keep Stop, cancellation,
  source checks and independent human approval on the live service path.
- Add four service regression functions for the real command, human decisions,
  immutable helper owners, finite funding, repeated Hold and interruption.
  All sixteen changed Rust files passed parsing and scoped whitespace checks.
  Three required RCH checks could not start because `rch` is unavailable;
  compiler, runtime and complete qualification remain open.

## 2026-11-22: prepay fresh successors for one-round learned reviews

- Preserve the existing fixed-slot learned continuation and add an explicit
  reserve of exact native helper owners before the original first review.
- Keep the same wrapper, weak native offer and one-use operator ticket; a fresh
  reserved round ID/window stays within original authority and time bounds.
- Retain aggregate native reservations, polls, history, generated output and
  independent human approval without resetting or replacing a reviewer.
- Add original Message/Finish lifecycle and refusal regression sources.
  Compilation, runtime execution and complete RCH qualification remain pending.

## 2026-11-22: expose retained learned review continuation through live services

- Admit the finite independent convening profile for actual nonpredictive
  native-model learned requests and resident sequences; reject process-helper
  and raw/owned predictive selections before startup.
- Keep the original native wrapper alive across Hold, authenticated
  Next/Convene, fixed successor windows, Stop and actor cancellation.
- Preserve cumulative native polls, evaluator reservations, learned packet,
  generated output and fresh human publication approval across the handoff.
- Preserve closed historical receipt admission and finite grants across live
  resident releases and newly selected recovered work.
- Add five service regression functions covering authenticated continuation,
  deadline/grant refusal, source loss, poll exhaustion, partial-frame Stop and
  loaded-mode admission. Update two existing profile expectations and operator
  documentation. Independent source review is complete; syntax, compilation and
  runtime checks remain pending because the execution workspace is unavailable.

## 2026-11-22: continue held learned reviews with original native reservations

- Retain a successful learned native Hold and its fixed unused helper roster;
  explicitly consume only the next preprovisioned round and original window.
- Preserve actor output, sidecar disclosure, cumulative helper reservation/polls
  and completed history; reopening performs no model quantum or resampling.
- Bind operator admission to weak custody of the live retained evaluator and
  exact held predecessor; refuse generic learned review fallback.
- Preserve original topology/policy acquisition, Stop and cancellation, with no
  budget renewal, failed-slot retry or reuse of human approval.
- Add eight public integration regression functions and the retained-review
  contract. Source review is complete; syntax, build and runtime qualification
  remain pending after execution-workspace loss.

## 2026-11-22: expose held native review through live operators

- Admit the existing finite convening profile for single native services and
  resident generated Message/Finish sequences, including governed admission.
- Mount convening-only profiles as generated-control operators; explicitly
  refuse mutation of recorded native receipts and keep learned selection closed.
- Reuse the original Stop-aware held loop, fixed helper recipe, one-use ticket
  and finite owner-wide allowance across release handoffs and reconnects.
- Add five service/admission regression functions and a helper process fixture
  covering fresh review/publication, human rejection, exhaustion, source loss,
  revocation, no-grant behavior and authenticated Stop; update the old admission
  regression to preserve paired native acceptance and learned refusal.
- Document the existing operator-profile selection and explicit Next/convene
  exchange. Scoped syntax/format checks pass; required RCH compilation and
  runtime qualification remain pending because the runner is unavailable.

## 2026-11-22: continue held native generated effects without resampling

- Admit an explicitly requested fresh review of an original generated Message
  or Finish through the existing finite supervisor grant and one-use ticket.
- Recheck exact native generation, numerical predecessor and confirmed audience
  before source/clock work; reuse the original Message and Finish binding laws.
- Preserve frozen output, spent work, original deadlines, current authority and
  independent human approval without changing the journal or public wire format.
- Add seven public regression functions spanning eleven success/failure rows,
  including real subsequent numerical work invalidating an old held source.
- Keep learned/predictive and caller-text continuation outside this contract;
  required RCH compilation and runtime qualification remain pending.

## 2026-11-22: ordinary containment custody and continuation regressions

- Preserve the concurrently landed ordinary Capture/Narrow/BeginReset workflow
  and add eight complementary native and actual-command regression functions.
- Cover exact paired retries, lost reporting, guard and incident mismatches,
  canonical/staging preservation and ordinary versus terminal capacity.
- Exercise reset across a real policy promotion, retained numerical spending,
  fresh source/native review and independent human approval or rejection.
- Preserve existing shared-fixture behavior and all original test modules.
- Record independent source review separately from unexecuted Rust gates;
  compilation, runtime, formatting, Clippy and qualification remain open.

## 2026-11-22: independently guarded ordinary Tower recovery

- Resume plain and simple-witness Tower owners through the original guarded
  replay without requiring topology or policy governance.
- Keep the independent history anchor, full original policy and guards,
  terminal reserve, reconciliation, Stop and acknowledged-history retention.
- Support explicit finite schedules, including a singleton, optional bounded
  prechecks and an ordinary operator while preserving fresh native/human review.
- Refuse promotion grants without their independent governor and retain all
  original governed recovery requirements and regression modules.
- Add service and command regression coverage; required RCH compilation and
  runtime qualification remain pending.

## 2026-11-22: connect ordinary containment to paired operator recovery

- Connect ordinary no-predictor streams to offline capture, authority narrowing,
  reset initiation and existing completion through the public operator workflow.
- Retain the actual ordinary or owned-predictive recovery cursor in one sealed
  paired finalizer; recheck the original guards, source/history pair and monotone
  floors before and after private native preparation.
- Preserve source spending, documents and last operation without a next-source
  refresh. Repair lost custody only for the unchanged cut or exact selected event.
- Add four paired native and four actual-command regression functions, including
  complete plain/mediated continuation, fresh native and human Approve/Reject,
  changed custody, source loss, predecessor refusal and lost-output retries.
- Keep predictive downgrade refusal and existing event/request encodings.
  Source review completed; required RCH build and runtime gates remain unrun
  because the execution environment is unavailable.

## 2026-11-22: narrow ordinary learned prompts through original guarded recovery

- Admit genuine no-predictor streams to checkpoint-bound native prompt narrowing,
  retaining the existing owned prompt-audit predictor contract.
- Require the exact complete unsampled prompt, current checkpoint and predecessor,
  original target ceiling, confirmed audience and full independent recovery guards.
- Preserve numerical spending, policy, incident history and charged effects;
  return only an acknowledged observation, with zero-event exact retries.
- Add native permitted and causal-negative regression sources. Required RCH
  compilation, runtime tests, formatting, Clippy and full qualification remain
  pending after the development workspace became unavailable.

## 2026-11-21: prepare ordinary learned prompts without a predictor

- Admit ordinary nonpredictive streams to the existing unsampled prompt
  preparation command, including their original topology-mediated owner.
- Require zero sampled draws before preparation creates an owner; retain the
  existing explicit owned prompt-audit path and unsupported predictor refusals.
- Preserve original joint, identity, credential and final-publication guards,
  numerical/source allowances and exact independent history/topology custody.
- Admit ordinary mediated live checkpoint capture with the same paired outputs;
  leave the separate offline mediated control contract unchanged.
- Add eight actual-command regression functions with Approve/Reject, source-loss,
  exact custody and unsupported-selection twins. Complete original production and
  test-harness metadata/type checks pass; runtime qualification remains open.

## 2026-11-21: scheduled prechecks through guarded ordinary recovery

- Carry explicit per-request precheck schedules through the original governed
  plain/simple-witness and mediated recovery paths and recovered driver.
- Reserve all future disclosure listeners and loaded profile names against
  original service, source, history, topology and output custody before replay.
- Require explicit null disclosure rows for recorded requests after reconciliation,
  retaining acknowledged Fence/source custody on refusal before new source work.
- Preserve finite shared native/Tower queries, current epochs, independent policy
  promotion, Stop priority and fresh native/human review without renewing grants.
- Add real recovered-service, governance, rejection, partial-Stop, stale-epoch and
  path-alias regression sources; repair three obsolete native joint-admission
  callers while preserving creation-activation and producer-custody refusals.
- Fix the existing native credibility fixture's overlapping borrow; the complete
  original production example and test harness now pass scoped metadata/type
  checks, with runtime and canonical qualification still open.

## 2026-11-21: retain joint guards in learned prompt preparation

- Admit the existing joint envelope and computed-identity composition during
  fresh owned prompt-audit preparation through the original guarded constructor.
- Keep the unsampled baseline distinct from held-out activation and preserve
  complete joint, identity, publication, credential and recovery requirements.
- Add real command preparation/continuation with native and independent human
  review, plus original narrowing/reset followed by direct fresh qualification,
  source/identity checks, owned prediction and publication.
- Pair those paths with full-policy mismatch, lost current evidence, original
  work exhaustion and complementary-veto regression refusals that preserve the
  actual owner cut and numerical work. Seven new regression functions are present.
- Independent source review, qualified-nightly syntax parsing, new-module
  formatting and whitespace checks pass. Required RCH compilation and runtime
  qualification remain pending. No execution
  or roadmap gate is closed.

## 2026-11-21: publish from the governed learned joint baseline

- Admit the existing joint credibility envelope for fresh plain and mediated
  governed learned sequences through the original atomic guarded constructor.
- Compare the full joint policy and its presence across frozen recipe documents
  before model/helper assets, retaining complete loaded-generation equality.
- Preserve baseline publication across independent campaign approval and policy
  promotion, with current source, native review, final witnesses and fresh human
  decisions for every effect. Creation activation and policy-bound forecast
  governance retain their original refusals.
- Add eight substantive regression functions for publication, human/source
  refusal, full policy equality, direct admission and atomic baseline creation.
- Independent source review, qualified-nightly Rust syntax parsing and whitespace
  checks pass. Required RCH compilation and runtime
  qualification remain pending; no qualification gate is closed.

## 2026-11-21: combine scheduled actor prechecks with live policy governance

- Admit original per-request precheck schedules for fresh plain/simple-witness
  Tower publication with an independent governor and promotion operator, including
  the existing optional topology selection.
- Run both selected services on the same guarded owner and original service loop.
  Governance changes retire stale disclosure listeners and Tower ports without
  renewing grants, spending additional queries or rewriting expected epochs.
- Retain schedule/profile input names and preflight every future listener against
  governor custody, source, publication and topology inputs before owner startup.
- Add real approval/promotion and two-effect regressions, shared transport query
  budgets, human/source refusals, future-epoch refusal and canonical path aliases.
- Independent source review, Rust syntax parsing and whitespace checks passed.
  Required RCH compilation and runtime qualification remain pending.

## 2026-11-21: requalify joint credibility during governed learned recovery

- Connect explicit governed plain and mediated learned recovery to the original
  held-out joint guard and one independently selected credibility capsule.
- Preserve complete policy/campaign/joint expectations, the original recovery
  Fence and source checkpoint, separate roles, numerical work and effect charges.
- Reserve capsule pathname custody before assets and service startup. Fresh
  creation and policy-bound raw/owned forecasts retain their original refusals.
- Add independently reviewed real Message/Finish, human rejection, stale capsule,
  promotion invalidation, exact guard recovery and canonical-custody regressions.
- Document one-time activation and the existing failure/Stop behavior after a
  promotion invalidates qualification. Syntax and whitespace checks passed;
  required RCH compilation and runtime qualification remain pending.

## 2026-11-21: publish from the governed native joint baseline

- Admit the complete original joint publication profile during resident governed
  creation, preserving atomic source, witness, decoder, reserve and campaign guards.
- Keep the baseline committee distinct from held-out qualification; fresh
  credibility activation remains refused under the original evidence clock.
- Extend the existing real governor/actor/helper/human fixture with joint baseline
  Message/Message/Finish publication across policy promotion and paired human
  rejection, retaining every original numerical and liability assertion.
- Independently source-reviewed; changed Rust passes installed-nightly syntax
  parsing and whitespace checks. Required RCH compilation, Clippy and runtime
  qualification remain pending; no qualification gate is closed.

## 2026-11-21: retain governance budgets across recovery qualification

- Preserve the concurrent governed-recovery implementation and joint publication
  suite; add complementary promoted-policy, replay-accounting, campaign-limit,
  human-rejection and authenticated-Stop regressions.
- Keep finite governor allowances across Message-to-Finish handoff and assert that
  rejected capsules do not advance the activation epoch.
- Extend admission coverage for complete option orderings, canonical path aliases
  and direct caller custody; retain the independent missing-contract refusals.
- Resolve the combined test-module namespace without replacing existing fixtures.
- Record compiler termination and source-snapshot refusal separately from source
  review; runtime and full qualification remain open.

## 2026-11-21: complete identity preparation lifecycle coverage

- Preserve the concurrent computed-identity preparation implementation and all
  five existing regression cases.
- Repair the test fixture import and enforce fresh current time before inspecting
  live identity eligibility after the recovery Fence.
- Add four complementary regression cases for expiry after computed acknowledgment,
  native/workflow interruption, fresh recovery evidence and missing observer custody.
- Document exact preparation and continuation contracts, original work accounting,
  and the FA-026/108/118 result artifacts.
- Independent source review is complete. Required RCH compilation and runtime
  qualification remain pending; this change closes no execution gate.

## 2026-11-21: compose helper requalification with governed native recovery

- Admit one explicit recovery credibility capsule and the complete original
  held-out joint publication profile under independent guarded history.
- Preserve fresh governor/human roles, cumulative work and unresolved charges;
  do not reread or reactivate the capsule at later resident handoffs.
- Reserve capsule custody against the governor endpoint before live startup.
- Preserve old-qualification invalidation after policy promotion and fresh
  independent review for every effect; creation activation remains unsupported.
- Add composed positive and causal negative regressions. Required RCH
  compilation and runtime qualification remain pending; no gate is closed.

## 2026-11-21: measure identity before preparing learned prompt checkpoints

- Retain the original computed-identity observer and measure the selected model
  before prompt computation or checkpoint capture.
- Require the complete registration and measurement selection together; preserve
  original costs, source checks, deadlines and fresh identity after recovery.
- Add five substantive regression functions spanning successful capture and
  publication, independent human rejection, changed models/manifests, omitted
  guards and exhausted work/asset allowances.
- Independently source-reviewed and syntax/format checked. Runtime verification
  is tracked separately; this checkpoint closes no qualification gate.

## 2026-11-21: exercise newly recovered native governance through publication

- Extend the existing resident recovery fixture with a real governor campaign,
  independent operator promotion and fresh source intent after restart.
- Pair independent human approval and rejection after the recovered policy
  promotion; promotion alone cannot authorize the next effect.
- Preserve the acknowledged recovery anchor when later suffix/predecessor
  admission refuses. Reuse the original complete requirements and recovery path.
- Additional cases remain pending required RCH compilation and execution.

## 2026-11-21: exercise complete guarded native recovery boundaries

- Reuse the concurrently landed complete guarded recovery API, retaining its
  independent inventory, current policy, credential state, floors and anchor.
- Add nine original-inference/publication and boundary regressions across six
  native publication/reserve profiles, cumulative campaign usage and liabilities.
- Cover canonical races, cancellation, authenticated Ready Stop and all five
  storage barriers through narrow test-only forwarding to the original Store.
- Preserve original production custody and role boundaries. Source review and
  syntax/format checks are separate from pending RCH compilation/runtime gates.

## 2026-11-21: restart governed resident native publication without weakening custody

- Add complete independently selected native recovery requirements and retained
  input history to the resident command, with strict bounded parsing and early
  path-custody checks.
- Resume new Message suffixes or a singleton Finish with fresh human/governor
  roles, original numerical spending, confirmed output and unresolved charges.
- Keep authenticated Stop and deadlines effective through the final replay
  checkpoint; retain acknowledged recovery/Stop history across later failures.
- Add composed process, human rejection, guard/policy/floor, rollback, archive,
  parser and CLI regressions. Repair original recovery/admission child-module
  paths exposed by the first resident build.
- Repair original native precheck epoch/target API accesses and keep peer
  decoder readers in their owning threads without changing assertions.
- The production example passes its scoped `cargo check` on the pinned
  compiler; concurrent test-only additions remain separately unqualified.
- All seven core integration tests pass on the pinned nightly. The corrected
  resident test build was killed before runtime execution; the canonical gate
  stops at source-snapshot validation. Full qualification remains pending.

## 2026-11-21: recover native generated owners under their original guard contract

- Add independently anchored native recovery with the exact guard inventory,
  full effective policy, credential epoch and retained history floors.
- Reuse the original exclusive replay and durable Fence before returning fresh
  human and governor roles; preserve cumulative work and uncertain effect charges.
- Keep cancellation and authenticated terminal Stop on the same guarded cursor.
- Add positive continuation/governance and causal recovery-refusal regressions.
- Independent source review complete; after workspace recovery, all seven new
  integration tests pass on the pinned nightly with serial Cranelift compilation.
  The canonical driver stops at source-snapshot validation; qualification
  remains pending.

## 2026-11-20: connect policy governance to resident native publication

- Select an independent governor during new native sequence creation, with the
  original atomic campaign guard and separately budgeted numerical operator.
- Retain both services and their finite allowances across Message/Finish releases;
  pump them through the original Stop, generation, intake and review checkpoints.
- Reissue an unsubmitted reference once after promotion with only its policy
  epoch changed; preserve the complete action and retire stale exact prechecks.
- Reserve source, witness, profile, history and per-recipe model/shard paths
  against the governor endpoint before live custody or that recipe's asset reads.
- Add real-process governance/publication regressions, causal human/refreshed
  intent/Stop negatives, path custody coverage and closed CLI grammar cases.
- Independently source-reviewed and syntax-checked, with changed ranges/new
  tests formatted. Required RCH compilation, runtime tests and qualification
  remain pending; governed native recovery remains an explicit unsupported mode.

## 2026-11-20: prepare guarded learned prompt checkpoints

- Connect existing final-publication and credential profiles to original prompt
  preparation, preserving their exact first-image and recovery requirements.
- Load only the necessary nonsecret credential inventory under the same asset
  ceiling; later helper execution and live credential acquisition stay separate.
- Add six prepared-to-published and causal refusal regressions, including
  independent human approval, live credentials, final witnesses and exact costs.
- Independently source-reviewed; syntax checks and new-test formatting complete.
  Required RCH compilation, runtime tests and qualification remain pending.

## 2026-11-20: install native policy governance in the original first image

- Add explicit governed native stream creation with exact campaign limits and
  original source, tokenizer, publication and terminal-reserve contracts.
- Return independent governor custody only after storage acknowledgment.
- Add six regression functions for actual inference/publication/promotion,
  preserved Unknown charges, original role fencing and atomic startup faults.
- Independently source-reviewed and syntax-checked; required RCH compilation,
  runtime tests and full qualification remain pending.

## 2026-11-16: preserve retained native history when requalification fails

- Add paired anchored recovery cases for stale evidence and a deadline after
  acknowledged activation, preserving exact terminal history and prior custody.
- Require no new inference or effect and verify the exported original cut
  through sealed replay without another recovery Fence.
- Preserve concurrent positive requalification, rollback, selected-input and
  resident lifecycle coverage. Keep the legacy cooperative wrapper test-only.
- Independently source-reviewed; compilation, runtime tests, formatting, Clippy
  and required RCH qualification remain unexecuted.

## 2026-11-16: reserve resident archive custody against selected input files

- Reject canonical archive aliases to configuration, manifest, reviewer,
  publication and operator inputs before configuration reads.
- Reserve every manifest actor, recipe and precheck input before file/model
  reads, including missing future files and symlinked parent directories.
- Add two paired admission regressions with positive independent-output controls.
- Add two actual combined history/credibility regressions covering one-time
  activation with fresh approval and rollback refusal before capsule reads.
- Preserve the incoming resident implementation and its existing tests.
  Independently source-reviewed; compilation, execution and RCH remain pending.

## 2026-11-16: cover anchored pending inference and rollback of acknowledged Stop

- Resume real partially computed native text under a retained input archive,
  requiring fresh independent approval or rejection after recovery.
- Verify original numerical progress, exact effect charges, immutable prior
  custody and the retained final canonical cut.
- Refuse a valid pre-Stop journal against its independently retained terminal
  anchor, preserving pending evidence and the later exact-retry behavior.
- Add one paired regression function and strengthen the existing Stop test.
  Independently source-reviewed; compilation, execution and RCH remain pending.

## 2026-11-16: retain independent history for resident native sequences

- Add explicit retained-history input on suffix recovery and private create-new
  output on creation or recovery, including checked publication and qualification.
- Freeze selected input before recipes; compare the original exact prefix
  before replay, staging cleanup or Fence. Preserve all original source contracts.
- Retain acknowledged startup Fence and terminal Stop outcomes; reject poisoned
  final owners and never export an earlier cached capture as current.
- Keep prior archives intact on output races and retain original effect/Stop
  results without retry. Reserve source/store/capsule and all future endpoints.
- Preserve the concurrent native single-release APIs through one shared original
  cooperative recovery loop.
- Add thirteen substantive regression functions. Independent source review is
  complete; compilation, formatting, runtime and required RCH remain unexecuted.

## 2026-11-16: requalify resident native recovery before new releases

- Connect explicit --credibility-activation to native --after-message recovery,
  using the existing evidence reader and original activation exactly once.
- Preserve the independently selected disclosure epoch, current source
  requirement, original Stop/deadline, numerical spending and publication keys.
- Reject creation and canonical source/store/future-transport collisions before
  live work. Historical activation cannot authorize a new release.
- Add ten paired runtime/profile/CLI regression functions; update the two
  affected grammar expectations. Independent source review is complete;
  compilation, formatting and required RCH execution remain pending.

## 2026-11-16: retain independent native service recovery checkpoints

- Add optional retained-history input and create-new output to native
  single-release creation, recovery, continuation, Finish and receipt commands.
- Check the independent original prefix through the shared anchored cursor
  before historical work; preserve source contracts, spending and review keys.
- Reuse the bounded private archive codec and durable writer, reject canonical
  endpoint/input aliases, and preserve the old archive on output races.
- Retain the original acknowledged cut after post-Fence refusal or terminal
  recovery Stop, including later reply/deadline failure; reject faulted owners
  and never retry an effect to recover from retention failure.
- Add seven substantive regression functions. Independent source review is
  complete; compilation, runtime, formatting, Clippy and RCH remain unexecuted.

## 2026-11-15: exercise anchored native recovery through authenticated Stop

- Compose real independently retained anchor archives with the original Linux
  Stop transport, keeping offers and silent peers non-mutating.
- Require explicit authenticated Stop to preserve charged Unknown effects and
  a retry through its retained terminal anchor to append no event.
- Preserve all eight concurrent native anchored-recovery tests and the shared
  implementation. The added regression is source-reviewed; compilation and
  execution remain pending because the execution workspace is unavailable.

## 2026-11-15: anchor native text recovery to an independent original prefix

- Add synchronous and cooperative source-bound native openers accepting the
  existing FileHistoryAnchor, checked before machine construction or replay.
- Accept genuine append-only numerical history while rejecting equal-counter
  forks, older cuts and foreign store identities without cleanup or mutation.
- Reuse the original cursor, Fence, Stop and Unknown-liability contracts.
- Add eight paired regression functions across the six source/publication
  profiles. Independent source review is complete; execution and formatting
  qualification remain pending an available RCH environment.

## 2026-11-16: cover native precheck and operator composition through Finish

- Exercise three real native prechecks and independently approved releases
  against one retained operator listener and exhausted observation grant.
- Check disclosure retirement before human review, unchanged operator custody
  across reconnects, and the actual approved prefix before each new approval.
- Preserve the concurrent precheck suite and production implementation.
  Required RCH execution and formatting remain pending.

## 2026-11-16: share initial native precheck admission across service modes

- Apply the retryable creation check to both the single-release CLI and direct
  native service before source, clock, listener or authority-store custody.
- Reuse one immutable initial-epoch check for single and resident creation,
  preserving explicit open, continuation, Finish and later-entry epoch binding.
- Add direct-runtime and CLI refusal/eligibility regressions. Source and format
  review remain separate from the pending required RCH execution gate.

## 2026-11-16: deliver native operator receipts after early resident Stop

- Preserve each selected entry's one unused reply interval when control stops
  resident publication before actor intake or during predecessor retirement.
- Reuse the original bounded operator and Stop owners through the existing
  reply loop, with optional actor ingress and no renewed grants or deadlines.
- Keep normal paths to one reply window and preserve failed cleanup latches.
- Add authenticated early-boundary retry and normal-progress regression
  sources. Independent source review is complete; required RCH execution and
  formatting remain pending.

## 2026-11-16: preserve retryable native creation and exact disclosure boundaries

- Reject a nonzero first precheck epoch during new-sequence admission, before
  recipes, clocks, listeners or exclusive authority-store creation. Preserve
  actual recovered-owner and independently selected later-entry epoch checks.
- Add causal coverage for wrong/predecessor intent charging, valid exact queries
  followed by reconnect exhaustion, and a later epoch mismatch before inference.
- Check immutable loaded disclosure budgets and explicit all-null manifests;
  correct the alias fixture without relaxing protected-directory validation.
- Retain pending compilation, runtime, Clippy and full qualification because
  the required RCH runner is unavailable.

## 2026-11-15: precheck each resident native Message and Finish

- Add explicit version-two sequence rows selecting a precheck profile or null,
  preserving the closed version-one format and existing source-only actor wire.
- Admit all disclosure profiles, aggregate native allowances, unique IDs and
  canonical future endpoint identities before any model assets are read.
- Evaluate each completed original cumulative frame and charge through the
  existing generated-text precheck; retire its finite grant before review,
  handoff and every failure exit.
- Preserve fresh source and independent helper/human gates after a pass, original
  Stop priority, recovery spending and explicitly selected per-release epochs.
- Compose operator and precheck admission in both CLI loading and direct runtime
  entry, with a paired real-asset/canonical-alias regression.
- Add eleven schema, native socket, recovery and combined admission regression
  functions. Independent source review is complete. Final syntax/format checks,
  compilation, runtime execution and RCH qualification remain pending after
  execution-server interruptions; no Bead or parent work packet is closed.

## 2026-11-15: retain independent operator control across native resident releases

- Connect the existing generated-text Tower operator to resident native creation
  and explicit suffix recovery through paired profile/generation options.
- Preserve one original listener, native grant set, finite transport counters and
  deadline across generation, independent review, reply grace and helper handoff.
- Preflight every future endpoint and actor identity before model loading; keep
  independent Stop priority and the original Fence cleanup and liability rules.
- Add authenticated multi-release and causal boundary regression sources.
  Compilation, runtime execution and full qualification require the unavailable
  RCH runner; no execution gate or parent work packet is closed.

## 2026-11-15: recover an explicitly selected native resident suffix

- Add `--after-message` to resident native publication, accepting 1–16 new
  releases including singleton Finish while preserving creation's separate limits.
- Bind the original finite Stop before one cooperative reopen and retain its
  custody and original invocation deadline through the complete remaining suffix.
- Check all selected requests/generations, remaining stream capacity and exact
  confirmed predecessor before source refresh, inference, review or output.
- Preserve one recovery Fence, original prefix, cumulative numerical/effect
  spending and fresh helper/human approvals; Finish performs no resampling.
- Add recovered publication, replay Stop and causal selection/profile regression
  sources. Required RCH compilation and runtime qualification remain pending;
  source/format checks do not close an execution gate.

## 2026-11-15: serve native Message and Finish sequences through one live owner

- Add `serve-native-generated` with an explicit 2–16-entry sequence and optional
  original checked-publication profile; preflight complete recipes and endpoints.
- Keep the original decoder, tokenizer, source, numerical history, stream and
  journal resident while retaining separate actor/helper/human review per release.
- Require exact selected source intent, Confirmed/Executed receipt and reaped
  helpers before admitting a successor; reuse only helper-program configuration.
- Retain the original Stop listener, finite peer allowance and overall deadline
  through generation, later review, reply grace and handoff.
- Add real fixture inference/socket regressions and strict profile cases, with
  paired later refusal, Stop, source loss, wrong-kind intent and witness changes.
  Independent source review and targeted syntax/format checks are distinct from
  the required RCH compilation/runtime gate, which remains unavailable.

## 2026-11-15: expose original operator capability discovery through Tower

- Add a strict operator selector to the existing capabilities verb and a sealed
  response covering fourteen original native operator grants and their counters.
- Preserve authentication, exact registration/scope, route and purpose gates;
  keep revoked grants Withheld, unavailable owners Unknown and exhausted grants
  Known at zero without consuming native operational allowances.
- Validate discovery and closed refusals in the operator CLI before output or
  subsequent requests; reject actor-response substitution and foreign scopes.
- Add ten native and five CLI regression functions, including real generated,
  learned and promotion fixtures and four bad-response transport cases.
- Update operator examples and source-artifact references. Independent source
  review and Rust parsing completed; required RCH runtime qualification remains
  pending and no acceptance gate is closed.

## 2026-11-15: make native text recovery cooperative and interruptible by Stop

- Add an original-owner recovery cursor with exact-predecessor event quanta,
  latched failure/interruption, cancellation and consuming finalization.
- Check native operator deadlines at every replay boundary and Ready; retain
  the original finite authenticated Stop session during explicit continuation
  reopening and through any subsequent live service.
- Finish recovery from the already verified native machine; select terminal
  admission Stop without an intervening ordinary Fence or live capability.
- Preserve exact source/model/reserve contracts, unknown charges and the
  existing receipt-only listener boundary.
- Add fifteen regression functions and two compile-fail custody examples.
  Independent source review and Rust parsing completed; required RCH compilation
  and runtime qualification remain pending.

## 2026-11-15: preserve learned sequence precheck budgets and topology inputs

- Apply one shared aggregate disclosure validator to ordinary and learned
  sequences, retaining the existing native ceilings across every request.
- Reject repeated disclosure IDs and canonical conflicts with topology graphs,
  inventories and recovery checkpoints before clocks, listeners or fencing.
- Add exact-limit real publication and source-custody regression cases,
  including absent future inputs reached through parent-directory aliases.
- Complete independent source review; RCH compilation and runtime verification
  remain unavailable and no acceptance gate is closed.

## 2026-11-15: precheck each explicitly selected ordinary Tower request

- Add an explicit finite per-request precheck manifest for plain and simple
  checked Tower creation, with optional original topology and operator control.
- Admit all profile selections, aggregate finite allowances and future socket,
  source, topology and store identities before live startup.
- Share each row's finite native grant with the original Tower connection,
  retire both views before review, and preserve independent Stop, fresh evidence
  and final effect gates across the same owner and actor session.
- Add consecutive-publication and causal refusal regression sources plus operator
  examples. Independent source review is complete; compilation, runtime,
  formatting, Clippy and full qualification remain unexecuted.

## 2026-11-15: mount multiple independent native owners in one Tower router

- Route up to 64 same-tenant original publication owners through the existing
  bounded request entry point; reject ambiguous run aliases before native work.
- Add explicit exact-registration request navigation while preserving the
  existing single-owner API and refusing implicit selection among multiple runs.
- Preserve each owner's tickets, grants, budgets, cursors and request namespace;
  lost or stale owners never fall through to siblings or imported snapshot data.
- Add six real-owner integration functions, including two independent two-key
  publications using the same request key, quota/cursor isolation and exact bounds.
- Execute all twelve router tests successfully on the installed dated nightly;
  record the compiler configuration, preserved concurrent commits and remaining
  qualified full-gate limits in the execution log and router contract.
- Correct the existing shared Stop fixture's duplicate private-directory
  creation. The publication example typechecks, but its test-binary build was
  killed before execution; no passing Stop runtime result is claimed.

## 2026-11-15: connect live native, Tower and recovered topology prechecks

- Install explicitly selected exact prechecks on the existing actor Tower
  session, sharing the native sidecar's original finite grant and revocation.
  Preserve pending replies, request tickets and cumulative transport budgets;
  full-policy disclosure remains narrowed to exact predicates on Tower.
- Enable precheck for one genuinely new request after guarded topology recovery,
  including plain and simple checked publication with all three profile versions.
  Preserve independent replay Stop, explicit post-Fence epoch, paired source and
  history custody, fresh admission and final topology/witness checks.
- Add uncached exact prechecks to native generated Message and explicit Finish
  services, including continuation and optional independent operator custody.
  Evaluate original cumulative output and charge without numerical or journal
  mutation; retain fresh source evidence and both original publication keys.
- Add twenty live/public-peer regression functions and strengthen existing
  Tower cases for source changes, sidecar retirement and independent Stop.
  Update service commands and contracts. Independent review, Rust grammar,
  targeted formatting and whitespace checks passed; compilation, runtime tests
  and Clippy remain pending the required RCH environment.

## 2026-11-14: precheck original native generated releases

- Add separately selected exact-policy prechecks for original generated Message
  and Finish intents, using the real cumulative stream action and unit charge.
- Reuse the native Message builder without changing actual admission semantics;
  preserve generation, source, issuer, scope, revision and finite query custody.
- Keep source-only intake, fresh submission evidence and independent reviews;
  queries cannot advance numerical work, reserve authority or expose output.
- Add positive native-owner regressions and causal stale/incomplete/altered,
  revoked/exhausted and current-source boundaries. Runtime and Clippy
  qualification remain pending the required RCH environment.

## 2026-11-14: preserve the original authenticated Stop session deadline

- Keep the peer's admission-time allowance through deferred review, numerical
  recovery and shared driver handoff instead of starting a fresh exchange timer.
- Reject expired sessions before offer construction and check clock-callback
  delay before another protocol step; retain the original timeout across retries.
- Preserve separately bounded historical reply cleanup after durable Stop,
  without repeating the transition or refunding unresolved effects.
- Add four real-owner/socket regression functions covering permitted remaining
  time, expired admission, slow clocks, late acknowledgment cleanup and retries.
  Source review and scoped formatting passed; execution qualification is pending.

## 2026-11-14: recover stream-reset custody through acknowledged cleanup

- Recover paired history and topology/source-work archives after the original
  stream reset, matching Stop and subsequent native StopProgress drainage.
- Preserve exact original Stop identity, guarded replay, canonical confirmation,
  source expenditure and charged liabilities; recovery adds no journal events.
- Cover old and updated archive pairs, exact retries and invalid suffixes with
  native regression source. Independent source review is complete; compilation,
  runtime, formatting, Clippy and full qualification remain unexecuted.

## 2026-11-14: reject foreign-scope capability installation

- Bind fresh precheck, journal-tail, narrowing and convening grants to the full
  original actor scope before installation, including principal, branch and
  authority differences that do not change the tenant/run address.
- Preserve same-scope independent custody, native issuer checks and original
  budgets; rejected replacements withdraw old mounts without entering native work.
- Add four paired original/replacement scope regressions covering valid native
  reads, narrowing and held-review admission, plus all five numeric scope fields.
  Source review, Rust grammar and whitespace checks passed; Rust/RCH compilation,
  runtime, formatting and Clippy qualification remain pending.

## 2026-11-14: compose exact precheck with topology-supervised Tower creation

- Enable explicit topology and precheck profiles together for ordinary
  single-request Tower creation, including the existing simple checked mode.
- Reuse initial topology certification, original finite disclosure custody,
  fresh submission evidence, two independent approval keys and final cut checks.
- Reject canonical precheck-socket/checkpoint aliases before live setup; retain
  independent Stop priority and actual source/history custody on every exit.
- Add seven parser/service regressions covering all three disclosure profiles,
  real publication, finite reconnect budgets, changed evidence, final-cut failure,
  partial requests, initial refusal and output-path collisions.
- Update commands and scope contracts. Source review and grammar/whitespace
  checks are complete; compilation, runtime, formatting and Clippy remain
  pending the required RCH environment.

## 2026-11-14: preserve original-host control and disclosure custody

- Bind legacy supervisor control and disclosure ports, plus ordinary/learned
  precheck, to the private original native-host identity rather than only the
  replaceable gateway slot or matching public coordinates.
- Refuse replacement-host reads, numerical work, cached acknowledgments and
  mutations before spending allowances or changing the native ledger.
- Protect policy-replay pages and inspection continuations; reject a fresh
  foreign-scope inspection grant at the original Tower mount.
- Add sixteen native/public regressions pairing real allowed behavior with
  replacement, reopening, cross-tenant and cached-result isolation boundaries.
- Preserve all wire/journal formats and existing same-host retry behavior.
  Source review and Rust grammar checks are complete; Rust/RCH execution,
  formatting, Clippy and full qualification remain pending.

## 2026-11-14: expose paid narrowing in live learned and generated services

- Admit explicit cumulative numerical narrowing allowances in operator profiles
  and select the original learned/generated control mount for narrowing alone.
- Preserve one reviewer listener, candidate budget and deadline across learned
  restrictions while requiring fresh independent human approval at the new cut.
- Recheck continuation during checked-publication waits and retire excluded
  native requests without depending on actor transport or creating whole-run Stop.
- Add real command/socket regressions for native/process/raw/owned learned modes,
  transport-free retirement, native generated control and finite replay budgets.
- Update operator usage and contracts; independent source/syntax checks remain
  separate from pending compilation and runtime qualification through RCH.

## 2026-11-14: narrow numerical and streaming publication authority

- Extend original target-ceiling restriction to decoder, learned, predictive and
  typed-stream owners without changing epochs, source state or lifetime work.
- Add a separate cumulative numerical replay allowance to the native control
  grant; reserve the complete history plus the mutation before entering replay.
- Preserve stream prefixes, pending effects, Unknown charges and reset intent;
  withdraw old human approvals and retain only permitted undispatched work.
- Continue completed learned/decoder reviews only through original current
  source and receipt bindings, with fresh independent human approval afterward.
- Add actual publication, replay-budget, stale-source, pending-work and storage
  failure regression sources. Source/syntax checks are separate from Rust/RCH
  execution, which remains pending because the required runner is unavailable.

## 2026-11-14: follow bounded live journal captures through Tower

- Add explicit `tower-tail --follow-captures N` while retaining one capture by
  default and one total page/query/exchange/runtime budget on the same connection.
- Advance only from a fully validated and flushed capture to its exact ending
  revision; preserve arrivals during pagination and honest empty observations.
- Validate bases and cursor identity across captures; stop on partial results,
  lost custody, malformed output, I/O failure or deadline without reconnecting.
- Add nine native-owner/socket regression functions and update command usage
  and operator contracts. Scoped formatting, whitespace and independent source
  review passed; compilation, runtime tests and Clippy await required RCH.

## 2026-11-14: govern ordinary topology-supervised Tower publication

- Connect plain/checked scheduled creation and anchored recovery to the original
  mediated governor and source-observer role bundle.
- Preserve full campaign/source/witness requirements, original Ready Stop,
  unresolved charges, finite source spending and paired checkpoint retention.
- Require new scheduled work for governed mediated recovery while preserving
  ordinary source-free historical receipts; reject normalized custody aliases.
- Add real independent-governor publication and source-loss regression sources,
  and repair the relevant synthetic helper's independently selected policy epoch.
- Record source/API and syntax validation separately from pending Rust/RCH
  execution; no acceptance assertion, dependency or native authority law changed.

## 2026-11-14: retain paired topology custody through finite submission

- Preserve the original reconciled source checkpoint through finite mediated
  startup failures and settled receipt-only recovery with absent live inputs.
- Admit separate new history/source destinations before recovery mutation and
  reject authority-store, normalized-alias and reviewer/Stop endpoint collisions.
- Export both selected archives independently; after rebind, capture only the
  original live source's actual newer history and cumulative expenditure.
- Add corrected-publication and causal failure regressions while retaining all
  original effect, source, review and accounting requirements.
- Record source review and formatting separately from unexecuted compilation,
  runtime tests and Clippy: required RCH is unavailable, and acceptance stays open.

## 2026-11-14: govern live topology-supervised learned sequences

- Retain the original governor and topology observer together through resident
  learned creation and fully guarded anchored recovery.
- Require exact v2 paired source/history custody on mediated governor recovery;
  preserve the original Stop path, paired startup retention and finite budgets.
- Reject governor socket aliases against source inputs/checkpoints/outputs while
  keeping predictive and joint-credibility composition outside this live path.
- Add actual authenticated creation/recovery promotion and Message/Finish
  regression sources, including late source loss and independent custody controls.
- Verify source/API, syntax and changed-line integrity. Rust compilation and
  runtime qualification remain pending because the required RCH runner is absent.

## 2026-11-14: narrow ordinary topology-supervised publication

- Extend the original exact target restriction to ordinary mediated owners while
  preserving source custody, graph availability, epoch and unknown-effect charges.
- Continue a retained completed review only with its same attached source,
  invalidate old human keys and require fresh approval and final topology checks.
- Add native/Tower and authenticated service regression sources with actual
  publication, excluded reservations, unresolved liabilities and source failures.
- Preserve numerical/stream exclusions, original replay bounds and all existing
  acceptance gates. Syntax/source checks passed; required RCH exits 127 because
  its runner is absent, so Rust compilation and runtime qualification are pending.

## 2026-11-14: bind recovery checkpoint export to the original observer

- Require the healthy original owner's separately issued unbound observer for
  exact one-Fence source capture; keep the shared host-only reduction private.
- Prevent a bound source's RAM-only operation-floor progress from disappearing
  behind an unchanged journal, without changing source or effect allowances.
- Capture before learned source binding and recheck the same exact healthy cut
  before failure export; preserve concurrent single/resident startup integration.
- Add four native and two operator regression functions plus a compile-fail
  boundary, and adapt the existing public three-lane recovery regression.
- Record source/API review separately from unexecuted compilation, runtime tests,
  rustfmt, Clippy and RCH qualification after the workspace disconnection.

## 2026-11-14: preserve paired learned recovery custody through live startup

- Pre-admit selected source checkpoint output before consuming the recovery
  Fence, including normalized history/source path-alias refusal.
- Retain the exact original Fence pair on failed source binding, and capture
  the actual rebound pair before fallible single-request or resident startup.
- Attempt both independent create-new exports, preserve the original diagnostic,
  and retain successful final-owner export without replay or effect retries.
- Author six operator regression functions over 22 scenario arms, including
  corrected Plain/Raw/Owned Message/Finish publication, resident handoff,
  archive races and pre-Fence refusals.
- Complete independent source/API review and preserve the changes through
  GitHub. Compilation, formatting, Clippy, runtime tests and the canonical RCH
  gate remain pending; the execution workspace is unavailable.

## 2026-11-14: resume single remaining ordinary learned releases

- Permit 1–16 remaining entries for explicitly anchored ordinary resident
  recovery, reusing the original stream and complete native recovery guards.
- Require an explicit confirmed predecessor for a sole Finish; preserve
  creation/unanchored minimums, finite generation, fresh review and human approval.
- Add six authored regression functions covering real singleton Message/Finish,
  human rejection, exhausted work, Unknown predecessors and pre-asset admission.
- Record source review separately from pending compiler/runtime/RCH qualification.

## 2026-11-14: retain exact topology custody after a recovery Fence

- Add a native checkpoint successor for exactly one acknowledged recovery Fence
  on the same healthy owner, without requiring a credential guard.
- Preserve original source documents, counters and operation floor while
  advancing the actual history and withdrawn-availability cut.
- Author five native regression functions and one public three-lane learned
  regression, including corrected restart, foreign/stale custody, changed work,
  absent source files and every original storage-failure barrier.
- Preserve reviewed source through GitHub after the execution workspace
  disconnected. Compilation, runtime tests and full RCH qualification remain
  pending; no dependency, journal format or acceptance gate was changed.

## 2026-11-14: expose unresolved external effects in journal situations

- Keep dispatched, unknown and irrecoverably unknown effects visible as addressed
  hard-floor situation items with their original producing-event basis.
- Require explicit confirmation of the same full attempt identity to retire a
  liability; permits and generic workflow completion cannot hide it.
- Preserve incomplete subject/outcome evidence, original caller filtering and
  undispatched Hold compatibility without changing authority or native receipts.
- Add eight independent public regressions, including the actual Tower response.
  Source review is complete; compiler/runtime and RCH qualification are pending.

## 2026-11-14: correct recovery regression operator selections

- Align both disabled-explanation fixtures with the existing zero-replay,
  disclosure-none contract so recovery regressions reach their intended paths.
- Preserve separate paid promotion allowances and production validation.
  Rust/RCH execution qualification remains pending.

## 2026-11-14: preserve single-request learned startup recovery custody

- Retain the requested independently checked successor on single-request
  Message and Finish startup failures after the original recovery Fence.
- Cover request/forecast checks, checkpoint-owner checks, actor-gateway and
  intake construction, and optional operator startup without replay or effects.
- Preserve the original failure and report any archive failure alongside it;
  keep successful final-owner retention and other recovery modes unchanged.
- Add two regression functions exercising missing predecessors and late listener
  collisions, retained-anchor retries, fresh review, original charges and finite
  numerical work through actual Message2 and Finish3 workflows.
- Record source and content review only; required Rust/RCH execution remains
  blocked by absent tools, with no qualification or tracker closure.

## 2026-11-14: resume single remaining governed learned releases

- Accept 1–16 remaining entries only for explicitly governed anchored recovery;
  preserve creation and ordinary sequence bounds and all original finite budgets.
- Route a sole Finish through its original receipt-confirmed predecessor and
  fresh review without starting another continuation or sampling operation.
- Reject unsupported first-Finish and generation-checkpoint selections before
  recipe or model assets; keep the common role and paid-work checks intact.
- Add four regression functions covering actual Message/Finish restarts, fresh
  human refusal, exhausted continuation with usable retained custody, pre-asset
  admission, and a published but unresolved Unknown predecessor.
- Record independent source review and content integrity checks; the required
  Rust/RCH execution qualification remains pending because its tools are absent.

## 2026-11-13: preserve requested ordinary learned startup custody

- Retain the exact acknowledged recovery successor on post-Fence startup
  failures for independently anchored nonmediated resident sequences, including
  ordinary services without a policy governor.
- Preserve the original error and append retention failures without reopening
  history or retrying generation/publication. Execution qualification is pending.

## 2026-11-14: cover governed learned restart through live peers

- Add actual resident-command recovery scenarios for a confirmed Message prefix
  and an already generated, unsubmitted draft. Both use a separate authenticated
  governor, paid operator promotion, and fresh actor/native/human publication.
- Assert the original finite numerical draws, campaign custody, effect charges,
  confirmed prefix, final Message/Finish completion and anchor retention.
- Pair pre-asset policy/campaign/anchor refusals with the same admitted suffix
  reaching its original asset boundary; preserve canonical and staging bytes.
- Cover a post-Fence startup refusal with exact successor-anchor retention, plus
  an output-path race that preserves the competing custodian's bytes and reports
  both failures.
- Record independent source review only. Rust compilation and runtime execution
  remain unavailable; do not promote qualification or close the broader packets.

## 2026-11-13: recover governed learned sequences with fresh custody

- Retain the governor returned by the original independently anchored learned
  recovery cursor, with complete policy, campaign, source, numerical, floor and
  terminal-reserve checks.
- Preserve event/Ready Stop checks and the original recovery fence, without
  reviving historical approval keys or replenishing native generation budgets.
- Connect that custody to explicit resident continuation with a mandatory
  independent anchor and full policy/campaign expectations admitted before assets.
  Permit an original remaining Message/Finish suffix without enlarging budgets.
- Retain the acknowledged recovery anchor when later request preflight or
  governor/operator listener startup fails, using the same owner and cut.
- Add eight original-owner and authenticated Stop regression functions with
  positive and causal-negative controls. Source review, seven-file syntax
  inspection and whitespace checks passed before the execution workspace
  disconnected; Rust compilation and runtime qualification remain pending.
- Attempt the required RCH gate: exit 127 before compilation because `rch`
  is absent. Preserve all test gates and leave the broader packets open.

## 2026-11-13: connect independent live governance to learned sequences

- Add explicit new-sequence `--governor-profile` selection with matching original
  campaign limits, independent actor/operator/reviewer credentials and at least
  two Messages; retain the original first-image governor.
- Add separate governor Request/Approve and operator Promote numerical work
  allowances, preserving exact-cut replay, snapshot-safe short-budget refusal,
  no-refund failures and historical retries.
- Service that same supervisor during generation, native/process helper review,
  human review, publication and sequence handoffs after independent Stop checks.
- Discover and validate the selected/remaining numerical allowance through Get
  without changing ordinary reply shapes or acquiring any new authority.
- Preserve completed learned drafts across promotion and require fresh source,
  native helper and independent human work for later publication; keep predictive,
  mediated, recovered and joint-credibility compositions explicitly out of scope.
- Add genuine native predictive refusal and six governor, two client, separate-
  process learned publication/human-rejection and pre-asset custody regressions.
- Pass the additional native predictor test, production compilation/linking,
  complete test-harness type checking and ten production CLI refusal checks.
  Valid governor connection creation is still refused by this environment;
  authored example runtime cases and full repository qualification remain open.
- Run the required xtask gate: four prerequisites pass, followed by the unchanged
  source-snapshot enforcement refusing 177 current findings; later checks are
  not reached and the manifest is not regenerated.

## 2026-11-13: admit paid native learned policy promotion

- Add a separately budgeted original promotion grant for nonpredictive native
  and learned decoder histories; preserve the default numerical refusal and
  all required-predictor exclusions.
- Reserve complete-history numerical work before operation entry and snapshot
  loss; preserve no-refund failure semantics and free historical exact retries.
- Expose the original remaining allowance and sealed numerical-replay-limit
  evidence through Tower and its validating client.
- Pass five native integration tests including actual guarded learned
  publication after fresh native helper and independent human approval, original
  numerical state, short-budget snapshot preservation, custody and Stop.
- Run the required xtask gate: four prerequisites pass, followed by the reviewed
  source-snapshot refusal (161 findings). Live learned service composition and
  full repository qualification remain open.

## 2026-11-13: reopen governed services with exact policy and fresh approval custody

- Add bounded `fa.guarded-submit/2` with complete effective-policy and exact
  campaign expectations while preserving the original version-one parser.
- Compose ordinary and checked governed recovery with one independently anchored
  cursor, original Fence/Time/Sweep, fresh roles and existing settlement gates.
- Keep authenticated Stop available through replay and consume the verified
  cursor into its original terminal exchange before exposing a live governor.
- Preserve charges, old-key revocation, current-source/helper/human/witness gates
  and successor-anchor retention after acknowledged success or failure.
- Add native, profile, command and separate-process recovery regressions. All
  three new native Stop tests pass; the preceding two checked tests also pass.
- Pass complete example test-harness type checking and compile/link the production
  executable. Preserve all assertions through three SIGKILLed test-executable
  attempts; new example runtime and full repository qualification remain open.
- Run the required xtask gate through four passing prerequisites and its reviewed
  source-snapshot refusal (159 findings); downstream workspace checks remain open.

## 2026-11-13: discover the governor's current cut independently

- Add authenticated read-only Get with full native predecessor, selected limits,
  Stop and source-latch evidence through the existing single-document client.
- Bind full scope/query/revision and exact connection-profile limits; preserve
  historical retries, distinct query/campaign identities and finite cache use.
- Add eight actual native/cache/client regression functions and an explicit
  independent discovery-to-Review recipe.
- Pass the complete qualified example test-harness metadata check and production
  executable build. Three full test-executable builds were SIGKILLed; runtime
  execution of the new example tests remains pending with every test retained.

## 2026-11-13: retain checked publication through live policy governance

- Add guarded checked creation with witness limits, source/campaign guards and
  terminal recovery reserve in the original first canonical image.
- Compose simple-witness scheduled Tower creation with the independent governor
  and promotion operator; retain the final witness gate and fresh human work.
- Refuse stronger selected publication profiles before acquiring live resources.
- Pass two native integration tests for real publication/promotion, final witness
  change, original charges, invalid configurations and existing-store preservation.
- Pass the qualified regular example and complete test-harness metadata checks;
  add checked separate-process service and closed-option regressions. Live
  listener execution and full qualification
  remain open.

## 2026-11-13: approve policy through an independent live governor

- Provision a separately authenticated governor and complete campaign guard at
  new plain scheduled Tower creation, with an independent operator allowance.
- Request the complete original replay report and require explicit approval of
  its exact bytes and predecessor before delegating one original opaque permit.
- Install approval on the same finite operator session, preserving explicit
  Next/Promote, current native gates and fresh human review for later effects.
- Add the bounded single-document governor client, full report/acknowledgment
  validation, historical retry behavior and separate command errors.
- Add native, socket, profile, client and separate-process publication regressions;
  correct the exhausted disconnected-operator approval race and three test
  predecessor borrows without weakening original assertions.
- Compile and link the complete 1,452-test example harness with the qualified
  compiler. Record passing native validators/preflight cases and socket-dependent
  failures caused by this environment's AF_UNIX socket-creation refusal; preserve
  all assertions. Full live execution, workspace qualification and other governor
  service modes remain open.

## 2026-11-13: provision governed owners and install approval on live peers

- Compose the complete native guard set and terminal recovery reserve in the
  first canonical image, returning the original separate role custodians.
- Install or withdraw an independently approved campaign on the same peer
  session while retaining its queued reply and cumulative transport limits.
- Add six guarded-bootstrap and authenticated-peer regression functions for
  real campaign use, recovery, write failures, custody and retry behavior.
- Fix seven compiler-identified test call sites without weakening assertions.
  Correct two denial fixtures to fit their declared unit allocation while
  retaining the intended policy witness. All 21 driver, Tower and generated-
  operator integration tests pass. The four new bootstrap unit functions and
  full workspace qualification remain open.

## 2026-11-13: validate explicit policy promotion in the operator client

- Accept original native promotion plans and acknowledgments through the existing
  authenticated explicit-document client, with complete audience and cut binding.
- Validate exact executable actions, policy transitions, bounded cancellations,
  refund structure and refusal metadata before output or any later document.
- Reject unsafe/nonboolean promotion retry claims and preflight a foreign later
  document before connecting; retain explicit-only action and retry behavior.
- Add seven native-corpus and socket regression functions; ordinary service
  profiles still do not provision a governor or approve a policy.
- Pass focused dated formatting and execute the required xtask gate through its
  source-snapshot refusal; full library builds remain SIGKILLed and no new runtime
  test is claimed as passing.

## 2026-11-13: connect one independently approved policy campaign to the Tower

- Delegate one original nonclone approval through finite revocable supervisor
  custody, exact full predecessors and safe historical retry records.
- Connect explicit `next` / `promote` to the original durable policy gate through
  the restricted control Tower and existing authenticated Linux peer transport.
- Preserve full-corpus staleness, original source and Stop barriers, finite replay,
  old-key withdrawal, new two-key work and all admitted/Unknown charges.
- Add sealed response profiles and native/public/socket regression cases for
  actual publication, failed custody, stale cuts, storage faults and lost replies.
- Keep ordinary server governor provisioning and numerical replay outside this
  explicitly selected native embedding capability. Execution remains unqualified.

## 2026-11-13: apply independent campaign approval through the running driver

- Connect the original policy-promotion permit to supervised driver execution
  and immediate cleanup using current native dispositions.
- Preserve complete-corpus approval checks, fresh two-key work, historical retry
  safety and all dispatched/unknown charges.
- Add six public driver regression functions with actual helper socket and
  publication paths, including stale, foreign and revoked approval controls.
- Correct two held-review imports that the qualified compiler identified as
  invalid private-module access; retain the original public constant.
- Record SIGKILL in both test-build and focused metadata compilation before
  execution; compiler and runtime qualification remain open.

## 2026-11-13: recover selected receipts through one bounded actor service

- Add an optional final `--requests` selection to ordinary and checked
  receipt-only open commands, preserving the original singleton default.
- Bind 1–64 unique keys to the original actor profile before socket/store work;
  all selected keys share the original authenticated session and transport limits.
- Preserve exact retries, missing-key refusal, native cancellation accounting
  and receipt recovery without live evidence, helpers or witness capture files.
- Add four service regression functions for actual peer exchanges, liability
  phases, shared reconnect/deadline limits and closed startup grammar.
- Independent source review is complete; Rust/RCH availability still blocks
  formatting, compilation and runtime verification.

## 2026-11-13: add finite non-admitting actor recovery selections

- Select up to 64 original request IDs under one durable recovery capability;
  descendants can only narrow the original set.
- Preserve exact retained-request retry, snapshot custody, ticket provenance,
  weak ownership and native cancellation liabilities through the existing wire.
- Add four public regression functions and a compile-fail boundary for positive
  recovery, missing/excluded keys, changed bytes, limits and liability accounting.
- Independent source review found no concrete blocker; the Rust toolchain and
  RCH are unavailable, so formatting, compilation and execution are unverified.

## 2026-11-13: continue new held requests in guarded recovered services

- Enable explicitly granted successor review for new ordinary held work after
  guarded topology recovery, preserving the original fence and stale-predecessor
  refusal.
- Retain the original topology source and cumulative work, independent human
  approval, final publication check and both independently selected custody
  outputs through success and failure.
- Add four plain/checked recovery scenarios and four native evidence, stale-ticket
  and source-custody boundary tests. Independent source review is complete;
  formatting, compilation and runtime execution remain unverified while the
  execution workspace is unavailable.

## 2026-11-12: connect mediated held-review continuation to live Tower services

- Enable explicit convening in ordinary mediated create and create schedules,
  including the original plain checked witness profile, with no source renewal.
- Keep original helper recipes, independent human approval, deadlines, final
  topology checks and retained source/history checkpoints across successors.
- Replace obsolete mediated-create refusal tests with three service regression
  functions covering twelve positive and causal-negative scenario rows.
- Preserve numerical/generated and guarded mediated-recovery refusals. Independent
  source review is complete; formatting, compilation and runtime remain
  unverified while the execution workspace is unavailable.

## 2026-11-12: extend explicit held reviews to original mediated topology

- Admit ordinary mediated held-review successors through a distinct history
  predicate, preserving existing numerical/stream and target-narrowing limits.
- Validate the full original ticket before refreshing the same selected topology
  source; require a fresh native Verified cut before evidence capture and Begin.
- Keep source custody, cumulative work and diagnostics through every failure;
  failed handoffs remain spent and final publication still rechecks topology.
- Add six public regression functions covering real publication, changed/missing
  inputs, exhausted work, exact source reattachment, stale predecessors and
  receipt-bound final accounting. Independent source review is complete;
  execution checks remain unavailable after workspace loss.

## 2026-11-12: connect authenticated held-review continuation end to end

- Connect separately granted Next/Convene to exact original held predecessors,
  with strict action/request correlation and distinct queued/opened dispositions.
- Add an optional finite operator profile; retain ordinary held requests while
  the original service handles explicit fresh rounds, Stop and actor ingress.
- Preserve helper recipes, original deadlines, checked-publication preparation,
  independent human approval and all spent work across reconnects and schedules.
- Validate operator replies before output or later explicit documents, retain
  default behavior when unselected, and reject unsupported startup profiles.
- Prevent terminal replies from repeating an already attempted automatic or
  authenticated Stop/drain while preserving fallback after protocol-only failure.
- Add sixteen substantive Tower/client/service/control regression functions and
  a subprocess fixture; retain strict complete-argument codec coverage. Source
  review and qualified syntax/format checks do not qualify unexecuted runtime.

## 2026-11-12: add explicit bounded ordinary HoldEffect continuation

- Add one original finite held-review grant, complete predecessor plans and
  explicit one-use successor admission without automatic review or authority gain.
- Recheck original owner/control/input custody before fresh source capture and
  native helper launch; retain the original action deadline and independent keys.
- Distinguish queued, opened, failed and abandoned work, preserve exact retry
  identity and spent allowances, and exclude successor IDs from later initial rounds.
- Add nine public integration tests for actual Hold recovery and causal refusal
  boundaries. Syntax parsing and independent source review passed; compilation
  and runtime remain unverified under the existing compiler memory constraint.

## 2026-11-12: connect authenticated operators throughout native text publication

- Add paired native-service operator options with complete grammar, audience,
  endpoint/source/store and independent numerical-work preflight.
- Retain the original operator session through generation, review, publication
  and final replies; keep independent Stop priority and finite grant custody.
- Support observation-only recorded receipt recovery; reject selected mutation
  grants and preserve no implicit Stop on historical output failure.
- Prevent terminal operator reply handling from repeating original failure
  cleanup, and add five service regressions for publication, Fence, authentication,
  reconnect budgets, recorded recovery and exact output-loss cleanup.
- Record successful syntax parsing and independent review, with compilation and
  runtime still blocked by the ordinary library compiler's memory-related kill.

## 2026-11-12: connect native generated streams to scoped Tower operators

- Add explicit original generated-text observer, reconciliation and control
  mounts while retaining the source-only actor boundary and independent keys.
- Reuse the same finite disclosure, numerical replay and mutation grants;
  preserve owner custody, unchanged inference and exact historical retries.
- Add five public regressions with actual native generation and publication,
  one-short numerical-budget refusals and shared-grant/lost-owner checks.
- Keep full repository and production qualification open.

## 2026-11-12: continue retained publication through authenticated review renewal

- Carry explicit ordinary driver continuation through pending human review and
  pre-dispatch approval withdrawal, preserving the original reviewer session.
- Require fresh authenticated connection, nonce, request identity and explicit
  human decision while retaining candidate, request, source and deadline bounds.
- Preserve committed historical receipts and terminal restrictive decisions;
  prevent renewal IDs from colliding with later ordinary scheduled requests.
- Add three real service regression functions covering seven positive and causal
  scenarios, including both plain and checked publication.
- Independently review native/service composition and exact API use. New-source
  formatting, compilation and runtime checks remain blocked by the unavailable
  execution environment; no production qualification is claimed.

## 2026-11-12: continue retained ordinary reviews after narrowing

- Add explicit original-driver readiness continuation across acknowledged
  monotone target restrictions with exact owner, action, input and epoch checks.
- Preserve original reservations and withdrawn human approvals; publication
  still requires fresh independent approval and the existing source/dispatch gates.
- Refuse incomplete review, excluded targets and unrelated stale predecessors
  without adding a journal event, rerunning helpers or changing accounting.
- Add a public integration target covering retained publication and causal
  refusals. New source is independently reviewed but uncompiled: the execution
  environment became unavailable after baseline compiler memory exhaustion.

## 2026-11-11: connect narrowing to authenticated ordinary operator workflows

- Add a closed independent `narrowing` profile and retain its original grant
  across authenticated reconnects and ordinary request handoffs.
- Validate explicit client plans and receipts against full audience,
  predecessor, exact intersection and native accounting without automatic
  action execution or retries.
- Add twelve operator/client/service regression functions, including actual
  plain/checked publication after restriction and active excluded review
  retirement under an empty ceiling without Stop.
- Correct the existing abandonment schedule fixture to the actual native
  Reviewing stage and zero reservation while it waits for its human peer.
- Document fresh human approval and active-driver predecessor boundaries.
  Independent source review only; the required Rust/RCH gate remains unavailable.

## 2026-11-11: connect ordinary authority narrowing through the Tower

- Connect explicit Next planning and the registered Narrow verb to the original
  independent native grant on restricted control mounts.
- Require canonical bounded exact targets, full native predecessors, matching
  operation identity and concrete mutation registration generation.
- Seal requested/prior/effective ceilings and exact native receipt accounting;
  preserve finite original custody and explicit same-grant retries.
- Add nine public Tower regression functions, including real retained
  publication and charged Unknown conservation, plus learned-history refusal.
- Update the live verb contract without claiming general ranked planning or
  extending checkpoint narrowing. Source review only; Rust/RCH is unavailable.

## 2026-11-11: add durable ordinary target-ceiling narrowing

- Restrict the original target ceiling by intersection, cancelling and refunding
  only excluded undispatched reservations while retaining allowed automatic
  reservations and all dispatched/Unknown liabilities.
- Persist the original gate transition, previous/effective ceilings and exact
  operation identity; retain historical acknowledgments across canonical replay.
- Add independently granted live plans and mutations with complete run cuts,
  finite shared work, exact retries and explicit unsupported-history boundaries.
- Preserve original human and driver predecessor checks. No automatic key
  renewal, policy replacement, epoch reset or stream continuation is supplied.
- Author regression sources under independent source review. Required RCH is
  absent; no formatting, compilation, test or full-gate pass is claimed.

## 2026-11-11: continue ordinary schedules after explicit Unknown disposition

- Accept native IrrecoverablyUnknown for local driver retirement while keeping
  original charges, unknown outcomes, Stop liabilities and stream obstruction.
- Align the shared native/Tower sequence predecessor validator with that durable
  disposition so the next independent request can reach its normal admission.
- Keep explicitly configured ordinary schedules available to the same bounded
  operator grant and authenticated Stop while waiting at native Unknown, then
  allow the original reviewed workflow to serve a later independent request.
- Preserve service deadlines and observation-only waiting without fresh source,
  reconciliation, driver or publication work.
- Add public driver and scheduled-service regressions and strengthen learned
  stream conservation controls. Source review only; required execution and
  formatting verification remain unavailable.

## 2026-11-11: expose explicit Unknown disposition through live Tower services

- Connect Next/Resolve to the original abandonment capability using an explicit
  action discriminator and sealed original-request plans/receipts.
- Require a restricted control mount and independent retained grant; preserve
  existing reconciliation/cancellation behavior and reject snapshot/branch use.
- Add strict optional authenticated operator configuration and separate learned
  numerical replay budgets; keep finite custody across reconnects and handoffs.
- Validate the full explicit client action and receipt, including charge
  retention and causal stage relationships, without automatic submission.
- Author eight public Tower and eight service/client regression functions and
  extend learned resident accounting controls. Independent source review only:
  the executor is unavailable and no syntax or execution pass is claimed.

## 2026-11-11: grant independent live Unknown disposition

- Add a finite original-owner abandonment port and nonclone custodian, separate
  from cancellation, reconciliation and whole-domain fencing.
- Bind the full request predecessor and original authority epoch to the existing
  durable abandonment transition; retain all uncertain charges and stream
  obstructions, while unrelated requests keep their original path.
- Preserve the durable operation namespace, spent-on-entry replay allowances,
  exact same-grant retries and admission-snapshot invalidation.
- Author native positive and boundary regressions. Required RCH is unavailable
  and the executor disconnected before source validation; no syntax, compiler,
  runtime, Clippy or full-gate pass is claimed.
- Document the scoped contract in `docs/SCOPED_UNKNOWN_ABANDONMENT.md`.

## 2026-11-11: connect scoped cancellation to live Tower operators

- Extend existing Next/Resolve with an explicit cancellation action and sealed
  original-owner plans/receipts; keep the legacy reconciliation format intact.
- Provision independent finite cancellation authority from closed operator
  profiles, with mandatory numerical replay selection for learned services.
  Retain the same grant and exact receipt across reconnects and job handoffs.
- Validate complete cancellation plans and receipts before client output or a
  later explicit request. The client never submits a suggested action itself.
- Add eighteen integration regression functions, including a real plain/checked
  service sequence that cancels the first Authorized request and publishes the
  second under the original source and actor budgets.
- All twenty changed Rust files parse; eight new files pass formatting checks.
  RCH exits 127, leaving compiler, runtime, Clippy and full qualification open.

## 2026-11-11: independently cancel one undispatched request

- Add a separately retained finite cancellation grant and weak same-owner port.
  Next observes the complete original predecessor; Cancel invokes the existing
  native transition and releases only its undispatched reservation.
- Preserve unrelated requests, charged uncertain effects and original dependent
  buffer cleanup. Require explicit cumulative numerical replay authority for
  learned or raw-predictor histories.
- Consume operation identity and work before mutation; retain exact retries and
  interrupted-operation refusal without repeating native work.
- Add eleven native regression functions covering actual later publication,
  custody, every predecessor coordinate, finite budgets, learned cleanup and
  all five storage replacement barriers. Syntax, new-file formatting and
  whitespace checks pass; RCH exits 127, so runtime qualification remains open.
- Document the contract in `docs/SCOPED_REQUEST_CANCELLATION.md`.

## 2026-11-11: keep independent Stop available across live Tower recovery

- Bind authenticated Stop before ordinary mediated replay in plain, checked
  and scheduled Tower recovery. Complete independent guards remain mandatory
  before the sealed terminal consumer applies its original Stop/Fence pair.
- Carry the same Stop session, peer allowance, gateway and driver through
  normal recovery, current-source qualification and first actor admission.
- Retain both exact custody successors after recovery Stop even when a reply
  is lost, the deadline expires or the other selected export fails.
- Add four real-socket regression functions and establish the existing
  recorded-Stop test's live boundary with a complete native response.
  Independent review and fresh recovered-source syntax checks pass; both new
  test files are formatted. The renewed RCH launch exits 127 because the runner
  is absent, leaving compiler, runtime and full qualification open.

## 2026-11-11: connect authenticated operators to request-history discovery

- Add opt-in finite request-history disclosure to ordinary, learned and resident
  services, preserving original grants across reconnects and handoffs.
- Validate closed Related responses and every original Explain link before
  client output or a subsequent explicit request; never follow links implicitly.
- Add six operator/client regressions and extend the three-mode learned sequence
  control. Correct a test's capacity-refusal expectation without changing policy.
- Typecheck all eleven public integration tests and the complete production
  example using exact library metadata from the recorded feature snapshot.
  Runtime compilation is SIGKILLed; the canonical local gate retains its existing
  playbook failure and the required RCH runner is absent. Preserve the concurrent
  main recovery changes, exact combined source bindings and qualification limits.

## 2026-11-11: connect ordinary mediated recovery to authenticated Stop

- Add a sealed consuming handoff from fully verified `FileMediatedRecovery` to
  the original authenticated Stop transport, preserving complete requirements,
  the existing terminal reserve and original exclusive canonical custody.
- Apply only an explicit exact peer request through the native Stop/Fence pair;
  preserve Unknown charges, original retry identity and acknowledgment after
  lost output. No ordinary recovery, live role, clock or source refresh occurs.
- Add six public native/socket regressions and an ownership compile-fail example.
  Independent source review and syntax processing completed before workspace
  loss; recovered source remains uncompiled. The required RCH test launch exits
  127 because the runner is absent, and qualification remains open.

## 2026-11-11: connect original request history to completed reviews

- Add independently retained request-history metadata grants on the original
  durable owner, with shared finite queries and complete scan/result limits.
- Connect native Tower `related` to original request, attempt and completed
  ordinary/refinement review relationships and explicit pinned Explain reads.
- Preserve incomplete, missing and unadmitted histories; original disclosure,
  replay, numerical work and publication authority remain separate.
- Add six native and eleven public positive/negative regressions and the scoped
  contract. Formatting and independent source review pass; memory-limited
  compiler/runtime attempts did not execute tests, so qualification stays open.

## 2026-11-10: connect original history to review and fencing workflows

- Add real authenticated composition regressions from observed Tail request and
  round metadata to independently granted completed-review Explain, including
  original revision linkage and unchanged owner/source state.
- Cover independent Tail/Fence custody, immutable pre-Stop pagination, fresh
  Stop discovery, retained charged Unknown liability and exact Fence retry.
- Extend learned resident handoff/reconnect coverage without renewed Tail work.
  Correct the Fence fixture clock profile so its positive path reaches startup.
- Document direct-ID review discovery and retain the required gate failure log;
  RCH absence still prevents compilation and runtime qualification.

## 2026-11-10: validate original metadata and explicit tail continuations

- Apply exhaustive native event/identity rules to both bounded and explicit
  operator clients, rejecting structurally valid but impossible metadata links.
- Bind explicit exchanges to the profile scope, host-fixed page size, original
  registration and immutable capture; reject cursor reuse and generationless
  registration rebinding before output or another request.
- Preserve the concurrently landed journal_tail profile and 1,024-page bounded
  command. Add six native/socket regression functions; execution remains pending
  the unavailable required RCH runner.

## 2026-11-10: follow native journal pages through authenticated operators

- Add opt-in finite journal disclosure to ordinary, learned and resident
  operator services, preserving original custody across reconnects and handoffs.
- Preserve the concurrently landed live Fence control and cleanup integration;
  keep Tail disclosure separate from its original mutation authority.
- Add `tower-tail` for one authenticated, bounded original capture and strict
  native Tail validation to explicit `tower-operator-exchange` requests.
- Validate fixed basis, scope, registration, revision continuity and cursors
  before output or further queries; never treat partial output as completion.
- Add sixteen service/client/learned workflow regressions. Independent source
  review and direct syntax/format checks pass; required RCH execution cannot
  start because `rch` is absent, so build/runtime qualification remains open.
- Document concrete profile/command usage and refresh source inventory without
  changing dependency admission or closing full roadmap acceptance.

## 2026-11-10: seal original journal-tail request correlation

- Bind native journal-tail observations to their original operation ID and optional
  idempotency label as well as the original query address and registration.
- Refuse public-envelope relabeling before encoding Known or diagnostic results;
  preserve the wire schema and the original cursor and query accounting.
- Add paired labeled-read, tampering, continuation and charged-Unknown regressions.
  Source review and syntax checks do not constitute pending RCH qualification.

## 2026-11-10: carry admission fencing through authenticated live workflows

- Add the independent closed fence profile and retained native custodian to
  ordinary and learned operator services, with explicit learned replay budgets.
- Validate full original fence responses in the authenticated document client
  before output or later sends, preserving historical uncertainty and exact retry.
- Connect acknowledged Stop to original driver cleanup at workflow boundaries;
  retain success/failure once across shared controls, review handoffs and grace.
- Preserve bounded operator replies after actor transport failure and between
  learned requests without starting a successor or replenishing work.
- Add twelve profile/service, client, learned socket and original cleanup
  regression functions. Independent source review is complete; compilation,
  formatting, Clippy, execution and the full gate remain unverified after the
  baseline SIGKILLs and loss of the execution workspace.

## 2026-11-10: read the original live journal through Tower tail

- Add a separately revocable supervisor grant for bounded original journal
  metadata, with shared query quotas and opaque single-use page continuations.
- Keep one coherent historical cut across owner advancement; preserve private
  payloads, pending admission snapshots, numerical state and charged Unknowns.
- Connect native `tail` to ordinary and learned Tower mounts through explicit
  journal-revision arguments and a sealed, closed response projection.
- Preserve the concurrently landed native Fence implementation and existing
  snapshot-tail semantics. Add six native and thirteen public regressions.
- Complete independent source review and an installed-toolchain syntax/format
  pass. Required RCH tests could not start (`rch` absent, exit 127); compilation,
  runtime and full qualification remain unverified. Refresh source inventory.

## 2026-11-10: fence one original publication owner through Tower

- Connect a separately retained one-operation grant to the original durable
  admission Stop with exact predecessor, original-owner custody and exact retry.
- Preserve charged unknown effects, terminal recovery reserve and independent
  numerical work; return the original local acknowledgment without claiming
  endpoint drain, actor termination or a fleet-wide fence.
- Add restricted operator mounts, the bounded Fence request codec and sealed
  native response; keep legacy observer/reconciliation surfaces unchanged.
- Author thirteen native, six public Tower, two codec and three compile-fail
  cases. Complete independent source review and correct an overlong positive
  fixture payload. Compilation and runtime qualification remain blocked after
  baseline SIGKILLs and loss of the execution workspace.

## 2026-11-10: explain completed refinements through Tower and its client

- Route the existing explicit round selector to original Applied/Refined
  completion, preserving the existing Applied and unavailable result schemas.
- Add a sealed refinement response with the exact original residual group,
  input revisions, application not attempted and separate later effect lineage.
- Validate the new completion through the authenticated client before emission
  or later explicit work, retaining finite original grants and parser bounds.
- Add three public and three client regressions around actual learned refinement,
  subsequent independent publication, budgets, tampering and transport refusal.
- Correct the shared fixture to request its original final audited K/V position.
  Execute all 16 learned-observation tests, 12 existing review tests, two focused
  operator/client tests and three compile-fail checks successfully. The full
  operator harness builds; socket execution remains blocked by the environment.
  The complete gate verifies source/admission/concordance, then stops at existing
  playbook coverage gaps; no full qualification is claimed.

## 2026-11-10: expose completed native evidence refinements

- Add the original port's explicit Applied/Refined completion selector while
  retaining the existing application-only method and shared work custody.
- Project the original congress, exact residual group, input revisions and
  effect lineage without inventing an application or publication key.
- Add five native, two public learned and three compile-fail controls around
  real refinement and later independent publication. Source review, targeted
  formatting and library/public-target checks pass; runtime code generation was
  killed, so runtime and full qualification remain incomplete.

## 2026-11-10: serve original numerical admission explanations live

- Select the admission grant's independent cumulative numerical allowance from
  the closed operator profile and retain its custody across reconnects/handoffs.
- Preserve exact pre-congress denial, the existing admission wire schema and
  independent completed-review, reconciliation and publication authority.
- Add two profile/service regression functions and a real learned generation,
  source-derived admission, authenticated-client and subsequent publication
  regression. Correct inherited precheck wire-error and duplicate fixture-root
  assertions uncovered while compiling/running the operator harness.
- Execute all eleven public learned-observation regressions and the numerical
  profile regression successfully; compile the operator test harness. Socket
  execution and full qualification remain incomplete in this environment.

## 2026-11-10: explain original numerical policy admissions

- Add an independent cumulative numerical allowance to the original admission
  explanation grant, reserving the complete cut before eager reconstruction.
- Preserve real pre-congress policy denial, original bindings, shared custody,
  default numerical Unknown and all independent publication approvals.
- Add five native and three public regression functions and strengthen two
  existing native checks with actual private replay-event counters.
  Source review is complete; new-code execution remains unverified.

## 2026-11-10: serve budgeted learned receipt reconciliation

- Admit explicit numerical resolution budgets in the ordinary/learned operator
  profile, retaining separate original work custody across reconnects and releases.
- Require numerical selection before learned startup and keep the default
  observer read-only; select only the restricted reconciliation facade.
- Preserve strict client action/receipt validation and expose the exact
  numerical-work block reason without automatic retries.
- Add two profile/service tests, one actual learned generation/congress/human/
  authenticated-client test, and a native owned-predictor receipt regression.
  Independent source review is complete; new-code execution remains unverified.

## 2026-11-10: grant bounded original numerical receipt reconciliation

- Add an independently selected cumulative numerical allowance to native
  reconciliation, reserving the complete original cut plus Reconcile before work.
- Preserve the ordinary-only default, all raw-predictor refusals, finite shared
  custody, exact retries and charged uncertainty on missing/expired receipts.
- Add a restricted learned reconciliation Tower constructor while preserving
  the existing observer's read-only contract and all publication boundaries.
- Add six native and seven public learned regression sources with actual original
  generation, review, human approval and endpoint receipts. Independent source
  review is complete; compilation and runtime qualification remain outstanding.

## 2026-11-10: prevent ungranted raw-predictor work during receipt resolution

- Include raw-frame action predictors in native Next/Resolve's numerical-history
  refusal before operation spending, snapshot invalidation or replay.
- Add a paired actual two-key Dispatching/Unknown regression that preserves
  ordinary reconciliation, charged uncertainty and exact retry custody.
  New compiler/runtime qualification remains pending.

## 2026-11-10: serve authenticated original receipt reconciliation

- Add a closed optional resolution profile with independent query, operation
  and event-work limits, retaining original custody across operator reconnects.
- Select the restricted Permit-capable operator constructor and reject the
  mutation profile before learned observer startup.
- Validate native Next actions and Resolve receipts through the existing
  authenticated operator client before output or later explicit work.
- Add four service/profile, three client and one learned-startup regressions,
  including real receipts, exact retries, charged uncertainty, stale predecessors
  and rejection of altered responses. Independent source review is complete;
  new-code compilation, runtime and full RCH qualification remain unverified.

## 2026-11-10: add exact prechecks to resident learned publication

- Add the closed version-two resident manifest with mandatory explicit per-entry
  precheck profile or null; preserve version-one admission.
- Preflight every future disclosure and canonical socket/source/store/output
  collision before startup, including the independent operator endpoint.
- Attach original request-specific intake grants, check each actual owner epoch
  before numerical work, and retire disclosures before review and handoff.
- Add schema and real resident generation/review/publication regression sources
  for exhaustion, null selection, stale epochs, source changes and human rejection.
  New execution qualification remains pending.

## 2026-11-10: serve explicitly budgeted learned congress explanations live

- Accept a closed optional cumulative numerical replay allowance in the operator
  profile and issue the selected native grant from the original shared service.
- Preserve one allowance through ordinary/learned/resident service reconnects and
  handoffs; expose remaining reservations at endpoint retirement.
- Add profile/service and real learned actor/operator/client regressions for
  omitted, short and exact budgets while preserving independent human approval.
  New runtime qualification remains pending executor availability.

## 2026-11-10: execute original receipt reconciliation from native next actions

- Add a separately granted native Next/Resolve path, exact request mapping,
  full predecessor binding, finite event work and shared operation retry custody.
- Return a complete executable reconciliation request without invented costs,
  rankings or current publication permission.
- Reconcile actual original endpoint receipts; preserve charges on misses and
  expired retention, and never send, seal or accept a caller-supplied clock.
- Add a restricted operator constructor that cannot submit or cancel actor
  requests through its reconciliation Permit purpose.
- Add eighteen native, two codec and eight public regressions and independently
  review the source. Compilation, runtime execution and full RCH qualification
  remain unverified.

## 2026-11-10: grant bounded numerical replay for original completed reviews

- Add an explicitly selected cumulative original-transition allowance for native
  completed-review explanations over learned, decoder and raw-predictor histories.
- Reserve the complete frozen cut before replay and retain charged reservations
  after reconstruction, attribution or output failure; preserve weak owner custody.
- Keep default numerical Unknown and plain-history compatibility, and close the
  raw-predictor omission in admission explanation's missing-budget guard.
- Add native causal-work tests and two public learned generation/congress/effect
  regressions. Source review completed; new execution qualification remains open.

## 2026-11-10: serve live learned operator inspection across resident releases

- Add authenticated original-owner Tower observation to live learned actor and
  resident learned sequence commands with an explicit paired selection.
- Service bounded reads through generation, helper/human review, publication
  and terminal response grace, with independent Stop taking priority.
- Preserve concurrent recorded-state diagnosis and its explicit optional profile;
  provision its original grant through the shared learned/ordinary service path.
- Retain one operator endpoint and cumulative grant/transport allowances across
  every resident Message/Finish; validate all scheduled identities and canonical
  socket/output collisions before startup.
- Preserve the original terminal actor response after a cached Stop exchange
  failure, while still returning that Stop error and retiring the session.
- Add ten real-protocol regression functions and a complete operator contract.
  The production code compiles and the full example harness typechecks to
  metadata; runtime and full qualification remain separately recorded in status.

## 2026-11-09: expose recorded-state diagnosis through the live operator

- Add a closed optional `hold_diagnosis` selection, same-owner grant provisioning,
  diagnosis-only services and cumulative query custody across reconnects.
- Connect `why-held` to the existing authenticated operator client with strict
  native request/scope/mount/predicate correlation before output or further work.
- Connect the same recorded-state read to the original learned-stream observer,
  with a real numerical-generation and two-key-publication regression preserving
  the existing closed operator-only mutation boundary.
- Add four real profile/service and three authenticated-client regressions for
  unchanged authority, preserved actor admission, state advancement, bounded
  grants and corrupted-response termination. Independent source review passed;
  build/test execution and full RCH qualification remain unavailable.

## 2026-11-09: diagnose original recorded publication blockers

- Add a separately granted, bounded native `why-held` read with exact original
  request mapping, one acknowledged cut and shared revocable query custody.
- Expose recorded Stop, suspension, epoch, deadline and authorization conditions;
  retain four explicit Unknown live conditions and all original effect charges.
- Connect the existing Tower verb and sealed bounded response without source,
  clock, approval or publication work, or fallback to an imported snapshot.
- Add native and nine public regression functions using original durable
  lifecycle fixtures, and independently review the source. The workspace is
  unavailable; compilation, tests, formatting, Clippy and RCH remain unexecuted.

## 2026-11-09: observe the original learned stream through Tower

- Add a sealed operator-only Tower constructor over the original learned stream
  port, preserving weak owner identity and separately retained native grants.
- Keep arbitrary-payload submission, request tickets and source admission
  unavailable through that observer, even with broader host purpose tags.
- Connect original learned situation reads without changing generation, review,
  publication, charged liabilities or numerical-replay qualification.
- Exercise real learned generation and two-key publication, disclosure quotas,
  revocation, owner replacement and numerical Unknown boundaries in five new
  public integration tests.

## 2026-11-09: expose completed refinements in the learned audit command

- Connect the existing anchored `--audit-review` command to original completed
  refinement outcomes; retain the existing applied-review output unchanged.
- Add `fa.refinement-audit/1` with exact residual group, reviewed/new input
  revisions and an explicit not-attempted application.
- Attribute later publication using the original native effect trace, while
  preserving full-suffix verification, bounded disclosure and output behavior.
- Add three operator regression functions, strengthen two existing functions,
  and independently review the complete change.
  New Rust build/test execution and full RCH qualification remain unavailable.

## 2026-11-09: audit original completed refinement rounds

- Add explicit completed-review outcomes that preserve original applied reviews
  and expose a distinct learned refinement with its exact K/V group, input
  revisions, decision archive and full historical cuts.
- Require refinement selection before any replay work; retain default legacy
  refusal, independent recipe/anchor checks and complete-suffix verification.
- Preserve the original effect audit so a later review's dispatch is never
  credited to the selected refinement.
- Add eight original learned-fixture regression functions and update the source-bound
  manifest. The execution environment became unavailable before implementation;
  new compilation, tests, formatting, Clippy and RCH qualification remain unrun.

## 2026-11-09: inspect completed reviews through the authenticated live operator

- Add a separately selected bounded review-explanation disclosure object,
  original native grant custody and review-only operator services. Preserve
  spent work across reconnects and finite publication schedules.
- Connect explicit round explanations to `tower-operator-exchange`, with
  closed-profile round/request/basis correlation before output, bounded rich
  parsing and preserved ordinary admission-explanation behavior.
- Add four service/socket and four authenticated-client regression functions.
  The full ordinary example compiles and its complete unchanged test harness
  typechecks to metadata. Runtime-harness code generation exceeded the shared
  memory limit; no new socket-test runtime or full qualification is claimed.
- The canonical gate verified all 2,368 source files, compiler/admission and
  founding concordance before the three existing playbook coverage failures.
  The complete library unit harness also typechecked to metadata; its new
  native tests still await runtime execution.

## 2026-11-09: explain original completed congresses and their actual effects

- Add separately granted, revocable, bounded native completed-review reads with
  original request/action/round binding and one complete historical replay.
- Connect explicit `explain` round selection to the native Tower and a sealed,
  bounded wire profile. Preserve original policy predicates, frozen roster,
  caps, verdicts, missing/abstaining members and reducer rules without hidden
  helper input, source witness values, payload bytes or reveal salts.
- Keep actual application refusal separate from the congress consequence, and
  join the selected review to original two-key dispatch/outcome/reconciliation
  observations without acquiring keys or changing current authority.
- Add 13 native and 12 public positive/negative regression functions. Qualified
  library compilation and all 12 public integration tests passed after repairing
  invalid fixture preconditions without changing budgets or assertions. The
  complete native unit harness hit the shared memory limit before execution;
  broader RCH/repository qualification remains open.
- Re-run the existing six admission-explanation and 23 policy-page/consumer
  regressions successfully against this source; preserve full old contracts.

## 2026-11-09: consume complete paged policy reports through the authenticated operator

- Add explicit optional `policy_replay.page_queries` and provision the original
  finite native page grant in the live operator. Omission preserves the legacy
  grant. Add `tower-policy-replay` with a required initial paged document and
  caller-selected page cap on the original authenticated connection.
- Add a reusable bounded consumer that validates scope, registration, campaign,
  original basis/policies/summary, whole ordered case coverage, exact trace
  shape, delta totals and continuations before committing page progress.
  Validate and emit each original JSON line before following its cursor; stop
  on incomplete traversal, native refusal, malformed input or output failure.
- Add ten public consumer, five authenticated CLI and three service regression
  functions, including atomic rejection/recovery and no hidden continuations.
  Source review and qualified formatting of the new modules are complete. The new consumer modules
  and the full 23-function public target typechecked in a focused composition
  against the already-compiled original native library. Full new-library and
  example test-harness builds were killed at the shared memory limit; these
  focused metadata results are not runtime or repository-gate qualification.
  The canonical gate verified the 2,355-file source and admission closure before
  stopping at three existing missing playbook mappings; later stages did not run.

## 2026-11-09: enumerate complete native policy comparisons in bounded pages

- Add separately granted policy page observations, shared immutable reports and
  once-computed complete-corpus summaries. Fixed pages expose at most sixteen
  whole original cases; a header never masquerades as complete enumeration.
- Connect explicit paged and continuation requests to the original native Tower
  owner and a versioned response projection. Retain typed cursor custody across
  exact cached retries, preserve original cut and charges, and refuse scalar
  cursor rebinding across grants, owners, campaigns and unprepared facades.
- Add six native and thirteen public integration regressions, including a real
  82-case corpus, source/journal conservation, original-key publication, later
  owner advancement, output refusal and finite incomplete traversal. Preserve
  the legacy complete-report route and its wire schema. The authenticated
  automatic page consumer is a separate integration increment.
- Source review and qualified formatting are complete. The qualified dated
  nightly with Cranelift built the current library and passed all thirteen new
  public page tests. An invalid disconnected test policy was corrected without
  relaxing native bounds or assertions. Native unit execution and full repository
  qualification remain pending; the ordinary example check hit the shared OOM
  limit before the focused lower-memory build succeeded.

## 2026-11-09: deliver larger complete policy reports through the live operator

- Add optional operator `response_bytes`, preserving the 16 KiB default and
  validating explicit selections against the original native 1 MiB maximum
  before endpoint setup. Share the authoritative native response bounds.
- Connect the selected allowance to the existing authenticated Tower and allow
  policy-replay clients to parse complete trace-heavy replies within finite
  byte, item, depth, string, I/O and lifetime bounds. Other verbs retain their
  original parser-work limit.
- Add five service/client regressions for actual large literal and 128-node
  trace reports, default refusal, original cached retries, profile admission and
  malformed replies. Preserve campaign/source allowances and all authority
  separation. Independent source review and qualified formatting are complete;
  compilation/runtime and full qualification remain pending under current
  shared memory and source-volume exhaustion.

## 2026-11-09: serve policy experiments through the authenticated operator endpoint

- Add an explicit optional `policy_replay` operator profile with immutable
  query/case/input limits and policy-and-case-traces disclosure. Existing profiles
  stay valid; replay-only profiles are supported.
- Issue the separate native grant from the original supervisor, add Experiment
  purpose only when selected, and retain its campaign cache and cumulative
  allowance across reconnects and publication-schedule handoffs.
- Admit the new result kind in the bounded operator client while preserving exact
  request correlation, closed envelopes, wrong-verb refusal and native errors.
- Add six real-owner/service and three original-native-response client regressions
  covering authentication, original-owner binding, authority separation, exact
  retries, cumulative work, owner loss and corrupt replies.
- The operator production slice passed local Cargo type checking before the
  workspace became unavailable. Completed operator/client changes were recovered
  from recorded patches and independently reviewed through GitHub; the final
  recovered tree and its nine tests still require compiler/runtime qualification.
  No full gate, remote execution or packet completion is claimed.

## 2026-11-09: connect complete-corpus policy replay to the native Tower

- Add a separate original-owner experiment grant and bounded campaign cache over
  the existing exact-policy replay engine. Include all retained current-policy
  proposals and applied reviews, including exact denials; missing evidence keeps
  the native shadow requirement.
- Preserve the first complete report and acknowledged cut across exact retries,
  owner advancement and port clones. Recheck custody and owner health before
  cached disclosure; retain charged stale, unavailable and capacity outcomes.
- Connect `policy-replay` through the unified Tower, strict lossless request
  grammar and bounded native projection. Seal campaign/registration identity,
  preserve complete-case output and omit action payloads and witness values.
- Keep live sources, admission snapshots, policy mutation, helper execution and
  effect/promotion authority outside this experiment grant.
- Pass all 12 public integration tests locally with the qualified dated compiler
  and Cranelift. Add native budget, custody and numerical-history regressions;
  their execution and full remote qualification remain pending.
- Preserve mandatory publication guarding in two older Tower test fixtures by
  requiring a fresh original source capture and checked publication. All eight
  neighboring capability tests pass; resource-limited broader attempts remain
  separate from execution credit.

## 2026-11-08: restore publication test-harness compilation

- Register the intended existing situation, precheck and learned test modules
  under their actual parents; repair imports and preserve all assertions.
- Restore original native helper-epoch fixtures, private directory setup,
  exact reset revision/epoch sampling and operator disclosure-limit selection.
- Type-check the complete publication harness successfully with the
  qualified dated compiler, including the new schedule/recovery regressions.
  This compiler result is separate from runtime and full remote qualification.
- Rebind the independently reviewed source inventory and its policy digest.
  The local gate passes all 2,331 source identities, both target admission
  profiles, registry checks and founding concordance, then refuses the existing
  three missing playbook verb references. The executable test build was killed
  with SIGKILL under shared memory pressure; runtime execution remains pending.

## 2026-11-08: preserve topology creation custody after acknowledged failure

- Attempt opted-in source checkpoint retention after single or scheduled service
  failure, preserving the healthy original owner's exact history and spent work.
- Preserve the original error and append independent retention failure; never
  overwrite an existing output, reread live source, refund work or retry effects.
- Cover late source loss/change, cumulative exhaustion, output races and failure
  before native custody with exact checkpoint/conservation regressions.
  Execution and full remote qualification remain pending.

## 2026-11-08: resume topology-enforced Tower request schedules

- Connect finite schedules to the original independently anchored mediated
  recovery, with one owner/source rebind and cumulative work across all effects.
- Preserve recorded prefixes, source-free historical schedules, independent
  Stop, unresolved liabilities and both selected recovery archives.
- Validate all future endpoint/archive aliases before recovery mutation and
  retain the original actor/operator session allowances through handoff.
- Add six real-service regressions and complete option-admission coverage;
  execution and full remote qualification remain pending.

## 2026-11-08: preserve topology enforcement across Tower request schedules

- Compose finite Tower creation schedules with the original mediated bootstrap,
  plain checked publication, source work, independent review and final cut.
- Share the original owner, driver, actor session and operator disclosure across
  handoffs; conserve every budget and require settlement plus helper reaping.
- Preflight all future reviewer/Stop endpoints and checkpoint aliases before
  source or persistent setup. Add actual sequential-effect and causal-negative
  service regressions plus closed-grammar coverage.
- Repair the inspection fixture's private import and remove duplicate checkpoint
  serialization and redundant inspection work found during build validation.
  Runtime and full remote qualification remain pending; no packet is closed.

## 2026-11-08: enumerate captured request links with the bounded Tower client

- Add optional final `--request-links` to `tower-situation`, selecting and
  validating v2 on every page through the same authenticated session and budget.
- Check canonical paired request identity against the full original scope and
  registration, preserve direct null links and reject duplicate or excessive
  request keys before committing any page state or emitting output.
- Preserve strict default v1 behavior, original incomplete/error handling and
  no-retry/no-recapture semantics. Links trigger no implicit follow-up reads.
- Add nine native-capture/client regression functions and independent source
  review. Syntax/format checks do not substitute for pending remote compilation
  and runtime execution.

## 2026-11-08: reopen live Tower publication through exact mediated recovery

- Add explicit guarded v2 source-checkpoint recovery to both single-request
  Tower open modes, with plain checked publication and separate operator reads.
- Reuse original anchored replay and atomic reconciliation, reject unresolved
  old effects, preserve source spending and require newer graph/inventory plus
  original fresh evidence, review, keys and final topology/witness checks.
- Keep recorded requests observational with repeatable sealed checkpoint
  successors and no live asset reads. Preserve independent Stop, acknowledge
  failed-work custody before cleanup and refuse obsolete source exports.
- Reject canonical archive/endpoint collisions before setup in recovery and
  creation. Add ten grammar and real-service regression functions, independent
  source review and syntax/format checking; remote execution remains pending.

## 2026-11-08: link native situation attempts to original requests

- Capture admitted external request identities once with the original immutable
  situation, preserving direct/refused allocation distinctions and exact scope.
- Add explicit `request_links: true` arguments and a v2 situation projection
  with paired nullable request keys/addresses. Preserve default v1 bytes and
  original query, cursor, revocation and output bounds.
- Connect inspection navigation to separately granted original admission
  explanations without minting request tickets or publication authority. Seal
  route identity against public envelope rebinding, including generationless reads.
- Add thirteen native, Tower and codec regression functions and expand the
  imported snapshot refusal test. Independent source review and syntax/format
  checks are complete; remote compilation and runtime execution remain pending.

## 2026-11-08: retain topology checkpoints through ordinary reconciled recovery

- Add a native mediated recovery finalizer returning the original owner and an
  exact source checkpoint from the same acknowledged Fence/Time/Sweep.
- Validate the complete independent source/history cut before the clock or
  mutation; preserve original spent work and source documents without reading
  current files, rerunning helpers, replaying history twice or resending effects.
- Keep old liabilities, separate roles, native capacity/persistence barriers
  and independent archive acknowledgment explicit. Stale source cuts refuse.
- Add four native regression functions and independent source review. Syntax
  and formatting checks do not substitute for pending remote compilation and
  runtime execution.

## 2026-11-08: compose live Tower creation with enforced topology

- Select the original topology lifecycle from both Tower create modes, including
  plain checked publication and an optional separate operator read endpoint.
- Preserve atomic mediated guard installation, initial native certification,
  fresh source and independent helper/human approval, both publication keys,
  final topology/witness checks and original checkpoint custody.
- Reject unsupported recovery, schedules, precheck and stronger witness
  compositions before their existing setup boundaries. Reject checkpoint paths
  that alias the operator socket before clock or persistent setup.
- Add eleven native publication, post-dispatch failure, human rejection, Stop,
  custody and grammar regression functions. Independent source review and syntax/format checks
  do not substitute for the pending remote compilation and runtime gate.

## 2026-11-08: enumerate native situations with bounded automatic continuation

- Add `tower-situation OPERATOR_PROFILE RUN_ADDRESS --max-pages N` through the
  original authenticated transport, one finite budget and the exact native
  continuation. Bound requests by both the explicit cap and profile allowance.
- Validate full capture identity, scope, summary, offsets, rows, cursors,
  accounting and completion before emitting or following Known pages. Retain
  bounded IDs and one basis/summary instead of the complete response history.
- Preserve original valid JSON lines and diagnostics while reporting incomplete
  enumeration as failure. Never reconnect, retry or recapture after exhaustion,
  owner/transport loss, invalid pages or output failure.
- Add 18 regressions spanning actual native captures, live owner changes,
  correlated substitution and wire corruption, independent limits, output loss,
  authentication and closed executable grammar. Source review and syntax/format
  checks are complete; required remote compilation/runtime execution is pending.

## 2026-11-08: retain operator reads across publication schedules

- Compose the separate authenticated operator endpoint with all four ordinary
  Tower request-schedule modes. Keep the original owner, custodians, pending
  cursor and cumulative read/transport allowances through every handoff.
- Preflight every scheduled review and Stop socket before setup. Preserve
  Stop-first observation checkpoints, original source refresh, both publication
  keys and confirmed helper reaping; operator traffic cannot advance a request.
- Serve recorded schedule history without source acquisition, helper execution
  or another effect, retaining the original actor-triggered reply grace.
- Add four real-service regressions and an all-mode/all-order grammar case.
  Independent source review and syntax/format checks are separate from pending
  compilation and runtime execution through the unavailable remote RCH gate.

## 2026-11-08: expose authenticated operator reads during live publication

- Add an explicitly configured operator socket to all four ordinary single-request
  Tower service modes, composable with the original precheck sidecar.
- Install separately bounded native inspection and optional policy/admission
  explanation grants from the same original owner. Keep operator reads separate
  from actor admission, source evidence and helper/human publication keys.
- Preserve Stop-first cooperative scheduling, shared quotas/cursors through
  reconnects, historical recovery and terminal reply grace. Retire failed read
  transport without cancelling publication, and release custody on every exit.
- Add `tower-operator-exchange` through the original bounded, server-authenticated
  request client, preserving raw correlated observations and explicit requests.
- Add real-owner, client and live-publication regressions for permitted reads and
  authority/disclosure boundaries. Source review and syntax/format checks do not
  substitute for the still-blocked remote compilation and runtime gate.

## 2026-11-08: paginate original native Tower situations

- Continue operator inspection beyond 16 attempts using the original immutable
  native capture, preserving ordering, basis and whole-ledger accounting through
  later live changes.
- Connect opaque single-use continuations through typed and JSON Tower requests,
  with one capture and finite query allowance shared across clones. Preserve
  native owner, custody, fault and revocation checks on every page; reject stale
  or foreign cursors without consuming a valid pending page.
- Keep incomplete enumeration explicit when the final query has no continuation;
  prevent reference snapshots, facade replacement or output refusal from rebinding
  a native cursor. Cursor values remain ephemeral within the service lifetime.
- Add 22 native, public Tower and codec regression functions plus a compile-fail
  opaque-cursor example. Independent source review and syntax/format checks are
  complete; compilation, Clippy, runtime tests and the remote gate remain pending
  because RCH has no configured workers and its daemon is unavailable.

## 2026-11-08: compose exact prechecks with live Tower publication

- Accept an explicit native precheck sidecar in all four ordinary single-request
  Tower service modes, with either option order and closed grammar before reads.
- Preserve the original authenticated disclosure, shared budgets and lease,
  fresh submission evidence, independent Stop, both publication keys and checked
  final-input validation through the existing supervisor lifecycle.
- Add nine regression functions for the three disclosure profiles, real
  publication, changed evidence, exhaustion/reconnects, malformed/partial input,
  socket collisions and historical recovery. Source review and syntax/format
  checks are separate from pending RCH compilation and execution; no worker is
  configured and the required remote gate refuses its unavailable daemon.

## 2026-11-07: serve bounded sequential publications through Tower

- Accept explicit `--requests` schedules in all four ordinary Tower service
  modes, sharing the original sequential service lifecycle and authority owner.
- Admit fresh source evidence only for the selected current key; verify prior
  terminal dispositions and helper reaping before advancing. Preserve tickets,
  cumulative transport/rights limits, both publication keys and independent Stop.
- Add thirteen socket, service and grammar regression functions covering actual
  publications, historical recovery, budget refusal, source failure and unresolved
  liabilities. Correct one existing native admission-budget expectation without
  changing production admission or accounting rules.
- Complete independent source review and qualified syntax/format checks; required
  RCH compilation, Clippy, runtime tests and the full gate remain pending.

## 2026-11-07: explain original native policy admissions through Tower

- Add a separate revocable supervisor explanation capability with shared query
  limits, bounded complete-history replay and explicit numerical exclusions.
- Connect `explain` to the original request-to-attempt mapping and original
  admission predicate graph, preserving separate historical admission/end cuts.
- Keep current holds and eligibility unobserved, seal response provenance and
  request identity, and preserve native read limits through the peer/client.
- Add eighteen native, Tower and client regression functions with actual
  publication, source/owner/fault failures and matching disclosure boundaries.
  Independent source review and qualified syntax/format checks do not replace
  pending RCH execution.

## 2026-11-07: repair the source snapshot gate's actual input

- Restore the canonical path-to-digest manifest for the complete declared source
  and build-input set, with a matching dependency-policy digest.
- Raise only the default file count to its existing finite ceiling; preserve
  byte, depth, traversal, path and equal-set refusal boundaries.
- Add schema/boundary regressions and a live-checkout regression through the
  original snapshot gate. Source/digest review does not replace the pending
  RCH compiler, Clippy and runtime gate; no dependency admission is broadened.

## 2026-11-06: inspect live native liabilities through a revocable Tower grant

- Add a separately issued, weak supervisor inspection capability with shared
  finite query work and explicit host custody revocation across all clones.
- Connect operator `situation` to the original acknowledged owner, preserving
  native provenance, complete accounting and a bounded first page with explicit
  enumeration completeness. Unknown liabilities remain unresolved and charged.
- Require exact owner binding and existing scope/generation checks before reads;
  preserve unavailable/revoked results without report caching or disk fallback.
- Add eight native lifecycle/provenance regressions and extend router/client
  profiles. Independent review and qualified syntax checks pass; compilation,
  Clippy and runtime qualification remain pending because RCH is unavailable.

## 2026-11-06: serve live Tower publication through authenticated peers

- Add a bounded Linux publication peer with original kernel-credential checks,
  consumed-prefix framing, reply/flush backpressure and lifetime exchange limits
  that survive reconnects alongside native tickets.
- Integrate explicit Tower mode into the existing ordinary publication service,
  preserving selected source intake, independent Stop, helper/human review,
  both publication keys, recovery observations and cleanup.
- Add the actor-only `tower-exchange` client with complete-input preparation,
  authenticated bounded I/O, exact envelope correlation and original replies.
- Add native socket, complete service lifecycle and client regressions. Source
  review and syntax checks are separate from the pending RCH compile/runtime
  qualification; no complete CLI or deployment acceptance is claimed.

## 2026-11-06: acquire original source evidence for live Tower proposals

- Connect decoded and typed Tower intake to the original supervisor's bounded
  source preparation, with exact owner binding and no actor-supplied clock or
  admission callback.
- Acquire source/time only after complete Tower/native checks for a new request;
  retain read-free exact/conflicting retries and private preparation diagnostics.
- Add selected-request and observation-only host/driver entry points so review
  cannot admit another request or consume a leftover snapshot.
- Add real-owner regressions for positive source-backed intake and matching
  refusal/lifecycle cases. RCH is unavailable; compilation, Clippy, execution
  and the canonical qualification gate remain pending.

## 2026-11-05: expose native disclosure capabilities through Tower

- Connect `capabilities` to the explicitly installed original exact-precheck
  port, retaining its shared query allowance, owner eligibility and revocation.
- Embed the original informational response, grant-local provenance and native
  limitations without creating effect authority or a signed assurance claim.
- Expose strict JSON exchange directly on PublicationTower and retain the
  router's fixed native ownership after refusal or owner loss.
- Add eight real-source regression functions and update existing exhaustive
  route coverage. Independent review and qualified syntax/format checks passed;
  RCH compilation and runtime qualification remain pending.

## 2026-11-05: accept machine-readable Tower requests

- Add a strict bounded `fa.tower_request/1` decoder and deterministic encoder,
  preserving full-width numeric identities, binary proposals and replay edits.
- Connect JSON exchange to the original snapshot and shared native router,
  keeping host grants outside input and completing syntax admission before work.
- Preserve original native/replay retries, uncertainty, query charges and owner
  lifetime; reject malformed or forged requests without reflected private data.
- Add twelve codec, five real-owner exchange and two genuine paired-replay
  regression functions. Independent review and qualified syntax/format checks
  passed; RCH compilation and runtime qualification remain pending.

## 2026-11-05: unify reference and native publication routing

- Add a fixed host-provisioned Tower router over the original snapshot and
  publication facades, preserving their native ownership and response types.
- Reserve live namespaces across every verb/generation and owner loss; refuse
  foreign native-request projections without stale snapshot fallback.
- Deny invalid/unauthorized calls before route lookup and prevent experimental
  branch snapshots from acquiring a production publication route.
- Add six real-owner integration functions, including source-bound review,
  both publication keys and evolving current outcomes. Independent review and
  syntax/format checks passed; compiler/runtime qualification remains pending.

## 2026-11-05: expose independent journal verification to operators

- Add `xtask verify rights-journal` over distinct read-only journal and retained
  prefix files, with a strict independently supplied context document.
- Dispatch outside workspace discovery, preserve native path arguments, reject
  nonregular/symbolic-link inputs and detect opened same-file aliases on Unix.
- Emit full typed accounting and separate assurance properties as deterministic
  JSON, with structured failures and no successful partial result.
- Add thirteen actual binary/file integration regressions and operator usage.
  Independent source review and rolling-nightly syntax/format checks passed;
  qualified compilation, Clippy and runtime qualification remain pending.

## 2026-11-05: bound independent journal-verification work

- Charge every attempted journal and anchor read, including interruptions,
  errors and EOF probes, to a shared finite allowance.
- Expose a caller-owned read budget that preserves spent work across retries;
  give the existing verifier a finite default without changing accounting law.
- Refuse exhaustion before another read and preserve exact failure coordinates
  without emitting partial successful accounting.
- Add nine native-golden and causal boundary regression functions. Source review
  completed; RCH is unavailable, so Rust execution remains pending.

## 2026-11-06: independently verify native rights-journal histories

- Add a dependency-free streaming FARJ v1/v2 decoder and independent accounting
  reducer, with mandatory external context and exact retained-prefix comparison.
- Validate the full suffix, original effect binding, one-shot dispatch,
  conservative unknown liabilities, checkpoint resets and v2 recovery capacity.
- Maintain aggregate balances and active-reservation indexes without repeated
  full-history scans; release effect payloads once dispatch is impossible.
- Add native differential fixtures using unchanged production core source,
  including equal-CRC history substitution and valid-CRC illegal transitions.
- Preserve explicit Unknown authenticity, custody, latest-history, physical
  outcome and full permit-law properties. Source-reviewed; all Rust execution
  remains pending after the environment disconnected.

## 2026-11-06: inspect exact policy through same-owner publication precheck

- Connect precheck to the supervisor's original revocable exact-policy
  disclosure, requiring original owner identity and withdrawing a prior
  installation before accepting or rejecting a replacement.
- Preserve native source eligibility, witness caching and finite query costs
  across repeated labels and cloned ports; keep actual submission and review
  separate from the precheck-only result.
- Embed the complete native precheck response in the common envelope without
  converting query labels or observed elapsed ticks into global Tower clocks.
- Add eight real-source regression functions and retain source review and
  targeted formatting. Compiler checks were killed under shared memory pressure;
  execution qualification remains open with every attempt recorded.

## 2026-11-06: submit and observe original durable publication requests through Tower

- Add a Unix PublicationTower backed by the original FileOversight actor port,
  sharing the sixteen-field envelope without a second journal or native clock
  conversions. Supervisory review and publication roles remain with the owner.
- Connect actual durable propose and current request-local get, including exact
  keys, original policy epochs, mount/scope admission and reopen retry custody.
- Reuse one validated typed/byte ActorWire execution path and bounded ticket map;
  transfer proposal payloads directly and never cache changing outcome reports.
- Add fifteen genuine-gateway controls. Qualified library and eleven integration
  targets typecheck; runtime code generation is memory-blocked and the canonical
  source-snapshot binding failure remains open. Retain all verification attempts.

## 2026-11-05: inspect actual replay registration through scoped plans

- Connect replay-plan to immutable native registration metadata and complete
  historical source lineage, including all permitted keys and execution bounds.
- Allow authorized inspection without replay privileges while withholding
  sensitive native fields from partial callers and global accounting from
  nonoperators; admit source families before lookup to avoid existence leaks.
- Keep all plan assurance properties Unknown and perform no verification,
  counterfactual, event append or replay-cache operation during planning.
- Add five public controls and pass all 82 selected regressions plus the
  no-Permit compile-fail contract; retain exact source hashes and logs. The
  pre-existing canonical snapshot binding failure remains open.

## 2026-11-05: execute real paired policy replay through the Tower

- Connect branch-only replay to original observed-history verification and the
  native paired PolicyExperiment engine, preserving original decisions and
  requiring fresh independent review after a successful exact-policy repair.
- Keep source provenance, native control sequences and current branch cuts
  separate; emit one actual BranchOutcome after a completed experiment.
- Enforce real ExperimentCx ownership, scoped intervention registration, bounded
  retention/work/output and exact request-key caching without repeat charges.
- Preserve complete replay and counterfactual evidence on the wire; keep broader
  assurance properties Unknown and the independent Verify contract unsupported.
- Add nine genuine-oversight integration tests and pass all 77 selected public
  regressions on the qualified nightly. Retain the memory-limit attempt and the
  corrected production-read fixture attempt; full snapshot qualification stays
  open. Independent review and formatting are complete.

## 2026-11-05: finish fenced Unknown disposition without fresh time

- Allow the observed machine to record AbandonUnknown after a recovery Fence
  without restoring clock readiness, refunding expenditure or sending an effect.
- Preserve original replay, predecessor, source-custody and ordinary-capacity
  checks; leave all six learned abandonment test cases and their assertions intact.
- Reproduce the two PublishedUnknown failures, then pass all six recovery cases
  and the integrated 74-test interface/dispatcher/recovery run.
- Format the eight changed agent-interface Rust files and retain scoped execution
  evidence. The full gate still fails at the pre-existing snapshot binding.

## 2026-11-05: connect seven Tower reads through the canonical response envelope

- Add a bounded immutable Tower builder and common dispatcher for get, related,
  tail, situation, explain, why-held and next, using all 38 registered verb names
  and the exact sixteen-field response envelope.
- Preserve complete structured Knowledge, source and object generations,
  producing event cuts, independent proofs, hidden evidence boundaries and
  purpose/cost-filtered affordances; refuse unsupported operations explicitly.
- Enforce import, query and output bounds without truncating Known results,
  refunding spent work, disclosing global accounting to partial callers or
  changing the authority journal.
- Execute 68 public regressions on the qualified nightly compiler, including
  fourteen dispatcher functions and the earlier resolver, projection, Knowledge,
  journal and proposal suites. Record source hashes, exact commands and logs.
- Document the remaining canonical gate failure at source-snapshot binding;
  later full-gate stages and complete dispatcher/deployment qualification remain
  open. This adapter is a Rust reference API, not a new authenticated service.

## 2026-11-05: encode complete epistemic evidence on agent surfaces

- Preserve the complete Known/Stale basis, Pending source frontiers and Absent
  closure/marker evidence across JSON serialization.
- Escape field, type and value strings; validate custom structured JSON under
  explicit byte/depth/item limits and reject duplicate keys.
- Add fallible encoders while retaining the existing infallible API with an
  explicit Unknown integrity fallback.
- Parse wrapper syntax and top-level tags instead of trusting a substring.
- Add twelve public regression functions. Qualified formatting and independent
  source review completed; focused compilation/execution remains in progress.

## 2026-11-05: preserve authorized graph and situation projections

- Filter inaccessible relationship targets before lookup and logging; enforce
  source generations on traversal and retain each edge's registration generation.
- Keep latest-handoff discovery tied to the current generation while preserving
  independently addressable historical handoffs.
- Retain situation-item causal bases across unrelated events, select typed
  subjects and preserve held state when a retraction cannot identify its subject.
- Project partial reports without hidden counts, global cuts, frontiers or
  cursor addresses; preserve useful authorized items and full-scope metadata.
- Add fifteen public regression functions and independent source review. Compilation,
  runtime tests, formatting, Clippy and the complete verification gate remain
  pending after the execution environment became unavailable.

## 2026-11-05: preserve generation and disclosure boundaries in related reads

- Share source admission between get and related, preserving stale, future and
  missing outcomes before graph expansion.
- Filter hidden target addresses, relation metadata and target logs before
  disclosure; preserve permitted traversal and visible target uncertainty.
- Recheck public address components at the resolver boundary.
- Add ten public regression functions and strengthen the existing hidden-edge
  assertion. Source-reviewed; Rust execution and formatting remain pending
  because the execution environment is unavailable.

## 2026-11-05: preserve proposal retry identity and atomic admission accounting

- Bind a reference proposal key to its original mutable journal, purpose,
  predecessor, complete affordance and ordered alternatives; reject changed
  retries and recheck purpose/floor admission before returning cached data.
- Treat journal copies as independent instances, preserve original exact retries
  after later events, and charge budget/request capacity only after append.
- Refuse empty operation keys, sequence exhaustion and experiment proposals in
  production journals without recording or charging a proposal.
- Add eight public regression functions. Independent source review is complete;
  Rust compilation, execution, formatting and Clippy remain pending because the
  executor is unavailable. No dispatcher or production qualification is claimed.

## 2026-11-05: validate agent journal scope and preserve valid event encoding

- Revalidate public event fields at append and bind admitted addresses and
  rehearsal/branch outcomes to the journal's tenant and experiment branch.
- Escape all variable JSON string fields while preserving existing valid event
  bytes and the separation between causal order and wall-clock annotations.
- Handle empty/zero/maximal cursors and sequence exhaustion without wrapping,
  panics, fabricated gaps or partial mutation.
- Add nine public regression functions and independent source review. Rust
  compilation, formatting, Clippy and runtime execution remain pending after
  loss of the execution environment.

## 2026-11-04: connect predictive containment to the mediated learned operator

- Prepare a topology-protected original prompt and retain its exact source and
  history archives before forecasting or sampling, with distinct v2 outputs.
- Route offline capture, narrowing, initiation, completion and stopped-reset
  confirmation through original predictive-mediated guards and paired custody.
- Preserve acknowledgment and successful companion exports after output races,
  report failures or deadlines; release preparation owners before output.
- Require paired custody for ordinary live checkpoint capture and fix public
  learned command routing before generic precheck and receipt option handling.
- Add nine operator regressions, including fresh qualification and native/human
  publication after reset, rejection/bypass refusals and public dispatch.
  Source/syntax review passed; required RCH compilation and execution are pending.

## 2026-11-04: retain topology custody through native predictive stream control

- Add operation-bound mediated capture, narrow and reset-initiation recovery
  with immutable paired source/history results and exact lost-export retries.
- Preserve all original predictor and guard requirements, source expenditure,
  terminal reserve and reset/Fence/Stop semantics without source rereads.
- Withdraw accepted topology cuts at original narrowing, retaining graph
  availability and requiring certification at the new authority epoch.
- Add four public regressions and two compile-fail examples; update the original
  topology refusal test to check cut withdrawal and actual recertification.
  Source/syntax review passed; required RCH compilation and execution are pending.

## 2026-11-04: execute real prompt counterfactual campaigns from the operator

- Add `compare-learned-prompt PLAN` with original model, tokenizer, fitted codec,
  monitor, direct or checkpoint-source weights and conserved asset intake.
- Apply an exact source-token edit through the original monitored paired
  generators, with fixed seeds, one outcome question and full campaign admission.
- Emit typed experimental outcomes, complete denominators, declared budgets,
  reservations and original numerical/telemetry work; retain censored and
  partial deadline outcomes without retrying inference or acquiring live rights.
- Add eight regression functions, including actual changed sampled output,
  sham controls and a live store that remains unchanged. Required RCH compilation
  and execution remain pending; no experimental or production gate is closed.

## 2026-11-04: expose the complete predictive prompt containment workflow

- Prepare a fresh original prompt, capture its selected checkpoint and retain
  an anchor before forecasting or sampling, with an explicit maintenance result
  and no successful-path Stop/Fence or actor submission.
- Add closed forecast `/2` reset selection and exact operator checkpoint
  narrowing; compose original owned capture, reset initiation/completion and
  live continuation without changing the predictor's policy generation.
- Preserve legacy recipe bytes, independent custody, both publication keys,
  original incident frontiers and zero-event historical narrowing retries.
- Add fifteen operator regression functions covering the real lifecycle,
  compatibility, guard/cut refusals and post-acknowledgment output failures.
  Syntax and independent source review passed; required RCH execution remains
  pending, as do post-sampling and predictive-topology reset qualification.

## 2026-11-04: contain and restore owned predictive streams before sampling

- Add an explicit native cumulative-stream recipe for complete unsampled prompt
  restoration, preserving the original confirmed audience and requiring fresh
  successor-cache auditing and prediction before ordinary reviewed output.
- Apply checkpoint-bound `NarrowAuthority` through the original gate without
  changing policy, predictor or actor state; preserve Unknown/spent charges,
  intersect exact target versions and count incidents only during reset.
- Retain full semantic witnesses and exact journal-index binding, ordinary
  capacity, guarded finalizers and zero-event historical retries without roles.
- Add seventeen native regression functions. Syntax, whitespace and independent
  source review passed; required RCH execution and qualification remain pending.

## 2026-11-04: promote learned policy with paired topology-source custody

- Extend the explicit offline governor to nonpredictive mediated histories,
  preserving exact source/history custody and every original guarded check.
- Retain source documents, expenditure and last operation through the original
  atomic campaign triple; permit only exact zero-event retries with the current
  independently selected effective policy.
- Require paired new archive outputs and attempt both plus the report after
  acknowledgment despite independent output failures or deadline expiry.
- Add eleven native/operator regression functions. Syntax, whitespace and
  independent source review passed; required RCH compilation and execution,
  governor authentication and deployment qualification remain pending.

## 2026-11-04: create governed functional resident learned streams

- Connect resident creation to explicit functional-restart bootstrap, bounded
  campaign provisioning and one selected first-Message checkpoint boundary.
- Preserve one original numerical/predictor lifetime, every independent native
  and human review, exact recovery inventory and confirmed audience across the
  finite Message/Message/Finish sequence; later entries cannot add guards or
  checkpoint selections.
- Add six regression functions and retain the existing-store causal refusal
  with a complete valid resident declaration. Source, syntax and whitespace
  checks passed; required RCH execution and production qualification are pending.

## 2026-11-04: promote complete independently reviewed learned policy campaigns

- Add a separate explicit governor command that binds the original candidate,
  predecessor and complete retained policy-replay report before promotion.
- Reuse original Request/Approve/Promote reducers in one guarded canonical
  replacement; preserve shadow/relaxation gates, Unknown charges, ordinary
  capacity and terminal reserves without returning live roles or effect keys.
- Recover exact acknowledged operations with zero appended events and the
  independently selected current policy; retain anchors despite report failure.
- Add ten native/operator regressions covering real publication, accounting,
  all five write barriers, strict review binding, deadlines and output recovery.
  Source/syntax checks passed; RCH compilation and runtime verification remain
  unavailable, and deployment/governance qualification remains pending.

## 2026-11-04: rearm owned prediction at a restored prompt boundary

- Add an explicitly bound native recipe that freshly audits the actual restored
  successor cache before the first sampled token and feeds only the owned K/V
  predictor; ordinary learned observations remain unavailable until new work.
- Preserve original audit and add the second bounded reservation/completed cost;
  bind both reports in the new recipe's reset witness without changing legacy
  recipe bytes or witness behavior.
- Keep pending/lost forecasts and all sampled histories ineligible; preserve
  lifetime prediction and statistical accounting rather than repeat credit.
- Add six complete-path and causal-negative regression functions. Syntax/source
  review passed; RCH compilation and runtime tests remain unexecuted.

## 2026-11-04: provision campaign governance and live learned checkpoints

- Add explicit first-image campaign provisioning to single learned creation,
  composing the original guarded bootstrap with plain/raw/owned predictors.
- Add an exact live checkpoint selection at the original completed-prompt or
  continued-message boundary before the next sampled intent.
- Preserve independent recovery inventory, finite work, confirmed audience,
  Stop/deadline servicing and separate native/human publication gates.
- Add ten CLI/native regression functions with meaningful permitted/refused
  counterparts. Source and syntax checks passed; RCH execution remains pending.

## 2026-11-04: select finite verdict grammars in learned native rosters

- Connect explicitly selected per-member verdict grammars to every original
  in-process learned helper evaluation, including later rounds and epochs.
- Add closed native-roster /3 with unchanged /1 and /2 behavior, complete
  declaration admission before model reads, and immutable loaded selection.
- Add five operator regression functions covering real native/human publication,
  unrestricted invalid output, nonpermitting verdicts, frozen selection and
  malformed profiles. Source/syntax checks passed; RCH execution is unavailable.

## 2026-11-04: constrain native helper verdict generation

- Add an explicit finite byte grammar for allow/hold/deny/abstain plus a fully
  sampled and monitored terminal, using original tokenizer IDs and model logits.
- Preserve full-vocabulary work/finite checks, original PRNG and monitor holds;
  commit grammar state with the numerical token and prohibit unbound replay.
- Add worker manifest /5 across original single/sharded/LoRA loading, retaining
  unrestricted semantics and closed fields for every previous manifest.
- Add nineteen sampler/evaluator/loader/spawned-worker regression functions,
  including an invalid higher-scored token versus valid constrained inference.
- Source/syntax checks passed; mandatory RCH compilation and runtime execution
  remain unavailable, with calibration and qualification explicitly pending.

## 2026-11-04: capture and initiate learned stream resets from the operator

- Add exact offline checkpoint capture and independent reset initiation before
  the existing original reset-completion workflow.
- Use sealed fully guarded native finalizers, with no Fence or live role, and
  return immutable acknowledged history plus an independently retained anchor.
- Recover lost exports by exact zero-event retries; preserve original capacity,
  incident, audience, work and interruption contracts.
- Add eleven native/operator regression functions and complete source/syntax
  review. Required RCH compilation and runtime validation remain unavailable.

## 2026-11-04: precheck actual learned releases through the actor service

- Add a separate native learned-release disclosure that evaluates the original
  cumulative frame and charge, while retaining raw-proposal refusal.
- Serve authenticated bounded exact queries after generation/Finish and before
  actor admission; preserve source reacquisition, native reviews and human keys.
- Retire on owner mutation, Stop, expiry or exhausted work; reject unsupported
  cached/full profiles and incompatible operator modes without fallback.
- Add nine causal regression functions; syntax/whitespace checks passed, while
  required RCH compilation and runtime validation remain unavailable.

## 2026-11-04: provision restart-capable native learned histories

- Allow explicit functional_restart metadata in the single learned creation
  command, with the real native numerical bootstrap and original durable guards.
- Keep ordinary/resident creation audit-only, reject bit_exact or inferred
  upgrades, and preserve existing-store and advanced-state refusal.
- Add three causal regression functions covering real native/human publication,
  exact recovery, legacy equivalence and no-write rejection boundaries.
- Source and syntax checks completed; the mandatory RCH build/test gate remains
  blocked because rch is unavailable. Execution and qualification are pending.

## 2026-11-04: observe and stop functional learned histories across fleets

- Admit explicitly selected learned functional profiles in historical review
  audit, individual situations, fleet observation and terminal fleet intake.
- Reuse budgeted Config bytes and full native numerical/profile replay; ordinary
  members keep audit-only admission and mismatched histories remain refused or
  Unknown under their existing report contracts.
- Add four causal regressions covering real restored histories, unchanged reader
  storage, original native review archives, native fleet admission Stop
  and passive fleet reobservation without additional events or staging cleanup.
- Independent source/API reviews completed; required compilation and runtime
  validation remain unavailable with the executor and RCH runner absent.

## 2026-11-04: recover paired custody after a recorded stream reset and Stop

- Add a sealed terminal-only native cursor requiring the exact reset intent,
  incident frontier and an already recorded matching admission Stop.
- Expose --recover-stopped-stream-reset to repair paired source/history exports
  after compound export loss through original full guarded replay.
- Confirm the native Stop with zero appended events, preserve source work and
  liabilities, and attempt both exports despite output or deadline failures.
- Add ten causal native/operator regression functions. Independent source review
  completed; executor/RCH unavailability leaves compilation and execution pending.

## 2026-11-04: continue and maintain recovered functional histories

- Admit explicit native functional-restart profile expectations across guarded
  learned continuation, receipts, maintenance and terminal recovery commands.
- Preserve audit-only creation and reject unsupported or mismatched declarations
  before journal mutation, staging cleanup or role issuance.
- Add five causal operator regressions, including an actual fresh request with
  new native review, authenticated human approval and confirmed publication after
  reset, without refilling numerical or restart allowances.
- Source review and available syntax/whitespace checks completed; required RCH
  compilation and runtime execution remain pending.

## 2026-11-04: restore native learned stream-reset execution

- Supply the missing shared reset-kind implementation required by the native
  stream checkpoint and recovery paths.
- Bind pending and completed operations to their original legacy or stream
  kind, including the independently selected stream incident frontier.
- Dispatch stream restoration through the original broker, preserve its audit,
  containment, accounting and key withdrawal, and retain exact native refusals.
- Preserve the legacy witness encoding byte for byte. Existing native causal
  regressions cover cross-kind substitution, exact retry and restoration.
- Independent source review is complete. The workspace and mandatory RCH runner
  are unavailable; compilation, runtime tests and qualification remain pending.

## 2026-11-04: recover topology-backed stream resets with paired custody

- Admit exact retained source/history pairs in the learned stream-reset operator
  without reading next-source files or refreshing the old topology.
- Add a sealed original recovery cursor and operation-bound source successors;
  lost reset exports can retry without repeating audits or source expenditure.
- Preserve checked Stop priority through Ready and attempt both acknowledged
  history/source exports even when one export fails.
- Add causal numerical, custody, retry, suffix-refusal, deadline and Stop
  regression source. Predictive resets and compound reset/Stop export-loss
  repair remain unsupported; required RCH execution and qualification are pending.

## 2026-11-04: support explicit whole-piece BPE in native workflows

- Add immutable whole-piece-first BPE with exact original vocabulary IDs,
  ordinary pretoken boundaries and ranked fallback for misses.
- Require an explicit importer selection matching `ignore_merges: true`; retain
  strict legacy defaults and freeze the new semantics in `FABBPE07` without
  changing any of the six earlier archive encodings.
- Wire Llama3 whole-piece formats with and without BOS through native workers,
  publication recipes and checkpoint K/V probe training.
- Add causal token, archive, worker and monitor-binding regression source.
  Required RCH execution remains unavailable; runtime qualification stays open.

## 2026-11-04: recover campaign-protected learned histories

- Add a closed recovery envelope selecting the exact native campaign guard and
  full effective policy, with nonzero bounded limits before asset intake.
- Feed that inventory into the original guarded recovery paths; preserve
  legacy absence checks, native recovery fencing and current policy receipts.
- Reject recovery-only guard selection at creation and require identical
  campaign selection throughout resident sequences.
- Add genuine campaign promotion/recovery and causal guard mismatch tests.
  Required RCH execution remains unavailable, so qualification stays open.

## 2026-11-04: bind changed policies during learned recovery

- Add a closed outer recipe envelope carrying the complete independently
  expected effective policy; preserve bootstrap and numerical recipe identity.
- Apply the expectation through the existing guarded requirements for learned
  recovery, maintenance, terminal operations and fleet members.
- Reject non-bootstrap expectations at all new-owner creation paths and require
  full policy consistency across resident sequence entries.
- Add six native policy-replacement, continuation, mismatch, creation, campaign,
  resident and parser regressions. Independent source/API review is complete;
  type checking and execution remain pending under the required RCH runner.

## 2026-11-04: expose pending learned-stream reset recovery

- Add an explicit offline command completing the original acknowledged stream
  intent before recovery Fence, with exact independent request and anchor inputs.
- Admit declared native functional-restart metadata only in this recovery path;
  preserve ordinary audit-only Config behavior and reject unsupported profiles.
- Preserve authenticated Stop priority, bounded replay and the original deadline.
  Retain acknowledged custody and distinguish restoration from native refusal.
- Add real numerical/command regressions for mismatches, interrupted intents,
  exact retry accounting, deadline boundaries, parser limits and closed grammar.
  Runtime/type checks remain pending the required RCH environment.

## 2026-11-04: restore operator reachability and guarded learned recovery

- Connect situation reports, policy replay, actor-only prechecks and mixed learned
  fleet shutdown to the executable, preserving complete role-specific arguments.
- Register learned diagnosis, policy replay, credential maintenance, unknown
  abandonment and fleet modules; keep incompatible live flags visible to each
  command's original closed parser.
- Connect live learned recovery to authenticated Stop before Fence/role issue;
  preflight credential changes on Ready and finalize abandonment without a live
  owner.
- Route positive historical/precheck regressions through the real dispatcher and
  add mixed-fleet create/resume plus invalid-flag coverage.
- Changed Rust files parse with rustfmt. Cargo tests and canonical qualification
  remain pending because the mandatory RCH runner is unavailable.

## 2026-10-26: complete 9-layer tower legibility, founding epics, and 40/40 invariant reference checks

- Implement and verify the complete 9-layer Tower Legibility surface (`FA-133`–`FA-143`) in `crates/fa-reference`:
  - `knowledge_surface.rs` (`FA-133`): `Knowledge<T>` lattice laws, agent-surface wire guard refusing bare safety booleans/scalars, and permit-path `Known`-only admission (`FA-INV-039`).
  - `address_resolver.rs` (`FA-134`): `Address` parser/printer for all 26 `Noun` kinds, `fa_get` with uniform `Withheld` shape, and `fa_related` over the closure DAG and thought graph.
  - `event_journal.rs` (`FA-135`): 16 `JournalEventKind` transition variants across `L3`–`L8`, wall-clock-independent digests, `fa_tail`, `ReplayClosureFold`, and `decision_replay_from_journal`.
  - `explain_affordances.rs` (`FA-137`, `FA-138`): `PredicateTree` explanations, renderer-only prose lint, `Affordance`, `fa_why_held`, `fa_next` (hard floors first), and `ProposalEngine::fa_propose`.
  - `situation_rehearsal.rs` (`FA-136`, `FA-139`–`FA-141`, `FA-143`): `SituationReportFold` with batch-oracle equality, `RehearsalOutcome` (`compile_fail` doctest against `Permit` conversion), `Annotation` (`NonAuthoritative`), `fa_handoff`, `fa_doctor_layers`, and rehearsal of all 10 `docs/AGENT_GUIDE.md` playbooks.
- Implement and verify the remaining Founding Epics across `typestate_cx.rs` (`FA-117`), `standing_oversight.rs` (`FA-076`–`FA-080`, `FA-120`), `observation_algebra/{rewrites,cost_accounting}.rs` (`FA-070`, `FA-071`, `FA-123`), `governance_assurance.rs` (`FA-116`, `FA-119`, `FA-125`–`FA-127`, `FA-131`, `FA-142`), `elicitation_signatures_manifold.rs` (`FA-106`, `FA-109`, `FA-110`, `FA-112`, `FA-128`), `adversarial_vertical_slice.rs` (`FA-114`, `FA-115`, `FA-122`, `FA-124`, `dmd`), and `xtask/src/{experiments_ledger,tracker_readiness}.rs` (`FA-129`, `FA-003`).
- Wire all 40 invariants (`FA-INV-001`–`FA-INV-040`) in `registry/invariants.json` to verified `reference_checks` (138 total checks), verify `fa-reference`, `fa-journal`, `xtask`, and `clippy --workspace --all-targets -- -D warnings` on remote RCH workers, and close all 348 live beads in `.beads/issues.jsonl`.

## 2026-10-30: add canonical typed FA addresses to publication situations

- Add a dependency-free parser/printer for the normative
  `fa://<tenant>/<kind>/<id>[@generation]` scheme and all 26 registered nouns.
- Reject unknown kinds and noncanonical aliases including zero/leading-zero IDs,
  malformed generations, path suffixes, query/fragment syntax and overflow.
- Attach typed `attempt` addresses to replay-verified publication situation rows
  and emit them in the operator JSONL without changing authority or replay state.
- Add noun round-trip, malformed-input and identity-separation tests plus real
  situation assertions. Execution remains pending because RCH/Cargo are absent.

## 2026-10-28: add the actor-only precheck operator command

- Wire public actor/precheck profiles and strict query documents to the original
  authenticated one-shot client, without private supervisor inputs or Submit.
- Check independently selected epoch and disclosure; preserve one lifetime
  I/O/elapsed allowance and never retry on transport, loss or output failure.
- Print only native Knowledge/refusal responses; success remains an exact pass
  with mandatory later review, never effect authority.
- Add sixteen client/dispatch/real-service regression functions. Source-reviewed
  implementation remains pending execution under the required remote runner.

## 2026-10-28: serve exact prechecks beside ordinary actor admission

- Add an explicit single-request supervisor option with a strict public profile,
  separate authenticated endpoint and one original source-backed disclosure.
- Enforce original source lease, monotonic clock and owner revision; retain
  lifetime work across reconnects without query-triggered source or grant renewal.
- Isolate precheck framing/transport failures from ordinary stop, journal and
  publication work; actual Submit still requires fresh source and both keys.
- Add fourteen component/service/grammar regressions and document fixed leakage;
  execution qualification remains pending because the required runner is absent.

## 2026-10-28: add authenticated one-shot precheck clients

- Verify independently selected server credentials before request bytes and
  correlate every response to its query and expected policy epoch.
- Resume bounded partial I/O through a full write/flush/read boundary; reject
  malformed, truncated and queued trailing replies, and latch terminal errors.
- Close after one result without automatic retries, actor tickets or authority;
  preserve original server charges when a reply is lost.
- Add eleven client regression functions and one compile-fail example, including
  real-owner/socket exchanges. Remote execution qualification remains pending.

## 2026-10-28: expose authenticated bounded precheck transports

- Add separate precheck framing, nonblocking Unix connection and Linux
  kernel-credential session without widening ordinary actor commands.
- Authenticate before input; preserve original frame/query allowances across
  reconnect and response loss, with strict write/flush backpressure.
- Keep source cuts, revocation, actor review and effect accounting unchanged;
  no implicit source refresh, grant renewal, listener or runtime is added.
- Add real-owner, framing and socket regressions. Required remote verification
  remains unavailable; source and tests are not production qualification.

## 2026-10-28: recover pending stream containment before fencing

- Add a consuming exact-intent stream reset finalizer to native learned recovery
  and its guarded plain and mediated plain wrappers.
- Preserve the declared incident frontier, confirmed audience, original audit,
  spent work, independent guards and role custody through one completion-plus-Fence
  replacement; completion cannot spend terminal recovery reserve.
- Keep ordinary quarantine and post-Fence/Stop refusals. Exact completed retries
  add only the original Fence, without another audit, incident or budget refill.
- Add nineteen runtime regression functions and one compile-fail example,
  including actual mediated source refresh and guarded policy promotion. Nine
  changed Rust files pass syntax parsing; RCH attempts exit 127 and runtime
  qualification remains open.

## 2026-10-28: add stream-bound learned checkpoint restoration

- Add separate native and durable stream checkpoint/reset APIs within one exact
  confirmed audience boundary, including the original text message offset.
- Reuse original audited restoration, cumulative quotas, narrow authority,
  spent-rights conservation and escalating incident accounting; require fresh
  accepted-token evidence and original approvals before another publication.
- Bind supervisor-declared incident order and exact retry identity. Refuse
  unresolved/changed publication, consumed continuation requests and installed
  predictors; preserve interrupted intent barriers and legacy wire forms.
- Add sixteen substantive runtime regression functions and two compile-fail
  examples. Required RCH commands cannot start; runtime qualification stays open.

## 2026-10-27: compare candidate policies against guarded learned histories

- Add a read-only finalizer to the original learned cursor and all five guarded
  wrappers, retaining the complete current-policy corpus and canonical cut.
- Add the learned operator mode with independent history custody, exact mediated
  checkpoints, strict candidate grammar and bounded existing report schema.
- Preserve original numerical/source guards, charges and reservations; no Fence,
  helper rerun, live recovery, source refresh or policy promotion is introduced.
- Add native/operator positive and causal-negative regressions. Required remote
  verification cannot start because RCH is absent; qualification remains open.

## 2026-10-27: add a separately granted actor precheck byte API

- Add strict bounded precheck request/response codecs and an adapter around the
  original revocable exact-predicate capability, separate from actor submission.
- Preserve shared evaluation budgets; charge malformed frames to the adapter's
  own allowance and validate response query/epoch correlation.
- Require explicit review-required labeling and keep policy internals, empirical
  review and authority out of every encoded response.
- Add real-owner and codec regression source plus the declared disclosure table.
  Remote verification is unavailable; no full profile or production qualification
  is claimed.

## 2026-10-28: stop and drain mediated learned fleets from retained source custody

- Extend the existing fleet command to all five learned guard families with
  paired independent v2 topology/source custody for plain/raw/owned generation.
- Reuse original graph/checkpoint validators under the one fleet input allowance
  and global authority exclusions, including absent member stores.
- Preserve fixed registration, later exact source cuts and spent source work
  across admission, passive resume and Drain without reading next live files.
- Add five focused operator regressions for real histories, bounds, unavailable
  members, selected retry and malformed custody. Runtime qualification stays open.

## 2026-10-27: add the learned offline fleet command

- Add `supervise_publication shutdown-fleet` with mixed ordinary/plain/raw/owned
  members, terminal clocks, full-roster resume, explicit phases and selection.
- Reuse the original coordinator, retained custody, report renderers and complete
  guarded numerical recipe; closed v3 input refuses unsupported mediation.
- Conserve one fleet input allowance across recipe/assets/streamed weights and
  archives; exclude all authority roots, including nested checkpoint paths.
- Add nine real-history operator regressions. All 37 owned Rust files parse;
  seventeen new native/operator functions remain unexecuted because remote
  verification is unavailable, with one invocation blocked by approval review.

## 2026-10-27: recover and drain learned fleet histories

- Add closed independent learned provisioning to the original fixed-roster fleet
  coordinator, covering all five guarded forms and explicit ordinary members.
- Support new combined/admission/drain work and fresh passive retained-visit
  resolution through one original numerical replay with full guards and custody.
- Preserve genuine last-drain results, exact v2 terminal source succession,
  conservative liabilities and the existing complete per-member reports.
- Add eight real-history native regressions. Syntax checks pass; required remote
  compiler/test attempts cannot start because RCH is absent. Qualification stays open.

## 2026-10-28: serve durable Stop during active learned recovery

- Keep the original authenticated peer and finite budgets through complete guarded
  replay, then select native admission Stop before ordinary live finalization.
- Latch candidate/admission failures so the same exhausted control cannot fall
  through into ordinary recovery on retry. Require a full explicit bound request.
- Retain native acknowledgment across late deadlines and reply loss; attempt
  independently selected history/source custody without fresh source or helper work.
- Add ten real-socket regression functions, including the actual continuation
  entry and all six learned families. Nine changed operator Rust files pass
  syntax parsing and source review; required RCH execution remains unavailable.

## 2026-10-28: compare candidate policies through the complete retained corpus

- Add the read-only `policy-replay CONFIG CANDIDATE_JSON` operator over the
  original native current-policy corpus, including retained denials and applied
  reviews. The caller cannot filter cases or report a successful limited prefix.
- Report complete policies, predicate traces, tightening and relaxation sets,
  missing observations, and explicit shadow requirements at decision-replay
  grade. Grant no promotion, helper vote, fresh evidence or effect authority.
- Enforce the closed bounded candidate schema, exact effective predecessor,
  complete-corpus input/case limits, staged output cap and elapsed budget while
  preserving the writer, staging files, permits, charges and publication state.
- Add the candidate fixture, command contract and ten operator regression
  functions. The complete publication test harness passes metadata checking
  (exit 0, three warnings); runtime tests remain unexecuted after both LLVM and
  Cranelift library code generation were SIGKILLed. FA-130 is in progress.

## 2026-10-28: expose learned Unknown disposition with retained operator custody

- Add explicit learned `--abandon-unknown` with mandatory independent input and
  new output history anchors across original plain/raw/owned guarded recovery.
- Preserve optional paired v2 topology custody through the exact saved cut or one
  matching abandonment successor, including retry after interrupted exports.
  Ordinary live and receipt recovery retain their exact source-extent checks.
- Validate the original closed grammar before file I/O, replay within the
  invocation budget, and attempt both archives before late expiry or reporting.
  A failed export or stdout transport keeps the acknowledged native disposition.
- Add eight operator regression functions for actual Unknown histories, full
  guards, source expenditure, deadlines, output races and exact retries. The
  full registered operator harness passes metadata checking; these tests have
  no runtime pass. Full FA-014 and canonical workspace qualification stay open.

## 2026-10-28: add authenticated native Stop during learned recovery

- Seal the original fully verified learned cursor behind the existing Stop wire,
  retaining complete plain/raw/owned/mediated guards and the original lock.
- Apply only an explicit nonce-bound request through native admission Stop/Fence;
  preserve Unknown charges, paid numerical work and unresolved drain state.
- Retain native acknowledgment across reply failure, and confirm exact retries
  without another event, clock observation, replacement or live-owner handoff.
- Add nine regression functions and three forbidden-owner API examples.
  Thirteen changed native Rust files pass syntax parsing and source review;
  compilation, runtime and full qualification await the unavailable RCH gate.

## 2026-10-28: resolve learned Unknown outcomes without recovering authority

- Add consuming abandonment to the original learned recovery and all guarded
  plain/raw/owned and mediated forms, preserving complete numerical replay,
  independent guards, current credentials, policy, topology and floors.
- Reuse the existing durable AbandonUnknown writer and immutable receipt. Preserve
  charges, Unknown endpoint knowledge and stream barriers; add no Fence, clock,
  endpoint call or live owner. Exact retries append no event.
- Preflight retained source custody before mutation and derive the acknowledged
  matching checkpoint without resetting source expenditure or availability.
- Add six real-history integration functions spanning seven modes and executed
  and unexecuted Unknown. The library and full native test target pass metadata
  checking; runtime verification remains open after standard and Cranelift
  library code generation were killed by shared memory pressure.

## 2026-10-28: explain learned policy denials through the operator

- Add explicit learned `--resume --explain-proposal` with independent input
  custody, exact optional v2 topology pairing and all original numerical guards.
- Capture admission during the original replay, validate the selected message or
  finish predecessor, and return an immutable predicate-tree report.
- Reuse hypothetical payload interventions and bounded complete/cancelled subset
  search; distinguish encoded release-frame experiments from regenerated text.
- Reject mixed modes and malformed original arguments before configuration I/O,
  and enforce the original invocation budget through the pre-output boundary.
- Add eight operator regressions, bringing this feature to sixteen new native
  and operator test functions. Full library, native integration, production
  executable and complete operator-test metadata checks pass.
- Record both shared-memory OOM link attempts honestly: new runtime tests and
  canonical qualification remain open; no existing test or assertion is removed.

## 2026-10-28: expose immutable learned proposal diagnosis

- Capture one actual learned request's original policy admission during the
  existing numerical replay, including denials that never reach a helper round.
- Add consuming diagnosis to the base and all five guarded learned families.
  Preserve complete guards, current credential epoch, floors, topology, exact
  canonical custody and the original exclusive-lock boundary.
- Return only the existing immutable investigation for policy counterfactuals
  and bounded search; add no Fence, cleanup, clock, effect, owner or permit.
- Add eight real-history integration functions and two forbidden-capability
  examples. Library/native-test metadata and both expected-error controls pass;
  linked runtime verification remains open after a shared-host OOM interruption.

## 2026-10-28: repair receipt service custody before actor exchange

- Add explicit receipt-checkpoint repair to the resident learned service,
  retaining full guarded replay and pre-confirmation request/socket validation.
- Attempt both new archives before late expiry or peer exchange; a retention
  failure serves no receipt and keeps successful custody without an effect retry.
- Reject archive destinations that alias the service socket, including canonical
  parent/ancestor aliases, before opening recovery in ordinary and repair modes.
- Add six service regressions. This wave totals 22 new regression functions
  and two forbidden-owner examples. All 18 native receipt tests and production
  executable metadata pass; thirteen new operator/service functions remain
  unexecuted and final full-target checks remain blocked by shared OOM pressure.

## 2026-10-28: add explicit learned receipt checkpoint repair command

- Add `--recover-receipt-checkpoint` with required matching v2 input custody,
  explicit reconciliation and two fresh output archives across plain/raw/owned
  modes. Preserve complete guards, cooperative replay and strict ordinary recovery.
- Repair the permitted existing successor without another settlement; retain
  both archives before late deadline/stdout failures and preserve combined errors.
- Validate original immediate option values before stripping flags, and correct
  the nested guarded-abandonment test module path found by compiler checking.
- Add seven one-shot regressions. Production executable metadata and all 18
  native receipt tests pass. Full operator checks hit shared OOM pressure;
  new one-shot tests remain unexecuted and final full-target typechecking is open.

## 2026-10-28: recover native custody after interrupted receipt exports

- Add a sealed mediated plain/raw/owned recovery cursor for an exact retained
  source cut or one checked Fence/Time/Sweep successor. Keep full original guards,
  current credential epoch, floors, reserve and exact historical selection.
- Confirm an existing successor with canonical reread, synchronization and
  staged cleanup, without a new clock, event, replacement, sweep or live owner.
  Preserve original source expenditure and Unknown liabilities.
- Return the original immutable receipt or sealed actor port with matching
  source/history custody. Reject every partial, extra or unrelated suffix.
- Add nine repair regressions and two forbidden-owner examples. The complete
  native receipt target passes 18/18 after correcting two new fixture setups;
  library/integration checks pass. Canonical workspace qualification stays open.

## 2026-10-27: add guarded recovery and operator access for unknown abandonment

- Consume complete base/mediated recovery into an acknowledged disposition,
  snapshot and retained history anchor without exposing a live owner, appending
  a Fence, refreshing evidence or resending an effect.
- Add the closed `abandon-unknown` command, immutable request schema, independent
  input/output custody, cooperative deadline checks and exact-request recovery
  after acknowledged retention/report failures.
- Preserve Unknown endpoint knowledge, charges, unresolved Stop liabilities and
  stream barriers; register the existing resolve mapping and operator playbook.
- Add nine guarded and twelve operator regression functions. All fourteen
  changed Rust files pass syntax parsing; compilation and execution remain
  pending the required remote RCH gate.

## 2026-10-27: retain receipt service custody before peer exchange

- Add retained history and paired v2 source checkpoints to explicit learned
  receipt services. Preserve pre-clock socket refusal and original guarded
  replay; attempt both archives before a late deadline or actor exchange.
- Refuse to serve an unretained selected result after an export failure, preserve
  the acknowledged revision and successful partner archive, and keep source
  expenditure and immutable actor permissions unchanged.
- Add four service regression functions. The complete native mediated receipt
  target passes 9/9, including four new custody tests. Full operator metadata
  and explicit immutable API checks pass; nine new operator/service functions
  remain unexecuted because bounded full harness builds exceed memory. Preserve
  the separate interrupted library-unit attempt and unchanged full-project gates.


## 2026-10-27: persist explicit unknown-delivery abandonment

- Add canonical, operation-bound abandonment to the base and full-input durable
  owners, preserving the original Unknown-to-IrrecoverablyUnknown reducer and
  returning the original action-bound receipt for exact historical retries.
- Withdraw only the selected local sendable envelope. Preserve charges, existing
  effects, actor Unknown status, stream obstruction and Stop's unresolved ledger.
- Add positive and causal-negative coverage for canonical replay, predecessor
  conflicts, ordinary capacity, numerical/source interruption and all five native
  storage barriers. Keep terminal reserves and legacy journal bytes unchanged.
- Run pinned rustfmt parsing and independent source review. Remote RCH execution
  is unavailable; compilation, runtime and full qualification remain pending.

## 2026-10-27: retain learned receipt custody from the operator

- Add explicit successor history and paired v2 topology output to learned
  reconciliation across plain/raw/owned modes. Validate independent matching
  input custody and distinct new outside-store outputs before the clock.
- Attempt both archives before late deadline/stdout handling, preserve combined
  failures and acknowledged revision, and enable the next exact recovery.
  Passive receipt behavior and the original effect/no-retry rules are unchanged.
- Add five real operator regression functions. Library, executable, complete
  operator test target and native integration metadata pass after correcting
  the service fixture alias; runtime and full workspace qualification remain open.

## 2026-10-27: preserve custody through native learned receipt settlement

- Retain acknowledged history, snapshot and selected outcome from the original
  single Fence/Time/Sweep engine without handing out a writable owner or adding
  numerical replay. Expose all six guarded cursor families and sealed ports.
- Validate selected source custody before the clock; derive an exact matching
  source successor while preserving original documents, spent work, floors and
  unresolved-effect semantics. Reject stale or unrelated source/history cuts.
- Add four native integration functions, a five-barrier unit matrix and two
  compile-fail owner-escape examples. Library/integration metadata and explicit
  positive/negative API checks pass; runtime qualification remains open.

## 2026-10-27: recover lost topology credential custody exports

- Add operation-bound native credential recovery and a maintenance-only owner.
  Preserve original guarded replay, exact history, current epoch, independent
  floor maxima and source expenditure; admit only the same request and Fences.
- Expose explicit `--recover-credential-checkpoint` for plain/raw/owned learned
  histories. Complete pending Fence-only maintenance or return the exact original
  receipt, then independently retain both acknowledged archives.
- Add five native integration functions, three operator functions and four
  compile-fail API examples with permitted controls and pre-Fence refusals.
- Pass real-source metadata checks for the final native library, publication
  executable, complete publication test target and new native integration target;
  verify four forbidden owner escapes fail with E0599 and a permitted control
  compiles. Preserve earlier successful checks and the interrupted large-unit
  attempt. Linked compilation hit the shared OOM limit before any runtime test;
  runtime and full project qualification remain open.

## 2026-10-27: expose topology-aware learned credential maintenance

- Connect offline rotation and revocation to fully guarded topology histories
  for plain/raw/owned predictor modes. Require exact version-2 paired custody,
  current credential selection and distinct new output archives before replay.
- Capture acknowledged Fence custody before mutation and retain source/history
  independently across deadlines, export races, poisoned writes and stdout
  failure. Preserve spent source work, historical receipts and unknown effects.
- Add four operator regression functions covering the positive lifecycle and
  causal rejection/failure cases. New helper/test formatting passes; Cargo and
  direct metadata attempts fail for exhausted storage, followed by environment
  unavailability. Runtime and complete project qualification remain open.

## 2026-10-27: preserve source custody through native credential maintenance

- Add healthy-owner topology checkpoint succession across only acknowledged
  Fence/Rotate/Revoke events, retaining exact source documents, work, identity,
  history prefix and monotone floors. Reject foreign, divergent, later ordinary
  work and poisoned-storage histories without refreshing evidence or authority.
- Expose original lifecycle preflight on mediated learned recovery after every
  independent guard passes; preserve historical receipts versus current epoch.
- Add five native positive/negative regression functions, including all five
  storage-write barriers for both lifecycle operations. Rustfmt parsing passes
  for the new native files. The full-library metadata attempt exits 137 before
  a result and the environment becomes unavailable; execution qualification and
  all pre-existing project failures remain open.

## 2026-10-25: execute learned credential rotation and revocation

- Add offline `--rotate-credential` and `--revoke-credential` commands using the
  complete original guarded replay, independent current epoch, input history
  anchor and new retained output. Invalid operations refuse before the recovery
  Fence; exact retries keep their historical receipt distinct from current state.
- Retain acknowledged history across deadlines, output failures and archive
  races. Preserve unknown effects and their charges without an automatic resend.
  Plain/raw/owned modes retain identity, joint and publication guards; topology
  maintenance explicitly refuses pending paired checkpoint succession.
- Add seven real operator integration functions. All seven and all 60 selected
  native public functions pass; complete operator Cargo check passes. The broad
  operator run records 86/87, retaining the existing resident-client 25-second
  timeout despite three confirmed native executions within its 60-second service
  budget. A single unchanged diagnostic rerun passed both sequence branches;
  the original failed run remains recorded and the intermittent case stays open.
  Runtime uses LLVM harnesses, the official Cranelift library and 32 MiB stacks.
  The canonical gate still refuses the unchanged dependency guard.

## 2026-10-24: route each brokered effect to its exact declared credential

- Add closed perimeter inventory version 2: broker-mediated routes name a
  same-family broker-held credential. Version 1 keeps its original unambiguous
  family resolution and refusal behavior; all original resource limits remain.
- Connect selection through the original concrete file endpoint and learned
  publication consumers, retaining native reviews, provider separation, owner
  identity, lifecycle and historical policy binding.
- Add six native and three learned integration functions covering real positive
  publication, cross-credential refusals, exact boundaries and original recovery.
  All 60 selected public and 80 selected operator functions pass; standard Cargo
  check passes the complete selected public and original operator test targets.
  Runtime uses LLVM harnesses with the official Cranelift library and 32 MiB
  stacks. The canonical gate still refuses the unchanged dependency guard.
## 2026-10-25: exercise valid client charges and complete stream capacity

- Keep the original payload-charge and finish-slot admission laws. Correct
  undercharged client/investigation fixtures and overcommitted learned-stream
  fixtures so their original positive and negative workflows can execute.
- Require exact retained `Denied` outcomes and control-ledger bases in generated
  source backpressure cases; preserve immutable retries and no-effect checks.
- Add a public two-message-plus-finish capacity control and an undercharged-client
  zero-I/O/unchanged-image control. All-target compilation, 359 docs and all nine
  public stream tests pass at `93660bf5`. The complete library finishes 2,244
  passed/81 failed of 2,325, zero ignored/filtered: 32 prior failures now pass,
  no originally passing ID newly fails, and one new negative passes. Retain all
  81 failures, 25 library Clippy errors and the canonical admission refusal.
- Retain the incorrect-revision dispatch and new-regression `E0599` failure,
  with its explicit API-correct fix. No production behavior, limit or gate closes.

## 2026-10-25: repair intake fault propagation and reduce qualified lint debt

- Preserve exact codec/report bytes and delivery/recovery control flow while
  removing 55 of 80 original library Clippy errors. Compact four private enum
  representations without changing public APIs or journal formats; disclose
  receipt heap allocation during replay as an unmeasured performance tradeoff.
- Pass formatting of all 48 changed Rust files and standard workspace/all-target
  compilation at `2f540485`; retain the remaining 25 library Clippy errors,
  later-target warnings and unchanged canonical admission refusal.
- Correct six README compiler pins to the already-qualified dated nightly.
- Preserve both exact `E0451` doctest requirements with complete private-field
  forgery attempts and permitted API twins. All-target compilation and all 359
  workspace doc tests pass at `ff1f9094`; runtime tests remain on the separate
  `2f540485` source cut. Its completed runtime command fails in 36 targets:
  library 2,137 passed/186 failed of 2,323 and operator 742 passed/two failed
  of 744. The complete old library control has the same 186 failed IDs;
  the original P0 and native investigations remain open.
- Correct the independently authored progressive-wrapper oracle to the original
  journal's 32-bit words and add wrong-width negatives without changing the
  production format. The same three parent functions pass at `4281d202` after
  baseline one passed/two failed. Preserve exact equality and all registrations.
- Align the actual DSR fragment with the already-qualified compiler. Preserve
  source/lock guards and retain their snapshot/admission failures.
- Test likelihood crossing at the documented permitting-review/authorization
  boundary, with an actual unanimous review and a matched two-key publication
  control. The original parent function passes at `45829a6c`; exact evidence
  and reconstruction assertions remain.
- Correct three shared fixtures to the existing 4,096-token decoder cap and
  rooted policy graph contract at `26ddac08`. Both original policy leaves stay;
  no production bound is enlarged. The same 112 parents improve from 24/88
  to 84/28, with 60 previously failing IDs now passing and zero newly failing ID in that selection.

- Propagate a newly faulted journal from authenticated inbox source preparation
  to the existing peer pool. Preserve queued redacted reply draining, stop before
  the next peer and charge the whole failed allowance. Original collision and
  generated-inbox fault tests plus a matched two-peer success control pass at
  `ca4ab945`; its seven remaining selected failures are named socket binds.
- Give named socket tests a private short directory while preserving `TMPDIR`
  for data and every original credential/publication assertion at `66b2ae6a`.
  Current formatting, all-target compilation and all 359 doc tests pass.
  The complete library finishes 2,211 passed/113 failed of 2,324: 73 original
  failures now pass, no originally passing ID newly fails, and one new positive
  passes. The inbox/pool/socket selection is 34 passed/one still failing; retain
  every original assertion and all remaining failures, 25 library Clippy errors
  and the unchanged canonical admission refusal. Original P0 remains open.

## 2026-10-24: keep guarded native startup in separate call frames

- Reproduce a credential-history stack abort in the complete operator attempt
  and a fresh exact-function process. Isolate plain/raw/owned guarded native
  constructors in private noninlined frames with unchanged guards, credential
  registration, reserve and separate role custody.
- Pass the unchanged failing function and all 42 checked-publication/identity
  functions on the original failing worker at `83cd4443`, zero failed/ignored,
  702 filtered. Preserve the failed attempts and correct preliminary count
  estimates without narrowing the module filters.
- Formatting/all-target compilation pass; Clippy still fails on 80 library
  errors and canonical dependency admission refuses. Complete operator run:
  744 passed, zero failed/ignored/filtered, 510.04 seconds at the same source;
  original P0 and older intermittent investigations remain open.

## 2026-10-24: bind forecast and retention fixtures to original native contracts

- Test nonpredictive guarded recovery through its actual native API; preserve
  exact refusal, canonical/staging bytes, selected single-fence recovery and
  original raw/owned forecast/work/coverage assertions.
- Require retention expiry to preserve charged Unknown through repeat stop,
  drain and receipt service. Keep actual confirmed-publication controls and
  label the separate empty-sweep renderer inputs as synthetic.
- Reproduce the original predictive 6/1 and retention 0/4 failures, then pass the
  complete affected 63-function inventory at `a985f9cd`, zero failed/ignored,
  681 filtered. Formatting/all-target compilation pass; retain fresh 80-library-
  error Clippy failure and canonical dependency-admission refusal. The full 744
  attempt aborted on a credential-history stack overflow before its summary;
  later functions were unrun. Original P0, intermittent investigations and durable abandonment
  remain open; no production behavior, deadline, format or authority rule changed.

## 2026-10-24: test genuine pending drain and complete clock acquisition cuts

- Preserve the original replay deadline cuts and add post-clock exact budget
  neighbors, with unchanged writer custody, files and acknowledgment checks.
- Use a real source-bound, independently reviewed/human-approved dispatch for
  phase drain and clock failures; retain the empty clock-free/no-write control.
  Verify native nonexecution settlement at the original three-event capacity.
- Reproduce all 50 stop functions at 42 passed/8 failed; then execute the same
  inventory at `81365a31`: 48 passed/2 failed, zero ignored, 684 filtered. Six
  original failures pass with no newly failing ID; retention disagreements stay
  red. Owned formatting/all-target compilation pass, canonical admission still
  fails, and the original P0 remains open. No production behavior changed.
- Retain the complete operator result at the same source: 726 passed/8 failed,
  zero ignored/filtered. Three previously passing functions failed outside the
  stop group and remain under investigation; this is not regression-free
  qualification. Retain the first Clippy/component refusals; a subsequent
  admitted Clippy run failed on 80 library errors before later targets.
- Refresh the complete reviewer-peer target (7 passed) and `fa-journal` package,
  including 13 compile-fail doctests, at the same frozen source. Preserve their
  separate denominators and the cancelled-before-start journal attempt.

## 2026-10-24: reach the intended topology and Andon fixture boundaries

- Supply the waiting profile's required feed before testing its specific
  no-downgrade refusal; confirm no feed read or store creation occurs.
- Preserve all direct topology grammar refusals and require the learned grammar
  diagnostic when learned creation owns the selected topology option.
- Reproduce both original failures, then pass the complete seven topology and
  four checked-Andon functions together with all 27 receipt functions: 38 passed,
  zero failed/ignored, 696 filtered at `9a8cf8f0`, on the standard compiler/default
  stack. This includes real socket/publication and independent-human controls.
  Formatting/all-target checks pass; retain the canonical admission refusal.
  The unfiltered 734-function run finished 723 passed/11 failed, zero ignored or
  filtered; no previously passing ID newly failed against the prior full run.
  Retain 12 investigations: 11 current failures and one historical sequence
  failure that passed without a specific repair. Complete P0 qualification stays open.

## 2026-10-24: preserve three distinct native learned receipt outcomes

- Keep genuine native `NotAdmitted(Binding)` with no action, admitted policy
  `Denied`, and independently reviewed/human-confirmed execution in the original
  message, finish, read-only and settlement tests. Preserve original deadlines,
  byte checks, negative controls, unknown liabilities and charged work.
- Pair expired new intake's no-I/O/no-clock/no-record refusal with retained
  receipt recovery after live assets disappear. No production gate changed.
- Pass all 26 original receipt-selection functions plus one causal boundary
  (27 passed, zero failed/ignored, 707 filtered) and standard all-target check at
  `73c7822b`. Retain the failed baseline/probes/candidate and canonical admission
  refusal. Eleven original failure IDs resolved in scope; 14 and the P0 remain open.

## 2026-10-24: connect credentials to the actual learned operator

- Add closed credential recipe/profile selection around the original learned
  recipes and their checked-publication, identity, joint and forecast envelopes.
  Resolve the independent perimeter and install the original native guard.
- Acquire bounded, separately provisioned broker/provider inputs before sockets
  or owner recovery. Bind one original owner-bound permit and retain it across
  native/process review, publication waiting and resident Message/Message/Finish.
- Preserve original reviews and both effect keys. Require exact policy and
  dynamic credential epoch for owner/receipt/Stop recovery, while anchored past
  review remains bound to immutable policy and its independent history anchor.
- Add nine operator integration functions covering permitted publication,
  credential refusals, all forecast modes, full identity/joint/topology/witness
  composition, process waiting, source-free historical operations, rotation and
  resident reuse after provisioning files disappear.
- Pass all nine new functions and 68 existing operator regressions, plus standard
  compilation of the complete original operator test source. Preserve concurrent
  main fixture fixes and pass all five affected native publication cases again.
  Retain the scoped
  LLVM/Cranelift runtime evidence, unchanged source hashes and the original full
  gate's dependency-admission refusal; full qualification remains open.

## 2026-10-24: connect native reviewer fixtures through bounded readiness

- Reproduce a real native-sharded `ConnectionRefused` in the complete operator
  run (702 passed, 30 failed), retaining the failed result.
- Wire the existing verified readiness helper into native/generated fixtures
  using only their remaining original setup time and unchanged protocol limit.
- Pass all 121 native/generated/peer entries, owned formatting and standard
  workspace/all-target compilation. Retain the canonical admission refusal;
  25 original failure IDs and full qualification remain open.

## 2026-10-24: bind checked-continuation fixtures to the actual attempt

- Correct the capture fixture's hard-coded first attempt for second-action and
  post-dispatch captures; preserve the native attempt/full-frame binding.
- Pair a wrong-attempt refusal retaining the original five-unit publication
  with the matching, freshly reviewed two-publication/eleven-unit path.
- Pass all eight original checked parents, the new causal pair and the existing
  unchecked positive (10 passed, zero failed/ignored, 723 filtered), with original
  phantom, source-loss, topology-loss and human-rejection assertions retained.
  This is fixture repair; broader qualification and the original P0 stay open.

## 2026-10-24: retain exact credential requirements in learned recipes

- Bind the original nonsecret credential policy into the complete learned recipe;
  require its genuinely installed guard before numerical startup, without adding
  a permit, secret or caller-asserted registration shortcut.
- Keep exact policy checks in historical receipts, anchored audits and recovery,
  while preserving separate dynamic rotation/revocation and old-permit fencing.
- Add seven public integration functions covering real generated publication,
  six startup lanes, missing/changed policy, independent credentials, recovery,
  rotation and revocation. All 39 selected public functions and standard checks
  of their six complete targets pass. Retain the scoped LLVM/Cranelift evidence
  and the unchanged full-gate dependency-admission refusal.

## 2026-10-24: execute the original sequential publication fixtures

- Await the existing intermediate unknown outcome under the original test
  deadline; fund complete fixture payloads while retaining seven-unit charges.
- Preserve the original ten-unit cumulative-budget case and add thirteen versus
  fourteen: both requests are reviewed, but only funded effects dispatch. Check
  exact cancellation/confirmation, executions and the durable ledger against
  the original authorization-time reservation contract.
- Complete the second independent review for a stale target and require exact
  confirmed nonexecution without changing the actor's original document.
- Retry only test-fixture socket readiness failures before the same credential
  checks; retain a stale inode through timeout beside a permitted real peer.
- Pass all 18 original sequence/parser/client entries plus seven peer entries
  (25 passed, zero failed/ignored, 707 filtered). Retain both failed attempts;
  this is test repair, with full qualification and the original P0 still open.

## 2026-10-24: enforce native source leases before numerical work

- Connect the existing captured-state freshness check after generated source
  refresh and at the native service's final numerical/resume clock. An expired
  read-start lease now refuses before advancing the model.
- Pair the actual generated expiry flow with a permitted control and a native
  1009/1010 boundary. Preserve full one-byte stream finish positives beside
  undersized generation-allocation refusals.
- Correct operator test oracles for reviewed frames versus audience text,
  full-frame charges, fenced helper epochs and exact withheld-ticket responses.
- Pass all 111 original native/generated entries plus three new controls on the
  qualified standard RCH compiler and workspace/all-target compilation at the
  same Rust cut. Retain the failed attempts and original P0;
  complete dependency, Clippy and operator qualification remain open.

## 2026-10-24: repair learned recovery's default-stack finalization

- Split the original five recovery finalizers into leaf adapters, preserving
  their native calls and returned roles. The original exact-reopen regression
  now passes on the qualified standard compiler's default test-thread stack.
- Finish the original 727-entry operator inventory without abort: 368 passed
  and 359 failed. Preserve every failure and keep complete qualification open.
- Move shared real Unix fixtures to private short roots without raising native
  path limits. Pass an actual 100-byte bind beside a 101-byte pre-journal refusal.
  The follow-on operator run reaches a second stack overflow in checked learned
  startup. Split the original startup arms into leaf paths and pass its unchanged
  eight-case phantom/disjoint-change regression on the default stack. Retain the
  failed attempt and keep full qualification open.
- Preserve native whole-input binding/capture failures with their selected mode
  context; keep quarantine, acquisition order and the original native cause.
- Complete the follow-on 728-entry operator run: 664 passed, 64 failed, zero
  ignored/filtered. Exact failure-set comparison finds 295 old failures now
  passing and zero prior passes newly failing. Preserve the failed result.
- Route the existing guarded receipt CLI through its shared option parser,
  retaining capsule-free recovery and unguarded/query/create refusals. Pass the
  four exact CLI/parser functions; retain the initial broader 8/1 selection.
- Repair three remaining receipt fixture roots. Execute all 18 original receipt
  functions: 16 pass and two expiry-state contract disagreements remain red.
- Pass final standard workspace/all-target compilation and owned-file formatting.
  Retain the committed canonical driver's unchanged admission refusal, remaining
  runtime/Clippy obligations and detailed original P0 TODO; no Bead closes.

## 2026-10-24: repair the compilation and real-test bridge

- Wire the original Native Andon peer modules and nested tests by explicit path;
  repair the existing guarded-resume fixture's closing format delimiter.
- Keep real Unix/pinned-child tests on private short fixture paths, paired with
  production overlong-address refusal; establish the original reviewer test's
  automatic reservation instead of weakening its accounting assertion.
- Include journal and operator inputs in source discovery. Preserve actual
  three-package metadata while the original two-package admission still refuses.
- Correct conditional-feature test lookup and complete causal registry sandboxes;
  retain ignored/disabled/mixed-payload refusals and exact finding assertions.
- Repair underfunded diagnosis fixture actions and occupied-staging writer
  preconditions; retain all policy, denial, minimality and zero-write assertions.
  Pass all 21 selected diagnosis functions on the standard compiler.
- Pass 248 xtask, 46 Native Andon, the original reviewer target and all journal
  targets/doctests on qualified RCH runs. Full admission, Clippy and operator
  qualification remain open; failed attempts remain retained in the status record.

## 2026-10-24: complete bounded producer waiting in the learned operator

- Admit the original finite-wait witness profile around learned recipes, using
  the same immutable native validation/feed/freshness policy as strict capture.
- Preserve native/process review progress and both original keys during healthy
  producer lag; keep one prepared final retry allowance and check the original
  deadline, authenticated Stop and actor cancellation before every retry.
- Retain strict invalidation, missing-history and post-dispatch behavior, original
  charges and source-free historical receipts; add no grant or journal format.
- Add eight real operator regression functions and pass all 68 selected operator
  functions, alongside the 31 preceding public deferral functions. Standard
  checks of the full operator test source and all three public targets pass.
- Retain initial storage failures and the corrected deadline-fixture evidence,
  independent source review, scoped LLVM/Cranelift execution and the unchanged
  full-gate dependency-admission refusal. Full packet/release gates remain open.

## 2026-10-23: preserve learned review through bounded producer catch-up

- Add original capture-or-defer adapters for computed, native and process learned
  drivers, retaining policy-only sidecar provenance, review custody and all keys.
- Generalize the existing driver report without changing its ready-job, human
  approval or acknowledged-deferred waiting checks; preserve strict dispatch.
- Reuse acknowledged same-owner replay custody for durable deferral while keeping
  original outcome derivation, suffix validation, fault and acknowledgment rules.
- Pass all 31 selected public functions, including five new learned warm/cold,
  invalidation, recovery and failure regressions; pass standard target checks and
  independent source review. Retain the LLVM-harness/Cranelift-library scope and
  the unchanged full-gate dependency-admission refusal. Operator finite waiting
  and complete packet/release qualification remain separate work.

## 2026-10-24: enforce final-publication witnesses in the learned operator

- Add the closed checked-publication envelope around all six original learned
  recipe versions, with canonical identity/joint composition and exact native
  recovery binding. Admit six original witness schemas and refuse unsupported
  stronger selections before startup.
- Bind each actual Message or Finish before helper launch, then reacquire current
  sources through the original computed, native and process learned drivers.
  Preserve sidecar inputs, independent keys, forecasts and all selected guards.
- Support resident requests and offline receipt/audit/Stop, including exact policy
  matching and preservation of earlier effects when a later basis fails.
- Return acknowledged cooperative replay custody instead of discarding it, so
  checked resident publication completes under its original deadline. Correct
  direct-capture preparation for owners with no selected change feed.
- Flush original authenticated ControllerUnavailable responses during final
  reply grace even after quarantine, without reopening admission or claiming a
  successful Stop, cancellation or nonexecution.
- Add twelve operator regression functions and correct original helper text,
  recovery-epoch and frozen-frame fixture expectations without relaxing guards.
- Pass all 53 scoped operator functions and 31 public publication/custody
  functions. Standard production/test-source checks and independent reviews pass;
  retain failed attempts, the LLVM-harness/Cranelift-library scope and the unchanged
  full-gate dependency-admission refusal. Full release qualification remains open.

## 2026-10-24: reuse acknowledged learned history during witness acquisition

- Resolve coupled-producer bootstrap cuts from the independently bound learned
  registration while retaining original overlap, source and completeness checks.
- Reuse the existing replay cache for publication withdrawal, freshness, direct
  captures and feed batches; retain the exact pre-batch predecessor only after
  successful acknowledgment and replay every appended event on subsequent use.
- Add consuming same-owner replay handback without new observations, events,
  numerical work or effect rights. Preserve newer cached prefixes and return
  terminal cooperative forecast custody without changing its original result.
- Pass all ten learned-publication public functions, including four new warm/cold
  and custody regressions, plus 21 original publication regressions. Independent
  review passes. Retain the initial missing-dispatch-reacquisition fixture failure
  and the scoped LLVM-harness/Cranelift-library runtime qualification.
- Keep the full xtask's existing dependency-admission refusal explicit; full
  release and performance qualification remain open.

## 2026-10-23: retain final-publication evidence requirements in learned recipes

- Add exact learned publication-validation registration using the original
  witness bootstrap codec and validators, including producer clock domains.
- Install all selected guards atomically across ordinary, predictive and
  topology-mediated ownership; preserve identity, joint credibility and old bytes.
- Bind recovery and historical selection to every original validation, feed,
  freshness and snapshot-fallback field before replay, cleanup or role release.
- Pass six new public integration functions and twenty-one unchanged original
  publication regressions, including actual learned output, both keys, late
  phantom/opaque-input changes, unchanged receipts and finite validation work.
- Retain the two initial fixture failures, standard compiler-check evidence and
  the scoped LLVM-harness/Cranelift-library runtime boundary. Independent source
  review passes. The full xtask retains its unchanged dependency-admission
  refusal; full FA-062 and release qualification remain open.

## 2026-10-24: measure learned identity before publication and audit native Congress

- Add the bounded identity envelope, exact passport/policy binding and unique
  observer custody to ordinary, predictive, mediated and recovered learned owners.
- Run original token-stepped identity computation before generation; retain
  interrupted/refused work, withdraw only the current failed challenge and check
  fresh native validity before separate installation. Preserve both effect keys.
- Bind historical recipes without live manifest/helper intake and enforce fresh
  resident check IDs and increasing measurement sequences without resetting budgets.
- Repair historical audit and effect attribution for actual native learned-sidecar
  completion, using the original archive and receipt. Refuse selected refinement
  rounds without fabricating an application; replay them before later applied rounds.
- Add thirteen operator identity regressions and extend original audit/refinement
  cases. Correct the old forecast fixture to distinguish time observation from
  acknowledged native expiry while preserving every no-work and coverage boundary.
- Pass all 49 scoped operator functions and 25 public identity functions with
  standard LLVM harnesses against the official Cranelift library. Complete
  operator/public test-source Cargo checking and independent review pass. Retain
  failed attempts and the unchanged full-gate dependency-admission refusal; full
  release qualification remains open.

## 2026-10-23: pin complete model identity for reserved learned owners

- Add an exact computed-identity registration wrapper around the full original
  learned recipe. Bind the complete passport and policy through the original
  native codec; preserve old optional and boolean-only recipe bytes.
- Check the real bootstrap identity registration before learned installation,
  covering independent historical audit and recovery through existing exact
  recipe binding.
- Add ordinary/raw/owned reserved creation with complete original guards and
  all separate observer roles, preserving one initial canonical image, exact
  source/predictor requirements and both later publication keys.
- Pass five new native integration functions and twenty existing strict identity
  functions using unchanged LLVM harnesses and the qualified nightly's official
  Cranelift library; standard library checking and independent source review pass.
  Retain the initial two Cranelift nested-panic failures and the minimal backend
  control; no production rule or test assertion was changed.

## 2026-10-23: select joint credibility for learned publication and resident recovery

- Add the closed `fa.learned-joint-publication/1` envelope around unchanged
  version-1 through version-6 learned recipes. Pin the full native policy for
  ordinary, raw-predictive and owned-predictive creation, continuation and recovery.
- Connect the advertised resident `--credibility-activation` option through the
  outer dispatcher while preserving the existing explicit-recovery requirement
  and fresh-creation refusal. Document the usable commands and selection rules.
- Add six operator regressions, including the causal loss of complementary
  helper vetoes and a permitted original native/human-reviewed second message,
  exact resident policy matching and offline receipt/terminal recovery.
- Pass all sixteen scoped operator regressions with the qualified nightly's
  official Cranelift backend, unchanged test bodies and a 32 MiB test-thread
  stack. Retain earlier OOM, source-freeze and default-stack failures. Independent
  source review passes; the executed full xtask gate retains its existing
  dependency-admission refusal. Full release qualification remains open.
- Pass the standard qualified compiler check for both public targets and the
  complete unmodified operator test source.

## 2026-10-23: preserve joint helper qualification in the learned recipe

- Add `with_required_held_out_joint` to the original immutable learned
  configuration, binding every native joint-policy field and work allowance.
- Install the original held-out guard in the same learned bootstrap candidate.
  Reuse native capped promotion, joint case replay and conflict checks; preserve
  exact recovery binding across ordinary, predictive and mediated owners.
- Add five public regressions for real learned two-key publication, a causal
  complementary-helper regression, recovery invalidation, complete policy pins,
  terminal custody and failed-bootstrap rollback. All five new public functions
  and all fifteen existing held-out joint functions pass with official Cranelift.
- Correct two old duplicate-root fixtures to assert the original campaign
  admission law and causal distinct-root controls. Correct the new exact wrapper
  size to 92 bytes, including the existing four-byte blob prefix. Production
  encoding, admission and scoring remain unchanged; failed attempts are retained.

## 2026-10-23: repair interrupted learned terminal exports from original custody

- Add explicit `--recover-terminal-checkpoint` to the three learned terminal
  modes. Reuse the original paired version-2 archives after a native terminal
  write outlives either or both exports, preserving exact source expenditure.
- Route repair through the operation-bound native terminal cursor. Keep the
  original predictor, guards, floors, reserve and anchor checks; ordinary live,
  receipt and default terminal recovery retain exact-cut selection.
- Preserve native reports and independent export errors, and identify the repair
  option in source-export failures. Document complete old-pair retry commands
  without manual counter reconstruction or automatic profile downgrade.
- Pass four new operator regressions and seven existing checkpoint/failure
  regressions in the scoped official-Cranelift harness, with complete operator
  test-source compilation under the standard qualified compiler. Full packet
  and release qualification remain open.

## 2026-10-23: recover source custody through a sealed terminal-only cursor

- Add `require_terminal_checkpoint` to both mediated learned recovery variants,
  returning a cursor restricted to one native stop operation. Recover an older
  retained source cut only across its exact matching terminal suffix.
- Keep original prefix, graph, availability, predictor, guard, reserve and floor
  requirements. Full replay still verifies the history; no live finalizer,
  observer, receipt-reconciliation path or inner-cursor escape is exposed.
- Pass five new public regression functions across all three predictor modes
  and all six existing terminal-checkpoint regressions with the qualified
  nightly's official Cranelift backend. Cover lost exports, real source work,
  post-Stop time, same-path forks and canonical replacement without weakening
  the full qualification gate.

## 2026-10-23: keep healthy learned source custody after service failure

- Retain selected source checkpoints after learned service errors whenever the
  original native owner remains healthy. Preserve actual work, acknowledged
  availability and exact history before cleanup in the shared learned path.
- Keep the original failure, append checkpoint errors and still attempt the
  independent history anchor. A poisoned storage owner cannot export either
  archive; failed work does not acquire certification or trigger another send.
- Pass three new regressions across all predictor modes covering native source
  refusal, missing inventory, exact offline terminal retries, output collisions
  and real storage poison. Require the native withdrawal that precedes Stop on
  an uncertified cut. The complete operator test source passes the standard
  compiler check; runtime evidence remains scoped to the qualified nightly's
  official Cranelift backend, without closing the full gate.

## 2026-10-23: retain paired learned terminal topology checkpoints

- Add explicit `--retain-topology-checkpoint` to learned admission stop, later
  drain and combined recovery, requiring exact version-2 source custody and a
  paired new history-anchor output before native mutation.
- Preserve source work, complete documents and exact native floors across
  offline terminal cuts in all three predictor modes. Reject unsafe output
  aliases and manual-minimum attempts to fabricate exact checkpoints.
- Attempt both private exports and the native report independently; retain the
  acknowledged stop and each error when an output races or reporting fails.
  Document the strict-v2 recovery limits after partial export.
- Pass four new operator regressions in a registration-only scoped harness
  with the qualified nightly's official Cranelift backend, preserving all test
  bodies and production logic. The complete operator test source passes the
  standard compiler check; eight existing checkpoint regressions and their
  helper entry point also pass. Full code generation hit host memory limits,
  and the standard xtask gate still refuses the pre-existing dependency graph.

## 2026-10-22: carry source checkpoints through native terminal recovery

- Add native checkpoint successors for sealed admission-stop and stopped/drained
  history. Preserve original documents, source expenditure and last operation;
  bind exact original history, identity and independently selected profile.
- Permit only matching Stop, Fence and StopProgress after the saved cut. Preserve
  native historical availability, exact acknowledged anchor and current floors,
  without filesystem access, another semantic replay or live authority.
- Pass six public native integration regressions with the qualified nightly's
  official Cranelift backend and standard targeted compiler checks. The full
  library test harness was killed by SIGKILL; five internal cases remain pending.

## 2026-10-23: exercise native stop and learned terminal integration

- Repair operator test compilation with exhaustive profile-field comparisons,
  a complete submission fixture and valid topology JSON. Keep all original
  assertions and production interfaces.
- Keep native stop/fleet fixture payloads within their original finite action
  allowance. Derive topology receipt expiry from the actual dispatch and assert
  exact retention-expired, charged, unresolved `Unknown` behavior without
  manufacturing an irrecoverable-abandonment transition.
- Repair the native forecast fixture's unsupported decoder context and derive
  its finite monitoring allowance from the supported context. Assert complete
  original input review and monitoring through the native model path.
- Pass 36 selected operator tests, four public topology phase regressions and
  four native forecast/continuation lifecycle tests using the same qualified
  nightly's official Cranelift backend after standard library code generation
  was killed by SIGKILL. Standard targeted checks pass.
- Attempt the full standard gate; its existing two-package lock admission still
  refuses the current workspace. No gate, packet or release qualification is
  waived or closed by the alternate-backend runtime evidence.

## 2026-10-22: connect learned operator admission stop and later drain

- Add `--stop-admission` and `--drain-stopped` to learned terminal recovery in
  ordinary, raw-predictive, owned-predictive and topology-mediated modes.
  Reuse the original guarded cursors, Stop/Fence/StopProgress transitions,
  native reports and exact acknowledged history anchors.
- Keep `--recover-stop` atomic, and check the original command budget before
  and after fallible terminal time acquisition. A failed or late clock cannot
  mutate the history through an implicit admission fallback.
- Add seven operator regressions and four independent topology phase
  regressions using real numerical generation, native review, independent human
  approval and original publication liabilities.
- Repair the baseline owned-forecast integration fixture's private-method call
  using the existing public checked evidence and acknowledged input. Preserve
  its original checks and add exact review-input equality without widening APIs.
- Resolve 53 existing operator module declarations to their actual source files,
  including the original tests, and remove a fleet-profile validator shadow.
  These repair concrete compilation blockers without excluding any modules.
- Rust 2024 syntax and diff checks pass. The first targeted runtime build was
  killed by SIGKILL during library compilation before any tests ran. The qualified
  nightly type-checks the operator and both changed integration-test targets.
  No full packet or release gate is closed.

## 2026-10-22: keep authenticated stop-peer completion within one deadline

- Start one elapsed budget before connection and authentication, preserve it
  through the native exchange, and cap polling at the remaining allowance.
- Recheck time after every protocol step. Preserve a genuine late receipt in
  the existing report while returning a deadline error; never report timely
  success solely because that receipt says the domain drained.
- Add three real authenticated/native-owner regression functions for timely
  completion, an exhausted connection budget and a late final receipt. Runtime
  qualification remains pending at this source commit.

## 2026-10-22: carry learned stop phases through every independent guard

- Add clock-free admission stop, fallible later drain and fallible anchored
  combined completion to all five guarded learned cursor variants.
- Keep each existing guard, policy, floor, predictor, topology, reserve and anchor
  readiness check before consuming the same original verified recovery.
- Add four public regression functions across ordinary, guarded, raw-predictive
  and owned-predictive histories, covering real effect liabilities, exact
  acknowledged anchors, zero-event retries, unavailable clocks, post-clock
  canonical conflicts and failed independent floors.
- Repair the cooperative owned-prediction test's opaque equality assertion by
  checking every prediction/observation field, encoded source, work report and
  exact refinement bits; no evidence assertion is removed.

- The exact c09def8 fleet example passes 42/42 tests on the qualified nightly.
  New phase tests await execution; the core unit-test build was killed by
  SIGKILL before runtime tests. Full workspace qualification remains open.

## 2026-10-21: restore recovery and fleet test compilation

- Resolve the original learned terminal-recovery phases and guarded publication
  fixtures through explicit nested module paths; retain their existing tests.
- Repair the review/effect replay assertion to inspect the original machine's
  action map. Resolve fleet plan archive/custody modules and their test module
  from the actual source locations.
- Make operator hash failures printable by the existing positive-control test,
  preserving all hash-tool refusal behavior.
- Remove unused numerical imports and the unused workspace license field; each
  package continues to name the unchanged custom license.
- The exact qualified nightly reproduced 52 baseline errors (mostly follow-on
  errors from the missing fixture) and disk exhaustion. After the first repairs,
  the core library targets compiled and the next check exposed the fleet module
  paths repaired here. The final fleet fixes have not executed: shared storage
  filled and the executor disconnected. Full tests, formatting, Clippy and
  production qualification remain open; no bead is closed by this change.

## 2026-10-19: keep learned publication resident across a reviewed sequence

- Add `serve-learned-generated` for 2..=16 independently selected Messages and
  an optional final Finish, using one original authority owner, numerical
  generation, actor gateway, forecast observer and topology custodian.
- Require exact immutable generation/stream admission and distinct request,
  review and actor selections before startup. Every release retains its own
  native or process congress, authenticated actor and fresh human decision;
  advance only after original Confirmed Executed and both helper owners reaped.
- Preserve original charges, finite numerical/forecast/source work and one
  global lifetime. Bound each entry on logical and monotonic time, retain the
  first request's authenticated Stop operation, and export one final paired
  source/history cut without an inter-message authority recovery Fence.
- Add regression source for all three forecast modes, mixed native/process
  review, cancellation, ambiguous dispatch, exhausted prediction capacity,
  live Stop, complete command/topology composition and stalled-clock deadlines.
  Independent source review and nonmutating Rust 2024 parsing of all 17 changed
  Rust files in this wave passed. Compilation and execution remain pending:
  the device is full and the required remote RCH worker is unavailable.
  Full FA-027 long-horizon and branch acceptance remains open.

## 2026-10-19: stop active supervisors through an authenticated fleet command

- Add `supervise_publication stop-fleet FLEET_JSON` for 1..=64 independently
  configured live owners, using their existing protected stop endpoints while
  they retain journal locks. Share the original credential-checked connection
  path with `stop-peer`.
- Admit the complete bounded roster before connecting and fairly advance each
  connected native client under original per-peer and overall limits. Preserve
  every member, unknown transmissions and distinct stop/drain outcomes; never
  reconnect or resend after a lost response or output error.
- Add real original-owner/socket regression source plus causal protocol,
  deadline, capacity, admission and output-failure controls. Scope synchronous
  connection/file-intake limits and keep full distributed fencing/frontier
  acceptance open. Source review does not establish runtime qualification;
  the executor is offline and required remote-only RCH is unavailable.

## 2026-10-19: admit actor and topology profiles in the full learned command

- Fix the live actor option whitelist so `--actor-profile` composes with
  `--topology-profile` in either order, before durable startup.
- Exercise the complete command parser and independent on-disk profiles with
  real numerical generation, native congress, actor and human peers in ordinary,
  raw-predictive and owned-predictive modes. Malformed compositions refuse
  before clocks, sockets, journals or output checkpoints are created.
- Production still supplies the original clock; the injected test clock grants
  no authority. New source has not been compiled or executed: the workspace
  executor is offline and the required remote RCH worker remains unavailable.

## 2026-10-18: enforce topology through the learned publication operator

- Connect `--topology-profile` to learned creation, continuation, explicit
  Finish, historical receipts, receipt service, reconciliation and offline stop.
  Reuse the original creation/continuation profiles and anchored source custody
  across ordinary, raw-predictive and owned-predictive learned generation.
- Keep the original source on the native/process review driver, require a
  verified cut before inference, and retain its final publication refresh.
  Historical finalizers need no next live topology or helper/evidence inputs.
- Add four operator regressions using actual actor/human peers and native model
  review, including late source loss after charged dispatch. Add five public
  receipt regressions for exact envelopes, full capacity, canonical races and
  confirmed versus unknown outcomes across all three predictor modes.
- Seventeen changed Rust files passed nonmutating syntax parsing. Source review
  is independent; compilation, Clippy and runtime qualification remain pending
  because required remote-only RCH execution has no available daemon.

## 2026-10-18: reserve terminal recovery for mediated learned publication

- Add atomic reserved startup for ordinary, raw-predictive, and owned-predictive
  topology-mediated learned generation, using the original guarded builder and
  learned Enable. Old constructors and journal formats remain compatible.
- Require the exact independently selected recovery reserve before replay and
  retain full topology, guard, predictor, policy, anchor, and floor checks.
- Connect mediated learned recovery to original receipt, receipt-port,
  reconciliation, and stopped finalizers without releasing live roles or
  spending an ordinary recovery fence before terminal shutdown.
- Add independent public regression source for atomic startup, reserve binding,
  full-capacity shutdown, and guarded recovery behavior. Remote RCH
  execution is unavailable; compilation and runtime qualification remain open.

## 2026-10-17: bind explicit BOS tokenization through native workflows

- Add a separately selected Llama-3/Unicode-17 BOS template importer and
  programmatic constructor, preserving original IDs, literal controls, source
  spans, cooperative work limits and the output ceiling.
- Add FA-BBPE/6 persistence for the exact BOS ID and interpretation. Earlier
  archive versions and null-postprocessor imports retain their semantics.
- Connect the profile to native helper bootstrap/configuration, publication
  input, and checkpoint monitor training; add positive and negative regression
  source across encoding, archives, workers, training, and recovery.
- All eighteen changed Rust sources passed nonmutating syntax parsing with
  qualified-date rustfmt. Required remote-only RCH execution remains unavailable
  (daemon refusal, exit 103). Source is unqualified; formatting, compilation,
  Clippy, runtime tests and release qualification remain open.

## 2026-10-17: connect process-backed learned review to publication

- Join the original bounded learned-process sequence to the supervised actor
  driver. Preserve Begin-before-spawn, post-I/O clock admission, witnessed
  refinement, predecessor reaping, child custody and both publication keys.
- Add explicit `fa.learned-publication/6` operator recipes with complete fixed
  process rosters, bounded starts and polling, optional required forecasting,
  authenticated stop and truthful cleanup. Earlier recipe modes are unchanged.
- Add actual-child public and operator regression source covering refinement,
  publication, denial, EOF, exact deadlines, cancellation, source withdrawal,
  bounded admission and receipt-only recovery without helper executables.
- The required remote RCH gate remains unavailable. This is source work pending
  compilation, Clippy, runtime execution and release qualification; broad
  helper-isolation and sidecar measurement packets remain open.

## 2026-10-14: reconcile retained stream receipts without reopening admission

- Add explicit `--reconcile-receipts` to anchored stream recovery. Reuse the
  original guarded cursor and fixed `Fence -> Time -> Sweep` settlement cut;
  no fresh source read, helper, reviewer, message admission or effect resend.
- Require the selected durable request to exist after complete verified replay
  and before socket binding or recovery mutation. Missing keys now spend no
  Fence/Time/Sweep and cannot consume source eligibility merely to ask for a receipt.
- Preserve receipt-only no-clock operation. Reconciliation can confirm only what
  the original endpoint sweep observes; unresolved liabilities remain charged
  and `OutcomeUnknown` rather than being refunded or relabelled.
- Add/strengthen real-owner Unix regression source for reconcile-first receipt
  serving and missing-request refusal. RCH is unavailable, so compilation,
  formatting, Clippy and runtime tests remain unexecuted and qualification open.

## 2026-10-12: stop and drain learned histories through sealed recovery

- Add stopped completion to the original learned, guarded, raw-predictive and
  owned-predictive recovery cursors. Consume their fully verified machine into
  the original fixed Stop/Fence/StopProgress transaction without a second
  numerical replay or an ordinary recovery fence consuming terminal capacity.
- Preserve exact request, guard, floor, predictor, reserve and anchor checks;
  compare canonical history before the trusted clock and before persistence.
  Completed retries use no clock, events or replacement, even at full capacity.
- Add the offline learned `--recover-stop OPERATION` command and share original
  guarded selection with live recovery. No live source, helper or reviewer is
  required; native reports retain unresolved liabilities and report output loss.
- Add fourteen regression functions across original public cursors, all five
  Store barriers and the actual operator. Execution qualification remains
  pending the required remote-only RCH gate; full FA-014 prerequisites stay open.

## 2026-10-12: requalify learned helpers before resumed publication

- Accept independent held-out credibility capsules on explicit learned
  continuation, next-message and finish paths, using the original activation
  contract before new inference or request admission.
- Preserve paused numerical state, pending work, forecast evidence and both
  publication keys; old activation replay cannot restore permission. Missing
  qualification retains the existing early refusal and corrected retry path.
- Keep initial creation admission closed and receipt recovery free of current
  capsule reads. Recheck deadline, authenticated stop and fresh policy evidence
  before subsequent work.
- Add seven regression functions including real native/human second-message
  publication in legacy, raw-forecast and owned-forecast modes. Source review
  and older syntax parsing do not constitute execution qualification; the
  required remote gate remains pending and full FA-105 prerequisites stay open.

## 2026-10-12: service learned recovery deadlines and authenticated stop peers

- Connect the actual continuation, next-message and finish command to its
  original deadline and stop transport at every replay checkpoint, including
  before guarded open and before the recovery fence.
- Interrupt on admitted stop peers without changing canonical/staged history or
  claiming a durable Stop application or receipt before owner recovery.
- Bound receipt replay by monotonic elapsed time while retaining its original
  logical-clock, evidence, forecast and request-deadline contract.
- Add seven actual-history all-cut, peer-admission, real-caller and independent
  full-batch replay regressions. Six changed Rust files passed older syntax
  parsing only; targeted and full-gate RCH dispatches stopped before compilation
  with the launcher absent (exit 127). No compile/test qualification or full
  FA-014 acceptance is claimed.

## 2026-10-12: connect independent history custody to learned operator recovery

- Add explicit private history-anchor input and new-file successor retention to
  the learned command, preserving recipe and journal formats.
- Route all three learned recovery modes through their original anchored guards
  when selected, retaining model/predictor, policy, floor and terminal-reserve
  requirements and the single original recovery fence.
- Preserve old archives, source-only actor responses, effect receipts and cleanup
  when a post-effect retention write fails; no effect retry is sent.
- Add eleven original-owner successor/fork/rollback and guard tests, bounded file and
  option admission, native publication plus anchored receipt recovery, and an
  output-race control. Older-rustfmt syntax parsing passed; target and full-gate
  RCH dispatches stopped before compilation with the launcher absent (exit 127).
  No compile/test qualification is claimed; full FA-014 prerequisites stay open.

## 2026-10-12: require forecasts in the learned publication command

- Add explicit recipe `/5` and a bounded independent `fa.learned-forecast/1`
  artifact for original raw-residual or owned-K/V prediction. Bind the actual
  model tap, full identity and both stream contracts before durable startup.
- Drive first and later message sampling through the original request-bound
  forecast handles, with fresh deadline/stop/source admission after prediction.
  Independently forecast finish without inference; retain native and human keys.
- Select complete predictive guarded recovery and original terminal reserve,
  preserving pending obligations, numerical work and receipt-only recovery.
- Add eight loader and seven loaded lifecycle regression functions, including
  actual native two-message/finish publication, expiry, missing source, owned
  budget exhaustion and immutable recovery mismatches. They are source-reviewed
  but unexecuted: RCH is absent and the executor disconnected before this batch's
  syntax or remote dispatch could start. No qualification or FA-111 research
  closure is claimed.

## 2026-10-12: reserve terminal recovery for required predictive streams

- Compose required raw-residual or owned-K/V forecasting with the original
  atomic learned STREAM bootstrap and an explicit recovery reserve.
- Add exact pre-replay reserve admission to both predictive guarded recovery
  wrappers while retaining their complete guard, policy, floor and custody checks.
- Add five public regression functions covering both modes, numerical parity,
  startup/recovery refusal and fence/stop/drain after ordinary capacity is full.
  Source review is complete; execution and qualification remain pending because
  the required remote build launcher is absent. No research packet is closed.

## 2026-10-11: implement bounded exhaustive quotient replay

- Add a public closed logical replay machine bound to original FA-092 registered
  dependencies and the original consequence decision function.
- Enumerate every bounded unreduced order and compare complete results with cold
  representative replay; retain failing orders, decisions and original
  denominators on mismatch.
- Preflight factorial schedule count, logical work and retained payload. Expose
  representative counts and order-trace byte costs without production or
  process-memory claims.
- Add fourteen integration tests and one deliberately corrupted-relation
  mismatch test. Execution and qualification remain pending the prescribed RCH
  gate; neither source review nor authored expectations close FA-093.

## 2026-10-11: require per-message forecasts in finite learned continuation

- Add an explicit immutable recipe after a required raw or owned predictor.
  Bind each fresh forecast to the original continuation request, actor revision
  and numerical position before additional sampling.
- Preserve original source provenance, finite numerical budgets and lifetime
  likelihood evidence across messages. Classify message and finish from the
  actual release frame; a pending finish forecast blocks continuation.
- Add seven public integration tests for A/B/finish, wrong or late obligations,
  source handles, receipt cuts, expiry and fail-closed recovery. Preserve legacy
  recipe bytes and refusal tests.
- Record source review only. Required remote compilation and test execution
  remain blocked by unavailable RCH workers/daemon and the disconnected executor;
  no qualification or research-packet closure is claimed.

## 2026-10-11: publish from adapted checkpoint sources and continue finite learned streams

- Add explicit checkpoint-source selection to learned publication recipe `/3`
  and native roster `/2`. Primary generation and actual native reviewers can use
  single or indexed bases with saved static LoRA, sharing their original asset
  and weight-read allowances. Old schemas retain their existing interpretation.
- Bind the complete effective primary model, tokenizer and codec at startup and
  recovery. Equivalent physical repacking can recover the same original state;
  changing an unused effective parameter still refuses before journal mutation.
- Add opt-in recipe `/4` and `--after-message PREVIOUS_REQUEST`. Continue the
  original finite generation only after the latest message has a Confirmed
  Executed receipt, retaining its cache, accepted tokens, sampler and spent work.
  Bind the successor request in the original journal before another token runs.
- Require fresh native and human review for every message and the explicit
  finish. Preserve the original source-observation allowance across recovery and
  refuse incompatible required pre-output forecast modes before startup.
- Pass all 24 public durable-stream tests and 22 forecast/reset/recovery
  compatibility tests. The final learned-operator selection passes 39 of 41,
  including all seven new checkpoint-source/continuation tests. Two existing
  Unix-listener tests fail with environment EPERM and remain unskipped.
- Re-run the unchanged full project gate: compiler identity passes, then the
  reviewed source snapshot refuses its discovery ceiling, unlisted files and
  stale digests before formatting, Clippy or complete workspace qualification.

## 2026-10-11: train codecs and bound monitors from sharded and adapted checkpoints

- Add explicit `--checkpoint-source` selection to both learned training commands,
  preserving existing operands, plan schemas and artifact formats. A shared
  closed manifest admits a single or indexed base and optional static adapter.
- Reuse the original configuration, index, numerical reader and LoRA merger.
  Preflight complete corpus work, tokenizer/binding metadata, adapter identity
  and merge work before tensor access. Conjoin caller/manifest limits across
  every base and adapter read, and retain original work on failure.
- Pass all 32 distinct command regression functions, including nine new tests
  covering every base/adapter combination and actual codec-to-monitor files.
  Independent effective tensors and sampled quiet/hold oracles verify complete
  binding; changing only the final value adapter preserves the other three tap
  evaluations and prevents monitor export. No model or resource ceiling changes.

## 2026-10-11: run native helpers from sharded checkpoints with static LoRA

- Connect the complete registered base-shard set and a saved plain adapter to
  the original native evaluator. Retain the original shard and merge receipts,
  independent base/adapted identities, complete tokenizer and monitored verdict.
- Let the existing `/4` worker manifest use its explicit sharded weights form.
  All configuration, merge-work and label checks precede weight reads; all
  handles are admitted before base scalars. One original read allowance spans
  the base and adapter, with failed reads and merge reservations retained.
- Pass all nine new public/spawned-worker tests, 15 existing executable worker
  regressions and 110 native-helper unit tests on qualified nightly-2026-09-08.
  Real nonzero adapter weights change computed Allow/Deny; later missing or
  malformed shards, adapter failures, held monitoring and exhausted process
  allowances emit no commitment. Complete project qualification remains separate.

## 2026-10-11: bind exact Unicode tokenization across native checkpoint workflows

- Add explicit GPT-2 and Llama-3 Unicode-17 pretokenization to the original
  bounded byte-BPE owner, with exact grammar priority, original IDs/spans,
  named-control isolation and unchanged raw-byte behavior.
- Freeze official Unicode category, whitespace and simple-fold data with
  source hashes, the complete Unicode license and an offline development
  generator. No regex engine or runtime dependency is added.
- Admit only the exact corresponding Hugging Face pipelines and bind grammar,
  Unicode version and original extensions in `FABBPE05`. Keep raw archives
  byte-identical and reuse complete monitor/recovery tokenizer binding.
- Connect explicit selectors to native single/sharded workers, both training
  commands and publication. Mismatched pipelines refuse before weight reads;
  grammar-only substitutions refuse at complete artifact binding or recovery.
- Pass all 14 Unicode integration tests, 61 tokenizer unit tests, 13 worker
  configuration tests and actual monitor-training/publication consumer tests.
  Final combined integration and native-helper selections pass 46 and 110 tests.
  The learned-publication selection passes 32 tests; two existing listener tests
  remain blocked by environment EPERM. The unchanged full project gate passes
  compiler identity, then refuses its reviewed source snapshot before formatting,
  Clippy and complete workspace qualification.

## 2026-10-11: yield during native helper tokenization before monitored inference

- Add explicit cooperative evaluator and peer entry points around the original
  tokenizer/text-admission owners. Preserve exact complete worker input and
  yield after at most 256 cursor advances, including a zero-inference handoff.
- Make the actual native worker charge these quanta to its existing process-step
  budget and check its same absolute deadline before and after each call.
- Retain original tokenization work on failure/cancellation, preserve caught
  interruption and sent-commitment state, and keep fresh synchronous entry points
  and learned sidecar polling unchanged.
- Pass nine new public tests, all 110 native-helper unit tests and 15 executable
  checkpoint/LoRA/static-RoPE worker regressions. Deadline expiry during BPE and
  at handoff prevents the first native token; exact binary input still drives
  original Allow/Deny and complete commit/reveal.

## 2026-10-11: train original learned codec files from checkpoint token documents

- Add the six-path `train_learned_kv_codec_from_checkpoint` command, connecting
  actual configuration/weights and original token documents to the existing
  cooperative capture and fitting owner, independent binding JSON and fit archive.
- Admit complete inference, original fitting, source-retention and output costs
  before weights; expose the unchanged fitter estimate and decoder cache metadata
  without creating another numerical implementation.
- Preserve complete and failed population/work diagnostics, cancel active capture
  on a closed progress sink, and save exclusively without overwriting, retrying
  fitting or refunding work after an output failure.
- Pass all 12 new codec-command tests and ten existing monitor-command tests,
  including actual command-to-command file consumption and original operator
  quiet/hold behavior with independent sampled decoder oracles; pass 39 original
  codec, fit-replay, decoder and static-RoPE regressions.

## 2026-10-11: train complete K/V monitor artifacts from actual checkpoint files

- Add a closed eight-path offline training command using original configuration,
  streamed weights, explicit tokenizer, independently verified codec fit,
  complete K/V capture, original fitting/calibration and held-out evaluation.
- Admit the full population and all work before weight I/O using the original
  decoder estimator on the negotiated profile. Preserve failed tap denominators,
  exact diagnostic scores and spent allowances; export `FAKVMON2` only for a
  completely accepted roster.
- Save bounded reports and monitor artifacts with exclusive creation and file
  sync, retaining diagnostics on failure without overwriting or refitting.
- Pass all ten new file-backed command tests and 91 selected public integration
  tests, including actual operator-loaded quiet/hold and independent decoder
  work-count checks. Add command and connected workflow documentation.
- Final targeted execution passes 133 runtime tests. Two existing Unix-listener
  tests remain blocked by EPERM; the unchanged full project gate passes compiler
  identity and refuses its reviewed source snapshot before workspace qualification.

## 2026-10-11: exact trained monitor assets at the publication operator

- Export accepted complete K/V campaigns as bounded `FAKVMON2` artifacts with
  exact model weights, tokenizer semantics, codec basis/provenance, probe words
  and operational caps, using the original replay model/policy writers.
- Verify canonical embedded JSON and complete independently supplied assets at
  the actual learned operator before generation. Preserve legacy JSON, original
  replay encoding and all existing numerical/effect owners.
- Pass eight public artifact tests, 44 campaign/codec/replay regressions and
  three actual loader tests with original sampled quiet/hold behavior,
  unused-weight substitution and inconsistent embedded-policy controls.
  The learned-command selection passes 32 of 34 tests; the same two existing
  real Unix-listener tests remain blocked at listener creation by EPERM.

## 2026-10-11: explicit learned stream finish and exact receipt recovery

- Add predecessor-bound finish selection to the existing learned publication
  command, using a fresh native review and separate human approval after the
  original confirmed message, with no new token generation or message append.
- Preserve full cumulative frame boundaries and charges, current-policy checks,
  original source and numerical allowances, finite recovery reserve and exact
  terminal receipts, including admission refusal without a FrozenAction.
- Add eight real-owner tests for full-capacity finish, both human decisions,
  unconfirmed and wrong predecessors, capacity refusal, current policy, cancelled
  native work, original deadlines and exact no-write recipe mismatch.
- Pass all eight new finish tests on the qualified nightly. The learned-command
  selection passes 29 of 31 tests; two existing Unix-listener tests remain
  blocked at listener creation by environment EPERM. All 15 durable learned
  text stream integration tests also pass.

## 2026-10-10: trained K/V campaigns and actual operator monitor export

- Capture original complete-prefix final K/V frames across every model layer,
  then reuse original fitting, calibration and held-out evaluation with complete
  populations and persistent aggregate work admission.
- Export only a fully accepted roster into original learned monitor/policy and
  unchanged monitor JSON. Preserve failed tap counts, exact coefficients, runtime
  budgets, immutable model ownership and explicit provisioning limits.
- Pass twelve public campaign tests, three actual operator-parser/generation
  tests and the campaign authority compile-fail check, including learned-signal,
  final-evaluation and last-tap-budget causal negatives.
- Final targeted validation passes 69 runtime tests and three compile-fail checks.
  Two real Unix-listener tests remain blocked by EPERM; the unchanged full gate
  refuses the reviewed source snapshot before later workspace qualification.

## 2026-10-10: progressive native review in learned publication

- Add closed learned-publication schema /2 with exact retained K/V residual
  priority, fixed round IDs and complete future evaluator/window reservations.
- Drive original coarse abstention, paid residual refinement, fresh native review
  and independent human publication through one sealed original sequence. Keep
  cumulative disclosure/work/poll limits and the version 1 contract unchanged.
- Pass eighteen of twenty compiled learned-command tests, including seven new
  progressive cases. The two actual peer-listener tests remain blocked by EPERM.
  Preserve the original source-history ceiling and complete native-work oracles.

## 2026-10-10: atomic learned startup and post-read source freshness

- Fix valid learned publication startup failing with WrongState by installing
  the terminal reserve before learned Enable in the first canonical image.
- Pin the exact reserve from the same original locked recovery history before
  replay, cleanup or fence, retaining all independent guards and recovery floors.
- Check the original policy lease after read/parse/persistence and post-read
  clock acknowledgement, refusing expired observations before any token work.
- Pass all eleven direct/admission learned-command tests with real native review
  and two-key publication; retain the actual Unix-listener test, which still
  fails with environment EPERM. Keep nonzero K/V and complete native-work oracles.
- Pass fifteen learned-stream integration tests, including four new atomic,
  mismatch, no-write and exhausted-capacity recovery cases; pass six actual
  native LoRA helper tests under the qualified compiler. Correct fixture context,
  original refusal-stage, borrow and frozen-witness test expectations.
- Run the original project gate: qualified compiler identity passes; the reviewed
  source snapshot refuses unlisted files and stale existing digests before later
  workspace checks. Preserve the gate and record this qualification limit.

## 2026-10-10: learned generation in the original publication operator

- Add `create-learned-generated` with explicit primary model/tokenizer/sampling
  inputs, imported fit-archive replay against an independent binding, complete
  K/V probes and a real native model roster.
- Drive original generation, policy-only intake, native sidecar commit/reveal,
  independent peer human review and two-key publication. Preserve native
  ownership through stop/cancellation and terminal handoff.
- Add exact pending-generation continuation and receipt-only recovery, including
  retained numerical work, old-key refusal and original effect reconciliation.
  Pace idle protocol waits without spending fresh numerical polls.
- Add twelve tests for real imported-owner flows, admission/recovery boundaries,
  source changes and actual peer transport. Tests remain uncompiled/unexecuted
  because the execution service is unavailable; document complete input schemas
  and the current one-message, one-native-round profile.

## 2026-10-10: immutable plain-LoRA ingestion and original native helpers

- Import a strict complete plain PEFT adapter through the original scalar reader,
  preserving GQA/static RoPE and constructing a fresh model with newer model and
  profile generations. Bind complete merged weights into existing learned recipes.
- Add bounded slice/reader APIs with retained read charges and merge reservations,
  plus explicit native-helper manifest /4 and file bootstrap. Base and adapter
  reads share the original allowance; the existing monitored commit/reveal path
  executes the merged model.
- Add thirteen public decoder and actual-helper tests with independent numerical
  oracles, causal verdict controls, replay and negative budget/profile cases.
  Tests are authored and source-reviewed but uncompiled and unexecuted while the
  local execution service is unavailable.

## 2026-10-10: predictive mediated learned startup and recovery

- Compose required recipe-owned raw or owned K/V pre-output forecasts with the
  complete mediated guard set and optional marginal evaluator in one bootstrap.
- Add sealed cooperative, anchored and exact pending-reset recovery through the
  original learned cursor and fence, retaining predictor fingerprints, topology,
  authority floors, lost coverage, work charges and publication liability.
- Add a public native-review/publication and recovery harness plus compile-fail
  custody checks. Tests are authored and source-reviewed but unexecuted because
  the local execution service is unavailable; no new passing-test claim is made.

## 2026-10-10: explicit tokenizer JSON in operator publication recipes

- Connect the existing Hugging Face raw ByteLevel tokenizer importer to native
  single/sharded service recipes and generated publication recipes, with explicit
  format selection, bounded input reads and no parser fallback.
- Preserve legacy schemas and canonical tokenizer identity through partial
  generation recovery, original review, both publication keys and receipt reuse.
- Compile eleven new tests; pass seven covering admission and original durable
  execution, including six approve/reject/checkpoint combinations. Four complete
  service tests remain blocked by this environment's Unix-socket creation denial.
- Record 108 passing targeted tests and two compile-fail checks across the three
  increments. The unchanged project gate still rejects the installed compiler
  identity before formatting, Clippy or workspace qualification.

## 2026-10-10: mediated learned startup and reset recovery

- Atomically create learned generation, the complete native guard set, original
  topology and optional marginal evaluator before releasing owner/observer roles.
- Add sealed cooperative and anchored learned recovery with exact graph and
  availability requirements. Complete pending resets through the original
  transaction, retain unknown charges, and require fresh topology and both keys.
- Pass all 41 public tests across the new learned mediation harness and four
  surrounding recovery/startup harnesses. Cover actual publication, exact reset
  retry, bypass refusal, independent custody and no-write contract mismatches.

## 2026-10-10: static RoPE and independently configured native helpers

- Execute explicit linear and Llama3 frequencies through the original Q/K kernel,
  binding all scaling parameters into existing sampled, tokenizer, learned and
  durable archives while preserving exact unscaled representations and limits.
- Admit strict matching legacy/modern checkpoint declarations before weight
  reads. Add `fa.native-worker/3` so actual helpers independently pin the same
  profile with single/sharded checkpoints and native/JSON tokenizers.
- Pass 60 public integration tests, including 12 new numerical, archive and
  actual-process cases plus 48 compatibility checks. Retain monitoring holds,
  original commit/reveal and spent-work limits without default votes.

## 2026-10-10: atomic evaluated learned startup

- Create the learned generator, complete declared guards and independent
  evaluator in one original canonical bootstrap before exposing any owner.
- Bind recipe-owned policy sources to the separately declared guard exactly,
  install each source once and validate the final full contract before storage.
- Pass all 24 public guarded-recovery/startup tests, including four new startup
  cases with actual generation, policy-file refresh and both-key publication.
- Pass all 51 tests in eight surrounding integration harnesses. Keep positive
  fixtures within their existing effect budgets and test forecast crossings at
  review/authorization, including exact retry, retained liability and no effects.

## 2026-10-10: versioned forecast continuation after learned reset

- Add an independently pinned recipe option for raw and owned pre-output
  predictors to follow the original learned owner's restored source streams.
- Require a new accepted source event and advance the original forecast frontier
  by stream and sequence without refreshing evidence, jobs, work or pending state.
  Keep legacy recipe bytes and acknowledged forecast refusals unchanged on replay.
- Six public integration tests pass locally with actual reset, original RNG and
  sampling receipts, generated-request admission, exact recipe substitution,
  retained forecast loss, lifetime exhaustion and abandoned-output refusal.
  This is development validation, not detector or runtime qualification.

## 2026-10-10: composed learned-reset recovery

- Add sealed cooperative and anchored learned recovery with the complete
  independent evaluator and oversight-role contract.
- Complete pending resets in evaluated, raw-predictive and owned-K/V-predictive
  profiles through the original atomic reset-completion and recovery fence.
  Preserve unknown charges, pending forecasts, spent work and old-role revocation.
- Add public recovery/publication regressions and eight predictor reset/fault
  regressions. Correct helper commitment setup and test missing identity at the
  actual Continue/authorization boundary instead of proposal staging.
- Local development validation is reported separately in implementation status;
  historical qualification evidence and deployment claims are unchanged.

## Unqualified source addition: supervised learned reset and endpoint containment

- Expose paired learned capture/reset through actor supervision and connected
  and offline drivers while preserving mailbox tickets and original outcomes.
- Release abandoned reviews and permits after original reset; preserve pending
  external charges and require the existing endpoint fence on reconnection.
- Add typed learned advancement and connect learned automatic stops to the
  existing driver endpoint fence/drain path, including ordinary driver polling.
- Add original-flow supervision and learned-text reset regression sources.
  Compilation, tests, rustfmt and Clippy remain UNEXECUTED: remote RCH is absent.

## Unqualified source addition: paired learned containment reset

- Pair original learned KV/sampler checkpoints with the existing authority;
  require a fresh complete original audit before the original containment reset.
- Preserve abandoned numerical/telemetry spend, incident escalation, revocation
  floors and unknown effect charges. Require fresh resumed evidence and keys.
- Keep fixed automatic stops terminal and exclude cumulative audience streams.
- Author eleven positive/negative regression functions and a compile-fail case.
  Remote RCH cannot launch; compilation and Rust tooling remain UNEXECUTED.

## Unqualified source addition: computed durable learned congress

- Run frozen complete numerical helper rosters through the original coordinator
  and durable commit/reveal transitions, checking current source before scoring.
- Persist original review completion and refinement before applying a review;
  preserve complete archives and require a fresh round for each richer packet.
- Bound scheduled rounds and evaluations, refuse manual fallback for leased
  rounds, and retain completed work through cancellation and failures.
- Add actual uncertainty-to-publication and causal failure regression sources.
  Required RCH cannot launch; Rust compilation, tests and tooling are UNEXECUTED.

## Unqualified source addition: current durable learned sidecar plans

- Extend original durable sidecars with opaque current plan handles and a distinct
  creation record that compares exact generated payloads during original replay.
- Preserve the existing snapshot API, request-only journal records, independent
  mandatory recipe and concurrent learned text/stream integration.
- Return currentness-checked handles only after canonical acknowledgment; preserve
  storage ambiguity and prevent copied inputs from registering provenance.
- Add focused positive and negative regression sources. Required RCH cannot
  launch; compilation, Rust tests, formatting and Clippy remain UNEXECUTED.

## Unqualified source addition: cooperative durable learned recovery

- Add a locked, revision-checked recovery cursor over original learned journal
  events, with first-failure retention and cancellation by dropping the cursor.
- Require complete replay and an unchanged canonical image before the original
  durable recovery fence releases either role. Reuse the verified machine so
  finishing does not replay the learned history twice.
- Add seven unit tests, two text integration tests and two compile-fail cases
  for actual continuation, pending/unknown work, capacity and storage faults.
  Rust compilation, tests, formatting and Clippy remain UNEXECUTED.

## Unqualified source addition: cooperative learned congress execution

- Connect the actual learned congress/refinement driver to request admission
  and one-probe steps for every active member. Yield before queuing commitments.
- Preserve completed numerical work through cancellation, deadline expiry,
  source loss and poll exhaustion; incomplete rosters remain missing votes.
- Add and adapt regressions around partial work while retaining original
  refinement and two-key publication controls. Rust/RCH checks are UNEXECUTED.

## Unqualified source addition: cooperative original-protocol probe transport

- Drive request admission and each registered probe as separate host-visible
  steps, including when callers supply the maximum drive allowance.
- Freeze the original commit/reveal pair only after complete judgment. Release
  unfinished evaluation on cancellation or failure while retaining completed
  work, reports and the original missing-vote outcome.
- Strengthen fragmentation and request controls; add two cancellation tests for
  partially scored and judged-but-unsent work. Rust/RCH checks are UNEXECUTED.

## Unqualified source addition: cooperative sidecar probe evaluation

- Split original request admission from one-probe numerical advances while
  retaining the complete-roster verdict barrier and existing synchronous APIs.
- Add revision-checked progress and cancellation that releases unfinished
  source ownership without erasing completed observations, work or reports.
- Author seven integration tests for parity, early alarms, stale operations,
  exact input binding and cancellation through the original congress.
  Compilation, Rust tests, formatting and Clippy remain UNEXECUTED.

## Unqualified source addition: learned-generation checkpoint replay

- Add immutable recipe-bound checkpoints and bounded incremental reconstruction
  through the existing learned decoder, original sampler and complete audits.
- Preserve spent telemetry and numerical budgets; compare exact state before
  exposing a reconstructed owner. Retain holds and terminal stop behavior.
- Author eight Rust tests and four compile-fail cases. RCH/Rust are unavailable;
  no compilation, execution, qualification or durable-recovery claim is made.

## 2026-09-08: exact range witnesses

- Add finite half-open empty and exact-member witnesses with authenticated-marker requirements on capture and reuse. Detect membership, version and byte phantoms while preserving unrelated updates.
- Preflight aggregate retained members/bytes before cloning; report logical scan costs. Refuse conservative-summary completeness evidence without claiming to compute a summary.
- Retain the 511-test RCH gate, two causal mutation failures, 54 descriptive release samples, sole-process first capture and exact-binary allocation profile. Adapter authenticity, databases and production effects remain outside this reference boundary.

## 2026-09-08: observation algebra and bounded inventory loading

- Implement all thirteen pure transfer laws with retained origin, uncertainty, exact supplied bytes and cancellation obligations; repair captured-byte loss and idempotent union bounds. No physical decoder, helper or executor is activated.
- Read and validate bounded regular-file perimeter declarations with the complete effect catalogue and credential/trust metadata. FA-002 remains open for actual endpoint mediation.
- Retain the 499-test RCH gate, three causal mutation failures, 40 fixed descriptive timing samples, two sole-process first operations and exact-binary allocation profiles. Earlier failed attempts remain part of the evidence.
- Reopen FA-058 after fresh review found missing conservative invalidation measurement; repair the original harness and retain a new 499-test gate, 84 release samples, sole-process capture and exact-binary profile. Zero stale reuse is assertion-derived and scoped to 60 selected oracle comparisons.

## 2026-09-08: exact-value and absent-key witnesses

- Retain exact bytes, versions and query roles; bind absence to a complete declared authenticated domain and terminal frontier. Preserve reuse for unrelated changes while refusing stale snapshots and unknown closure.
- Add independent store comparisons, semantic/membership/limit controls and two causal guard-mutation failures. The 458-test RCH gate, 72 descriptive release samples, sole-process first capture and exact-binary allocation profile are retained.
- Correct the refusal-case captured-byte label and rerun affected evidence. Adapter authenticity and production cache/dispatch remain outside this reference contract.

## 2026-09-08: evidence views and registered trace independence

- Bind declared original/projection/transform/redaction/window metadata to exact submitted helper inputs, with private validated manifests and independent mismatch tests.
- Derive conservative trace reads from retained inputs and preserve all mutation/access, RNG, resource, authority, external and unknown ordering barriers; repair shared-domain cross-category collisions.
- Retain the 446-test remote gate, three causal mutation failures, 108 descriptive release samples, two sole-process first-operation observations and exact-binary heap profiles with zero-test baselines. These are reference-contract results, not production qualification.

## 2026-09-08: qualify generated format cases and the current nightly

Added deterministic schema properties with independent syntax and canonical-byte checks, plus isolated first-decode measurements for all three manual fixtures. The prospective rolling compiler passed **412 tests** and was frozen to `nightly-2026-09-08`; eight release cost cases passed again. Retained real heap allocation attribution and a harness baseline under the prior compiler, with source identity and overlap boundaries. [Qualification and raw failures](artifacts/execution/2026-09-08-history-format-qualification-receipt.json) distinguish the two compiler campaigns.

## 2026-09-08: bounded seeded replay and canonical draft documents

Added deterministic typed history replay over the existing action oracle, with bounded retained inputs and exact counterexamples. Implemented the three original draft JSON shapes under an explicit canonical byte profile, private validated payloads and independent manual goldens. Reused the strict syntax parser without sharing admission decisions, and repaired its diagnostic coordinates. The complete **406-test** RCH pass, eight release cost cases across 96 samples, the failed compile and two executed planted-regression failures are retained in [the receipt](artifacts/execution/2026-09-08-history-format-receipt.json). These are reference/compatibility results, without production differential, authentication, persistence or effects.

## 2026-09-08: explicit helper epochs and frontier boundary coverage

Required tokenizer, policy and model epochs now participate in exact whole-input witnesses. Added public tests for every submitted byte, omitted context, metadata and configured bounds, plus nonempty product-frontier closure, isolation and refusal atomicity. Clarified prefix obligations versus whole-stream completion without changing frontier behavior. The complete **373-test** RCH gate and tokenizer-neutralization counterexample are retained in [the receipt](artifacts/execution/2026-09-08-input-frontier-receipt.json), including the initial formatting failure. These are reference contracts, without provider or marker authentication.

## 2026-09-08: transition coverage, measured reference costs and perimeter declarations

Completed FA-001's executable transition-table and cost coverage: 107 callable state/method cells plus three explicitly unavailable preauthorization dispatch cells, and eleven fixed release cost cases across 102 samples. Added bounded FA-002 declaration/lookup semantics with independent scope, credential, bypass and capacity tests. An unmodelled nonbrokered bypass initially returned a classification; all unmodelled modes now refuse and full route lookup preserves the declared disposition. The causal one-guard regression and **362-test** full RCH pass are retained in [the receipt](artifacts/execution/2026-09-08-semantics-receipt.json), along with every failed gate/command attempt. FA-002's complete inventory and loading contract remain unfinished. These are reference semantics and descriptive costs, with no production or foundation-admission claim.

## 2026-09-08: exact action/permit reference boundaries

Added versioned immutable action specifications and opaque instance-bound permits over the existing reference rights ledger. Exact scope, target/resource versions, payload, declared witnesses, epoch, deadline and units must match before one-shot dispatch. Missing clock evidence refuses; cancellation cannot refund unknown effects. The original missing-clock counterexample, independent boundary tests and all failed gate attempts are retained with the corrected **335-test** full RCH pass in [the execution receipt](artifacts/execution/2026-09-08-action-receipt.json). Registry test sandboxes now include the real newly referenced result files; assertions and production checks are unchanged. Five repaired checker leaves/epics were reclosed after independent original-acceptance review and provenance prerequisite completion. FA-001 remains in progress; FA-053 remains blocked by the unadmitted pinned runtime closure. No production, canonical wire, cost, DSR rerun or release qualification is claimed.

## 2026-09-08: reconcile completed founding-source provenance

Independent review matched all five [retained 2026-09-07 source results](artifacts/execution/2026-09-07-founding-source-results.tsv) and [commands](artifacts/execution/2026-09-07-founding-source-commands.txt) to the immutable founding-file registry pins and documented read scopes. FA-052 is provenance-only completion: both founding repositories are complete; this does not qualify donor code, runtime closure, foundation admission or a production capability. No successful source read was repeated for this reconciliation.

## 2026-09-08: fresh-review regression repairs

Fixed explicit empty-domain closure in the reference frontier, duplicate Cargo identity collapse, incomplete dependency observations, hidden Markdown declarations, and ignored or conditionally unavailable named tests. Operator hashing now refuses non-regular inputs before launching the hash tool. Eleven regressions failed on unchanged implementation; the corrected complete RCH gate passed 319 tests. The two intervening formatting/test-compilation failures and exact baseline patch are retained. No assertions were relaxed and no external package or production feature was admitted. Corrected the README table and historical evidence labels; eight affected completion records were reopened and three scoped leaves independently requalified; five remain open under their existing obligations.

## 2026-09-08: four-step DSR qualification and six-hour reality check

DSR executed all four required checks on unchanged clean commit `3d8fd5a`, including the 298-test RCH gate. Raw logs and their checked hashes are retained. The reality check records zero production increments and restores full packet ownership and prerequisite links while preserving scoped reference work. The reviewed admission-order change passed a fresh 298-test RCH gate; final system-map and current-prose checks passed on the imported tracker. All 143 packets have full owners, with 319 live beads still open; graph repair is not implementation progress.

## 2026-09-08: system-map and vocabulary consistency

The owned gate checks layer/verb contracts, document command and Knowledge syntax, typed links and its epic reference. All 298 tests passed through RCH, including 28 new independent controls. Root rejected a fixture-specific workaround before qualification; the preceding Clippy failure remains retained. No production command or layer suite is added.

## 2026-09-08: executed DSR reference gate

All three required DSR checks passed on unchanged clean commit `2e609245`, including 270 tests through RCH. A fresh unknown-invariant injection reached the concordance check and failed with its named reason. The exact positive and negative logs are retained; the concordance epic is qualified. Production admission and release remain unfinished.

## 2026-09-07: runtime checkout resolution and current-count checks

The gate uses the actual invocation checkout and rejects stale or ambiguous current claims while preserving dated history. A real DSR run exposed the removed compile-time archive path; the repair and new receipt/path/fence regressions passed the complete 270-test RCH gate. The dedicated prose check supports post-execution documentation updates without crediting old tests to new source. DSR repeat and production admission remain separate qualification steps.

## 2026-09-07: owned concordance checker and admission discrimination

The gate now rejects missing or dangling founding mappings and compares real Cargo source, target, feature and edge observations through the shared admission evaluator. The complete isolated RCH run passed 248 tests. Three earlier failures are retained, including a source/path bypass found by unchanged negative tests and repaired before closure. Four shorthand concordance references missed by the preceding manual audit are corrected and checked. External packages and production release remain refused.

## 2026-09-07: explicit founding-concordance coverage

The normative heading grammar and direct typed mappings now cover all current required headings, invariants, hypotheses and packets. The source audit distinguishes founding ideas from engineering additions; the RCH gate passed 217 tests on the reviewed snapshot. Automated coverage enforcement remains a separate task.

## 2026-09-07: closed initial admission schema and byte binding

The gate consumes required local source/target/build/runtime-review fields and future external constraints, binds the reviewed source-manifest digest, and prevents silent removal of either required target profile. Dependency refusals now preserve all declared kinds/targets and missing or malformed evidence independently of input order. The isolated RCH gate verified 40 inputs and passed all 217 tests. This qualifies the initial schema leaf; full target/source discrimination, foundation admission and production control remain unfinished.

## 2026-09-07: reviewed source snapshots

The operator gate now requires exact source/build-input set and SHA-256 equality against a reviewed manifest. It refuses ancestor symlinks, unlisted/missing/changed files, excessive empty-directory traversal and hash-tool errors. The isolated RCH gate verified 39 inputs and passed all 199 tests; the exact receipt and raw log are retained as epoch4 artifacts. The outer source freeze and trusted operator tools remain assumptions; dependency admission and production qualification remain unfinished.

## 2026-09-07: capped reducer and owned registry gate

Added name-independent capped empirical reduction and an owned registry-core checker, including causal string/comment, module-scope, symlink and identity negatives. The gate now checks the qualified compiler identity and binds real Cargo metadata collection to the intended manifest. The complete isolated RCH run passed 56 reference unit tests, 16 integration tests, 102 xtask tests and 2 doctests. Both preceding failures and the exact passing snapshot are retained in the epoch3 execution artifacts. This is bounded reference and operator-check evidence; full dependency admission, concordance coverage and production control remain unfinished.

## 2026-09-07: full-input and frontier reference models; initial admission checks

Added bounded whole-input witnesses with private validated construction, independent projection/stage frontiers with explicit closing markers, strict JSON parsing and per-target metadata inventory checks in the existing xtask. The complete remote gate passed 44 reference unit tests, 16 integration tests, 69 xtask tests and 2 doctests on nightly-2026-09-07. The preceding Clippy failure is retained in artifacts/execution; epoch2-receipt.json binds the exact passing source. The unchanged lock guard still admits only the two original local packages. This does not complete general dependency admission or any production broker, capture, cryptographic or persistence feature.

## Reference implementation · 2026-09-07

Added a bounded frozen commit–reveal round in `fa-reference`, with membership fixed before commitments, missing reveals preserved, and invalid or duplicate reveals unable to replace accepted results. Its deterministic FNV comparison makes no cryptographic claim. Added containment-reset rights semantics: only undispatched reservations outside the retained checkpoint set are refunded; spent rights, epochs and dispatched/unknown liabilities remain, and the incident counter increases with overflow checked before mutation.

The isolated RCH gate passed 34 tests, formatting, compilation and Clippy on `x86_64-unknown-linux-gnu` under `nightly-2026-09-07`. Exact source, commands, the older-nightly pass and worker-pressure refusal are retained in `artifacts/execution/2026-09-07-reference-epoch-1-*`. FA-INV-010/034 now link scoped reference evidence. Production remains unimplemented; complete FA-056 and FA-108 acceptance is not claimed.

## 0.3 design revision · 2026-09-06

Put the two founding essays back at the center. Added the normative founding-ideas concordance (`docs/FOUNDING_IDEAS.md`, `registry/founding_concordance.json`) mapping 38 essay ideas, 6 syntheses, 8 deliberately non-literal imports and 8 engineering additions (raised to 9 syntheses and 25 engineering additions by the later batches below) to plan sections, invariants, hypotheses and packets; packet FA-103 keeps it complete. Recorded the chronology showing the essays precede most cited literature.

Plan: two founding commitments (F1 external one-directional control, F2 economical versioned replayable introspection) above the eight bets, each bet naming its founding root; new subsections for typed consequence classes (§9.8), the helper credibility economy with lead-time credit, influence caps and the andon budget (§9.9), escalation reports and quarantined post-round learning (§9.10), the manifold premise as hypothesis (§10.14), the sidecar-to-congress pipeline (§10.15), rewind as containment (§11.10), elicitation campaigns and activation signature libraries (§12.6), and surprise as a masking detector (§12.7); weight-exfiltration and guardrail-removal threat rows; three new rejected alternatives; control-overhead SLO; gates G2–G6 extended.

Registries: invariants FA-INV-031 through FA-INV-034; hypotheses H15 through H18 with research cards; packets FA-103 through FA-116; `SLO-CONTROL-OVERHEAD`; `F-ALIGN-FEEDBACK` source with head-commit pins; founding-idea tags on existing invariants and packets; ADR-015 through ADR-018; threat-model rows for helper hunting, activation masking, honeypot recognition, repetition after rewind and compliant-helper selection.

Execution: the 20 reference tests were executed on one operator host and passed; the complete local gate passed under `nightly-2026-08-31` after the documented `cargo fmt --all` preparation (the only source change), with all logs retained under `artifacts/execution/`. The host's rolling nightly lacked rustfmt/clippy binaries, recorded as a host defect. Registry statuses and `IMPLEMENTATION_STATUS.md` updated accordingly; the revision 0.2 preparation history is preserved verbatim.

Second batch (same day): plan §6.6 typestate purpose contexts, §7.10 model passports and identity liveness, §8.10 graduated autonomy, §8.11 fleet fence with acknowledgment frontier, §9.11 human members and two-key effects, §9.12 multi-party congress, §12.8 self-report consistency, §14.11 live canaries, §15.10 risk-theater detector, §17.9 control receipts, §17.10 assurance profiles, §19.9 concrete formal anchors, §20 preregistration ledger, §22.7 policy replay campaigns, §22.8 attack-capsule interchange; invariants FA-INV-035 through FA-INV-038; hypotheses H19 through H21 with cards; packets FA-117 through FA-131; `registry/experiments.json`; ADR-019 through ADR-022; threat-model rows for model substitution, operator misrepresentation, canary misuse, authority creep and non-propagating halts; fixed the duplicate §7.5 numbering (now §7.5 through §7.9).

Audit corrections (2026-09-07): added the `Deny` consequence and restated the reducer's output as one primary consequence plus annotations (plan §9.8, FA-104, beads); corrected the §7.1 claim that the reference model uses SHA-256/HMAC (it contains no cryptography); restated §19.2 to the reference model's actual scope; made §19.9 and the README formal-anchors text prospective (no `formal/` directory exists); repaired LaTeX braces in §10.2, §13.5 and §18.2; restated the receipt verifier's independence as sharing no decision, policy or authority code (types/formats only); replaced the README SLO table with the five registry targets; corrected essay quotations, the FI-A05 and FI-A13 paragraph locators and the precedence wording; retired `status` alongside the other superseded command names; aligned counts across README, registry README and revision notes.

Agent-legibility batch (same day): the system stated as one tower of nine layers with five rules (plan §6.7, §6.8); the `Knowledge` epistemic wrapper (§17.3); one address scheme, one verb vocabulary and one journal replacing the two inconsistent command lists (§17.2, §17.8); the situation report as the primary operational surface (§22.1); explain trees, `why-held`, typed affordances, `next`/`propose` with decision cards, rehearsal mode, annotations and handoffs, policy disclosure and actor precheck (§17.8); playbooks and what accretes (§17.11, §17.12); two rejected alternatives; invariants FA-INV-039 and FA-INV-040; packets FA-132 through FA-143; new `docs/SYSTEM_MAP.md`, `docs/AGENT_GUIDE.md`, `registry/system_map.json`, `registry/vocabulary.json`; ADR-023 and ADR-024; README section "Driving it as an agent"; AGENTS.md legibility rule.

Workspace: `.beads/` initialized with the revision 0.3 packets decomposed into self-documenting tasks with tests and logging (no cycles); AGENTS.md records the `br`/`bv` workflow and the concordance rule. README aligned with the plan (founding-ideas section, matching bets, plan §6.2 crate families, corrected claim boundaries).

## 0.2 design revision · 2026-09-06

Deepened the source review across the eight original ecosystem projects plus FrankenNetworkX and Doodlestein Self Releaser. Recorded fixed refs, implementation scopes and mismatches rather than treating README features as integrated guarantees.

Revised the architecture with epistemic MVCC, refinable judgment witnesses, product frontiers, an observation operator algebra, native progressive ATP/receiver-base transfer, authority graph compilation, sparse-kernel qualification, incremental supports/retractions, committed evidence views, sensitivity-aware compression, structural sharing, lawful trace quotient and nonresurrecting recovery.

Made the pure-Rust/nightly/closed-transitive-universe and operator-local release requirements constitutional. Added dependency blockers, a DSR required-quality fragment and an explicit blocked production release gate. Removed the active Python reference and hosted-runner workflow. Added a dependency-free Rust reference and local-gate source; compilation/tests were not run during preparation and no former results are carried over.

Expanded the roadmap to 102 packets and the invariant registry to 30 planned obligations. Corrected the source premise: the two founding repos are complete; there is no missing post.

## 0.1 initial design · 2026-09-06

Introduced the first combined external-helper/introspective-compression architecture, source review, research program, 52 work packets and Python reference. Those historical reference results apply only to the original file set, not this Rust rewrite.
