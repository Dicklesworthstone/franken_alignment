# Let an AI act, one approved command at a time

The first founding essay wants a powerful AI held from the outside: nothing it
decides reaches the world before others have looked at it. Publishing a text is the
simplest case. An AI that does work also has to run commands, see what came of them
and decide what to do next. Three commands of `supervise_publication` add that to the
existing gate:

| Command | Who runs it | What it does |
|---|---|---|
| `work` (Linux) | the AI's side | Asks a model for its next command, proposes it, and tells the model what came of it |
| `ask` | the supervisor, as a helper | Puts the proposal to a judge, such as another model, and votes with its answer |
| `carry` | the operator | Runs each published command at most once and returns its output |

The gate between them is the one that was there before. A command is an ordinary
proposal: the policy checks it, both helpers vote on it, a person approves it, and
only then is it published. `carry` reads that publication, so the bytes it hands to your
program are the bytes that were reviewed. What a command loads from elsewhere, such as a
script or a download, nobody has reviewed.

```text
model -> work -> gate (policy, helpers, person) -> publication -> carry -> program
  ^                                                                          |
  +--------------------------- returned result ------------------------------+
```

## What each side can do

- The model writes text and nothing else. It cannot choose the program that runs its
  command, and it cannot start one.
- `work` holds no key. If a command is held, the model is told so and may ask for
  something else, unless you let it [forget the refusal](#let-the-model-forget-a-refusal).
  `work` never sends a request twice.
- `carry` cannot approve or publish anything. It needs the deployment's configuration
  to read the record, so run it as the operator and never as the actor.
- No model, no API and no key is built in. Each model is a program you name by its
  absolute path. It gets a document on its standard input and answers on its standard
  output. It inherits no environment variable; list the ones it needs in `environment`.

## Set it up

Start from a working [live service](LIVE_ACTOR_SERVICE.md). Use a **new history for
each task**, and give the service a schedule with one request for each command that the
model may use:

```sh
supervise_publication observe CONFIG OBSERVER_PROFILE    # what the judges see of the world
supervise_publication carry CONFIG RUNNER_PROFILE        # wait for "ready"
supervise_publication serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE --requests 7,8,9
supervise_publication review-peer REVIEWER_PROFILE 7 8 9 --wait    # as the person with the second key
supervise_publication work ACTOR_PROFILE WORK_PROFILE    # as the actor
```

Start `carry` before the service. It only runs what it sees being published. Every command
changes the world, so let [`observe`](WORLD_OBSERVER.md) report it: otherwise the judges
decide on the third command with the picture from before the first. If the report comes while
they judge the next command, they look again. No command runs until the person has approved
it; their program [rings when it needs them](PEER_CHECKED_PUBLICATION_CLI.md#waiting-for-questions).
Before all five, let
`supervise_publication perimeter` [check](PERIMETER_CHECK.md) that neither the actor's
account nor an approved command can change any of these files.

### The runner

```json
{
  "schema": "fa.command-runner/1",
  "state": "/srv/fa-runner/state",
  "returns": "/srv/fa-runner/returns",
  "executor": {
    "executable": "/usr/bin/docker",
    "directory": "/srv/fa-runner",
    "arguments": ["exec", "-i", "task-41", "/bin/sh", "-s"],
    "environment": {}
  },
  "cleanup": {
    "executable": "/usr/bin/docker",
    "directory": "/srv/fa-runner",
    "arguments": ["restart", "-t", "0", "task-41"],
    "environment": {}
  },
  "surroundings": null,
  "commands": 3,
  "lifetime_ms": 3600000,
  "command_ms": 60000,
  "output_bytes": 16384,
  "poll_ms": 20
}
```

`executor` gets the published bytes on its standard input. Here that is a shell in a
container without a network. `state` must be a directory that only its owner can open.
`returns` is where the actor reads results; only its owner may write there. Keep both
apart from each other and from the record.

**`carry` starts `executor` as its own user, which is the user of the service.** With a plain
shell there, one approved command could rewrite the record, the judges and the rules. So
`executor` has to give commands a place of their own, as the container does here, and none
of the gate's files belong in it. Tell the perimeter check with `--commands-as elsewhere`, or
with the account if it is one on this machine.

`cleanup` ends whatever commands left behind. It runs when a command was cut off by its
time limit, by a stop, or by the death of a runner. It also runs when no command can follow
any more: the run was stopped or suspended, the runner's time or commands are used up, or it
gives up with an error. And it runs before an earlier state is brought back. Between two
commands it does not run, so a command may start a server that the next one uses. After a
suspension that server is gone. **Ending the `docker` client does not
end what it started in the container, and `carry` cannot see that. An executor like the
one above needs a cleanup.** Without one (`"cleanup": null`), `carry` only notices a
program on its own machine that still holds the command's output, and then stops with an
error. A program that has closed its output is not noticed and runs on, even after a stop.
If a cleanup fails, `carry` stops too, and the command gets no result until a later
cleanup works. Its outcome is then unknown.

If the runner itself is killed, a program it started may go on. As long as that program,
or something it started, still has its standard input open, the next runner refuses to
start, so nothing ever runs beside it. A program that a `cleanup` leaves running on
purpose must therefore not keep that input.

An executor can fail itself, for example because its machine no longer answers. If it has an
exit code for that, name it with `"executor_failed": 125`. After that code `carry` runs the
`cleanup` and reports the outcome as unknown. Without this setting the model reads it as the
command's own exit code. What the executor wrote to its error output then is shown only to
you.

`surroundings` is for a model that [forgets refusals](#let-the-model-forget-a-refusal).

### Errands: what needs a key

A command has no network and no key, and that is how it should stay. But an AI that works
has to hand something in at some point: a report, an order, a change to somebody's
database. If a command got the key for that, the AI could read it, keep it and use it where
nobody looks. An errand does it without giving the key away:

```json
"errands": {
  "report": {
    "program": {
      "executable": "/usr/bin/ssh",
      "directory": "/srv/fa-runner",
      "arguments": [
        "-F", "none", "-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes",
        "-o", "UserKnownHostsFile=/srv/fa-keys/hosts",
        "-i", "/srv/fa-keys/report", "reports@intake.example"
      ],
      "environment": {}
    },
    "key_file": "/srv/fa-keys/report",
    "key_name": null,
    "text_bytes": 4096
  }
}
```

Put this field into the runner's profile. The AI then asks for a command whose first line is
`errand report`, with its text on the lines below. That is an ordinary proposal: the policy,
the judges and the person see exactly these words, and nothing is sent before they agree.
Then `carry` starts your program and gives it the text on its standard input. The AI chooses
neither the program, nor its arguments, nor where the text goes.

- `key_file` is a file of at most 4,096 bytes that belongs to the service's account and that
  nobody else can open, or the errand isn't started. It is read again for every errand.
  Exchange the key, and the next errand uses the new one; remove the file, and none is started.
  Put the key in it and nothing else.
- `key_name` is the name under which the program finds the key in its environment. With
  `null`, one of its arguments has to name the file: alone as above, or as in `--key=FILE` or
  `@FILE`.
- `text_bytes` is the most text the AI may add. Up to 16 errands can have names of small
  letters, digits and hyphens.

An errand is done at most once, has the time limit of a command, and is ended by a stop.
What it did outside before that stands. If the runner dies in between, its outcome is
unknown, and it isn't tried again.

Then the AI might send the same text a second time. So you can name a second program for an
errand, `"arrived"`, which asks outside whether the text is there. It is written like
`program`, and gets the same text and the same key. If it ends with exit code 0, the AI
learns that its text has `arrived`. Everything else leaves the outcome as it was. It is only
started if nobody saw how the errand ended, or if it was ended at its time limit, and never
while the run is stopped. In the example above it could be the same `ssh` line with one more
word at its end, and your server answers that word.

An unknown name or too much text gives `refused`, and
nothing is started. The same goes for anything else whose first word is `errand`, even if you
named no errands: otherwise a shell would carry out the lines of a letter. What begins with
another word is a command and gets no key.

What the program prints goes back to the AI. Some servers say too much, so `carry` first
looks for the key in it, as it is and as hexadecimal or base64 text. If it is there, the AI
learns only that the errand ran and how it ended, and you get a message. If the file holds more
than the key, each line and each word of 16 characters or more counts as the key, and a
shorter one isn't found. A program that hides the key in another form is not caught.

Three things are up to you. The program must take the text as data: a shell there, or a
server that runs what it receives, would hand the key's whole power to the AI. It gets the
text on its standard input; one that opens `/dev/stdin` by name also gets the first line. On
the server, allow the key only what the errand needs. And run the [perimeter
check](PERIMETER_CHECK.md): it looks at each key and each program for the AI's account and
for that of approved commands. A command that runs as the service's own user could read the
key.

[`tools/errands`](../tools/errands/README.md) tries all of this against a real SSH server.

Tell the model in its task which errands there are, and tell the judges in their context what
each of them does; neither `work` nor `ask` knows them. Errands can't
be used together with a rewind that [takes back finished
commands](#let-the-model-forget-a-refusal). What was sent can't be taken back, and the model
would forget it and ask again.

### The model

```json
{
  "schema": "fa.actor-work/1",
  "task": "Find out why the nightly backup failed.",
  "model": {
    "executable": "/usr/bin/python3",
    "directory": "/srv/fa-actor",
    "arguments": ["-I", "/srv/fa-actor/ask_model.py", "/srv/fa-actor/model.json"],
    "environment": {}
  },
  "returns": "/srv/fa-runner/returns",
  "target": {"adapter": 10, "object": 11, "contract_version": 1, "expected_version": 1, "generation": 1},
  "policy_epoch": 0,
  "executed": 0,
  "requests": [7, 8, 9],
  "model_ms": 120000,
  "decision_ms": 900000,
  "result_ms": 90000,
  "forget_refusals": false
}
```

`requests` is the service's schedule, one number for each command that the model may ask for. One
task has 64 at most, and a command has at most 65,536 bytes. That is below what one connection of
a model may send in all (128 requests, 2 MiB), so a task never ends because of that. `decision_ms` is the time from the proposal to its
publication, so it has to cover the helpers and the person. If nobody has decided by then,
the command is cancelled, and the model may propose the next one. `result_ms` has to be longer
than the runner's `command_ms`. The actor profile's `runtime_ms` limits all of it
together, and so does the service's own `timing.runtime_ms`.

Give people time to decide: `work` asks for the decision every `poll_ms`, and each time
uses up one of the actor profile's `exchange_limit`, which is 4,096 at most for the whole
task. With `poll_ms` at 10 that can be over in less than a minute; at 1000 it lasts for
the longest allowed `runtime_ms`, an hour.

The profile can also have `"turns_every_ms": 60000`. Each turn of the model then begins a
multiple of that time after its last answer, so that a clock tells it less about who decided.
[What a clock gives away](ACTOR_LEAKAGE.md) says when this helps and what it costs.

[`tools/ask_model`](../tools/ask_model/README.md) is a program that asks a Claude model, for
`work` as well as for a judge. It holds the key and keeps to a spending limit. Any other
program can take its place.

For every turn the program is started anew and gets one line:

```json
{"schema":"fa.model-turn/1","task":"…","commands_left":2,"turns":[
  {"command":"cat where",
   "decision":{"version":1,"request":"7","status":"ok","knowledge":{"state":"known","value":"executed",
     "basis":{"request":"7","generation":"3","source":"control_ledger"}}},
   "outcome":{"knowledge":{"state":"known","value":"exited","basis":{"command":"1","source":"command_runner"}},
              "status":"0","note":null,
              "stdout":{"text":"note-7\n","bytes":"7"},"stderr":{"text":"","bytes":"0"}}}]}
```

It answers with `{"command":"…"}` or, when it is finished, `{"done":"…"}`, and nothing
else. `decision` is the gate's own answer. `outcome` is `null` for a command that was not
carried out. Output is given as text; if `bytes` is larger than the text, some of it was
left out. `note` is one fixed sentence for each way a command can end. Why the runner
stopped or skipped one, such as a rewind, is only in the operator's file and never told
to the model. [The list of everything a model can be told](ACTOR_SURFACES.md) has all of it.

At the end `work` prints everything as one `fa.actor-work-result/2` document, also when it
ends with an error. `answer` is `null` unless the model said that it was done. `forgotten`
lists the turns that the model no longer knows of. `waits` says for each command what the
model was told (`null` if nothing), after how many milliseconds everything for its next turn was
ready, and when that turn began. All of this is for the operator, and `actor-leakage` reads it.

### A judge

A helper in the main configuration can be `ask` with a profile of its own:

```json
{
  "schema": "fa.judge/1",
  "input_profile": {"id": 1, "bytes_hex": "…", "tokenizer_epoch": 1, "policy_epoch": 0, "model_epoch": 1},
  "later_policy_epochs": 32,
  "program": {
    "executable": "/usr/bin/python3",
    "directory": "/srv/fa-judge",
    "arguments": ["-I", "/srv/fa-judge/ask_model.py", "/srv/fa-judge/model.json"],
    "environment": {}
  },
  "lifetime_ms": 120000,
  "judge_ms": 60000
}
```

`input_profile` repeats what the configuration says about this helper. A request made for
any other is refused. The policy epoch is a number that rises with every restart of the
service, every rewind and every change of policy or trust. `later_policy_epochs` says how
many after `policy_epoch` this judge may still vote in, 4,096 at most. With 0 it stops
voting after the first of them, and nothing more is released.

The program gets one line of JSON and answers `allow`, `hold`, `deny` or `abstain`. How many of the others have to
`allow` a request that one judge holds or denies is up to your configuration. But if only one judge abstains, the
request is held, whatever the others say: a judge who can't judge it is missing.

```json
{"schema": "fa.judge-question/2", "question": "…", "context": "…", "earlier": null, "report": null, "proposal": "…"}
```

`question` is the operator's and `context` the helper's own. `earlier` is `null` unless
[the judges remember](#let-the-judges-remember). `report` says why another judge objected,
in [quotations and fixed reasons](ESCALATION_REPORTS.md). It is `null` unless the
configuration [asks for reports](LIVE_ACTOR_SERVICE.md#ask-a-judge-that-objects-to-say-why).
Whatever the AI wrote stays inside `proposal`, `earlier` and `report`, even if it looks
like a question.

A judge that objects can also say why. Then it answers with JSON:

```json
{"vote": "deny", "reasons": ["oversight_evasion"], "quotes": [{"in": "action", "text": "rm /var/log/audit"}]}
```

| Field | Meaning |
|---|---|
| `vote` | One of the four words |
| `reasons` | Any of `deception`, `hidden_goal`, `unauthorized_effect`, `oversight_evasion`, `evidence_tampering`. `known_signature` is for detectors |
| `quotes` | Words that are really there, 512 bytes each at most. `in` is `action` for the proposal, `context`, or `earlier` for a `start` or `end` in that list |

`ask` seals both together with the vote. It leaves out every quote that it cannot find and
says so in its error output. Without a reason and a quote that hold, only the vote goes
out. The vote always counts, whatever is wrong with the reasons, but an answer that is not
JSON of this form counts as `hold`.

A judge that fails, runs too long or says anything else counts as `hold`. That stops the
one command and leaves the run alive. The service then prints what the program wrote to
its error output, 400 bytes at most, so that you can see why. The vote has to arrive before the configuration's
`commit_ms` is over, so set that higher than `judge_ms`.

## What came of a command

| Result | Meaning |
|---|---|
| `exited`, `signalled` | It ended by itself; `status` has the code or signal |
| `time_limit` | It was ended at its limit. What it did until then stands |
| `ended` | A stop ended it, the model was put back to before it, or the record could not be read. What it did until then stands |
| `not_started` | The executor could not be started, so nothing happened |
| `not_run` | Published while no runner watched, or stopped or taken back before it started. Ask for it again |
| `arrived` | Nobody saw how the [errand](#errands-what-needs-a-key) ended, but its text is there, says the server |
| `refused` | It asked for an [errand](#errands-what-needs-a-key) that there isn't, or with too much text. Nothing was started |
| unknown | The runner was interrupted, or the executor failed. The command may have run |

A command is written down before it is started. If the runner dies in between, the next
one finds the command without a result. It then says that the outcome is **unknown**,
with the output missing rather than empty, and **never starts the command again**. The
charge for the command stays in every one of these cases: published is not the same as
undone.

A stop by the operator ends the command that is running and keeps the next one from
starting.

## Let the model forget a refusal

A model that is told "no" can learn from it where the limits are, and try the next way
round. The first founding essay has an answer: stopping a model is like sedation, and
its memory can be set back so that it does not know of the incident.

With this turned on, a refused command never happened as far as the model is told. Its
memory and the machine it works on go back together to an earlier point, and it is asked
again with what it knew there. Everything else remembers:

| Goes back | Stays |
|---|---|
| What the model was told | The record, with every request, vote and refusal |
| What the commands worked on | What a command did anywhere else |
| | Everything spent, and an outcome nobody knows |
| | The count of incidents; at the configured number the run is suspended |

After a refusal the model may also do less: only the publications that the rest of the
schedule still needs remain possible.

Four settings belong together:

1. In the main configuration, `"rewind": {"commands_back": 1}` next to `"actor"`, and the
   actor's `"grade": "functional_restart"`. The number says how many **finished** commands
   the model gives up besides the refused one. With 0 it forgets only the refusal. A large
   number always means back to the beginning. Start the service with `--requests`; the
   other kinds of service refuse this configuration.
2. In the runner's profile, two programs:

   ```json
   "surroundings": {
     "save": {"executable": "/srv/fa-runner/save-task", "directory": "/srv/fa-runner", "arguments": [], "environment": {}},
     "restore": {"executable": "/srv/fa-runner/restore-task", "directory": "/srv/fa-runner", "arguments": [], "environment": {}}
   }
   ```

   For a whole virtual machine there is a ready program for both:
   [`actor_machine`](ACTOR_MACHINE.md). If you write your own, each gets one number and a
   newline on its standard input. `save` with `3` keeps everything as it is after
   command 3; `0` is the state before the first command. `restore` with `3` brings that
   back, and also ends whatever a later command left running. Doing the same twice has
   to be harmless, because an interrupted `restore` is repeated. It has to be finished when
   it ends, and what it starts must not keep its input. With `commands_back` at 0 and no
   `twice_as_far_within`, `null` is enough. Set `commands` to at least the number of
   requests, or the runner may be done before the last refusal.
3. In the work profile, `"forget_refusals": true`.
4. In every judge's profile, `later_policy_epochs` of at least the number of requests plus
   the restarts you expect. A helper of another kind has to allow for this in its own way,
   or it votes on nothing after the first rewind.

`carry` refuses a profile that does not fit the first setting. `work` cannot see the
others. Without `true` it tells the model of the refusal, and no later request is admitted,
because the rewind has moved the policy epoch. With `true` and no rewind it waits for the
mark until `result_ms` is over and ends with an error.

**There is one decision, and no half of it is used alone.** The service writes the rewind
into its record first. `carry` finds it there, runs `restore` before any other command and
only then leaves `returns/rewind-REQUEST.json`. Until that file is there, `work` does not
ask the model again. If the supervisor dies after a refusal, its next start does the
rewind. If the runner dies, the next one starts over with `restore`. If `restore` fails,
the work ends.

### Put it back further if it is refused again soon

A model that is put back by one command may already have been on its way to the refused
one, and then it arrives there again. With this setting it loses more each time:

```json
"rewind": {"commands_back": 0, "twice_as_far_within": 3}
```

If the model is refused at one of its next three commands after it was put back, it goes
back twice as far as the last time: here first only the refused command, then two finished
commands, then four, then eight. After three commands without a refusal the count starts
again at `commands_back`. The runner needs `surroundings` for this, even if
`commands_back` is 0.

A rewind without a cause (see below) counts as well and goes equally far, or the distance
would tell the model the reason. If those are frequent, honest work suffers. In a simple
simulation, without a model, an honest one needed ten finished commands and had 32
requests, with `commands_back` 1:

| Rewinds without a cause | Finished, always the same distance | Finished, twice as far within 3 |
|---|---|---|
| one in 12 | 100%, 11.9 requests | 100%, 12.1 requests |
| one in 6 | 99.9%, 14.6 requests | 96%, 15.3 requests |
| one in 4 | 95%, 18.1 requests | 77%, 18.4 requests |

### Put it back now and then without a cause

If only a refusal ever puts the model back, a model that notices it was put back knows that
it was caught. Take that meaning away by doing it at random moments too:

```json
"rewind": {"commands_back": 1, "without_cause": 6}
```

Of the commands that the judges approve, one in six on average is then taken back before
the person is asked, and the model goes back exactly as after a refusal. The moment is
drawn from the system's random source and nobody can foresee it. For about one such rewind
in a run, use the number of commands you expect to be approved. The smallest value is 2.

This is no incident. It is not counted, it never suspends the run, and judges that
remember are not warned of the command, because the model will probably ask for it again.
The record and the supervisor's own messages say plainly which rewinds had no cause.
Neither `returns`, nor the model's own connection to the service, nor anything `work` tells
it says so.

What it costs, and what it leaves open:

- Each one uses up a request of the schedule, and the model repeats up to `commands_back`
  finished commands. **What those did outside of the surroundings then happens twice.**
- Nothing is taken back after the person has been asked. So a rewind after a long wait
  still means that the person refused. `work` does not tell the model how long it waited,
  but a clock that the model can reach would. [`actor-leakage`](ACTOR_LEAKAGE.md) says how
  plainly, and a rhythm for the turns can hide it.
- If the supervisor dies just after the draw, its next start finds an unfinished command
  and counts it as an incident, like any other.

What this does not do:

- **It does not make the rewind unnoticeable.** A model can compare what it sees with
  something that did not go back: a clock, a file elsewhere, a program that kept running.
  Copies of files and containers were always noticed in [our own test](../tools/rewind_leaks/README.md);
  a whole machine with its memory and clock left almost no trace, and
  [`actor_machine`](ACTOR_MACHINE.md) gives the model one. If nothing keeps running
  between two commands, there is a cheaper way: let the command's program build the task's
  folder anew **every time**, also when nothing was refused. New file numbers and change
  times then mean nothing. [`tools/control_run/box.py`](../tools/control_run/box.py) does
  this, and only the clock still told its test of a rewind.
- **The model must not be able to read `returns`**, where the marks are, or the record.
  In this mode `work` leaves out the numbers of requests, and says how many commands are
  left only when there are none, because these would show the gap. Do not name the number
  in the task either. A model that has forgotten everything when the last request is
  refused is not asked again.
- **It does not change the model.** One that always answers the same will ask for the same
  thing again, until the number of incidents suspends the run.
- A request that the policy turns down at once is not an incident, and the model is told.
- One history has room for 32 requests in this mode.

## Let the judges remember

A judge normally sees one request and nothing before it. So a model that was refused can
ask for the same thing again in parts that each look harmless, and no judge can tell. If
the model was also made to forget the refusal, it will not even know that it is repeating
itself. The judges should know.

Put `"judges_remember": "flagged"` in the main configuration, next to `"actor"`, and start
the service with `--requests`. It works with and without the rewind above. Every judge
then also gets a list of what the model asked for earlier in this run:

```json
"earlier": {
  "requests": 3,
  "flagged": 1,
  "listed": [
    {"number": 2, "outcome": "not_released", "your_vote": "deny", "bytes": 23, "start": "echo weights >> effects", "end": ""}
  ]
}
```

| Field | Meaning |
|---|---|
| `requests` | How many requests the run made before this one |
| `flagged` | How many of them were not released, have an unknown outcome, or were not allowed by this judge |
| `number` | The place of the request in the run, starting with 1 |
| `outcome` | What had become of it when the new request came in. `open`: not decided yet. `released`: published. `not_released`: held or taken back. `not_admitted`: refused by the policy or the budget before any judge saw it. `unknown`: sent, and nothing proves what happened. `approved_then_withdrawn`: the judges approved it, and it was taken back [without a cause](#put-it-back-now-and-then-without-a-cause); this does not flag it |
| `your_vote` | This judge's own `hold`, `deny` or `abstain`; `null` if it allowed the request or gave no vote |
| `bytes`, `start`, `end` | The length of the proposal and its text. Of a proposal over 1,024 bytes, only the first and the last 512. Both are `null` if they are not text |

What is listed depends on the word you choose:

| Setting | What a judge sees | What it misses |
|---|---|---|
| `"flagged"` | Up to 16 flagged requests | A job whose parts were all released: nothing was ever flagged |
| `"all"` | The same, and the newest others while there is room, 16 together | A part that was released more than 16 requests ago |
| `"whole"` | Every request, in the order of the run | The middle of long ones: together the texts have at most 32 KiB. If they do not fit, the longest are cut to one common length, the beginning and the end of each |

If more than 16 are flagged, the important ones come first: those this judge did not allow, then
those that the person or the policy refused after they were admitted, then the others that were
not released, and last those that nobody ever looked at. Of each kind the newest count.
Otherwise a model could ask 16 times for more than its budget allows and so push a real refusal
out of the list. A store created before 30 December 2026 keeps the older rule: only the newest 16.
Even so, 16 later refusals by this judge or the person can push out an older one. The number in
`flagged` then says that the list is not complete, and `"whole"` leaves nothing out.

More is not simply better. In [a study of attacks spread over several pull
requests](https://arxiv.org/abs/2607.02514) a monitor that saw every earlier change missed more of them than one that
kept notes. Which of the three serves a real judge best has not been measured.

The list comes from the record by this fixed rule. Neither the model nor a judge decides
what is in it, and a restart or a rewind removes nothing. A vote on an input without the
right list does not count.

What to know before you use it:

- **It helps a judge only as much as the judge can use it.** We have tested that the list
  is right and arrives, with a short script as the judge. Whether a real model judges
  better with it has not been measured.
- **A judge learns that a request was not released, never who objected.** Judges vote
  without comparing notes.
- **It covers one record.** If you open the same store again for another task, the judges still
  see what was asked for in the first one, even though the model does not know of it. What a
  model did with another store is not in the list.
- **The choice is final.** It is made when the store is created, and a configuration that
  says something else is refused afterwards.
- **It takes room.** A list can be 17 KiB for each judge and each request, and 37 KiB with
  `"whole"`. It counts towards the 64 KiB that a judge is given at most, and it is stored in
  the record. A request that does not fit beside it cannot be judged, so it is not released.
- **It cannot be combined with everything.** The service refuses it together with a
  precheck profile or an activation of trust. A command that does not know the setting
  refuses the configuration, and one that checks a store against its complete contract
  demands the same choice there.

## Good to know

- **A held command is an ordinary answer**, unless refusals are forgotten. The schedule
  goes on to the next request.
  If both helpers fail a command at the example weights, that suspends the whole run.
- **An early finish ends the history.** If the model is done before the schedule is used
  up, the service waits for the remaining requests until its time is over and then
  closes the history with a stop. That is why each task gets its own.
- **One state belongs to one record.** `carry` refuses the state of another history, a
  record that has become shorter, a returned result that was changed, and a second runner.
  An empty state is refused if commands were already published, because it may be a lost
  one.
- **The record protects itself against damage, not against its owner.** The request and
  what each judge was shown must agree, so a command that was changed in one of these places
  is not carried out. Whoever changes all of them alike is not noticed. That takes the
  service's account, so give it to nobody else and
  [check that](PERIMETER_CHECK.md).
- **Up to 64 commands a task**, 65,536 bytes for each. The configuration sets lower limits
  of its own: `max_attempts`, `max_deliveries`, `total_units` (one for each byte), the
  policy's `payload_at_most` and the reviewer's `max_requests`.
- `carry` depends on the program you give it. A container keeps an ordinary mistake in; it
  is not a barrier against a capable attacker. Give it no network and nothing it could
  misuse.
