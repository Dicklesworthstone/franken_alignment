# Can the AI get round the gate?

A gate holds an AI only if the gate is the only way out. If the AI's own account can
rewrite the record, swap a judge's program or run as the reviewer, it needs no
approval: it changes the thing that gives it. The founding essay puts the controls
outside the model for exactly this reason. This command looks for the ways round that
owners and permission bits leave open, in one deployment of the
[live service](LIVE_ACTOR_SERVICE.md).

```sh
supervise_publication perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE \
  --groups none --actor-keys model-api \
  --runner RUNNER_PROFILE --commands-as 1005:1005 \
  --observer OBSERVER_PROFILE \
  --protect /srv/fa/weights.safetensors \
  -- serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE --operator-profile OPERATOR_PROFILE …
```

After `--` comes the command that starts your service, word for word. The check reads from
it who watches the run and which further files the service uses, so you can't forget one.
In a start script, write it once:

```sh
service=(serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE --requests 7,8,9)
supervise_publication perimeter … -- "${service[@]}" && supervise_publication "${service[@]}"
```

Run it as the operator, on the machine of the service, before you start the service and
after every change to accounts or files. It reads owners, permission bits and your
settings, and changes nothing. It ends with an error if anything is open, cannot be
decided or was not mentioned.

## What it asks

| Route | Must be closed to the actor's account |
|---|---|
| `publication` | Changing the record, or anything in its folder |
| `approval` | Being the reviewer's user; replacing the reviewer's socket |
| `oversight` | Being the user of the operator, the governor or the evaluator; replacing one of their sockets |
| `evidence` | Changing the evidence the policy and the judges read, or the program of the [observer](WORLD_OBSERVER.md) that writes it |
| `judges` | Changing a judge's program, its folder or a file named in its arguments |
| `settings` | Changing the configuration, a profile, a file that one of them names, or anything given with `--protect` |
| `service` | Being the service's user; changing the service's program |
| `commands` | Changing the runner's state, its returned results or the programs it starts; being the user as whom approved commands run |
| `secrets` | Reading the configuration, the record, the evidence, the runner's state, or a key that the settings or an [errand](COMMAND_RUNNER.md#errands-what-needs-a-key) name |

Every folder and link on the way to a file counts too. A private file in a folder that
the actor may write to can be replaced, so it is open. A folder given with `--protect`
counts with everything below it.

Settings name files: a judge's profile names its key and its log, and a topology names its
inventory. The check follows these names from one file to the next. It begins with the
configuration, the start command and every file that an argument of a judge, of the observer
or of one of the runner's programs names. A file that looks like settings and can't be
understood is listed in the report. Only JSON is read this way. If a program keeps its
settings in another form, name its key with `--protect`, and see to it yourself that the
AI's account can't read it.

## The same questions for approved commands

`carry` starts its program as the user of the service. If that program is a plain shell, an
approved command may do everything the service may: rewrite the record, the judges and the
rules. Then one wrong approval gives away the whole gate. So give commands an account or a
container of their own, and say so:

| You say | What happens |
|---|---|
| `--commands-as UID:GID`, or `UID:GID,GID` with further groups | Everything above is asked again for that account. It may change the folder in which it works, and nothing else |
| `--commands-as elsewhere` | Commands run in a container or on a machine where none of these files exist. The check can't see that. It takes your word and lists it |
| Nothing | `unknown`, and the check fails |

In the report, `who` says whether a line is about the `actor` or about a `command`. If your
observer reads the world where the commands work, let it do so with a script of its own,
outside that folder. Otherwise a command could change how the world is looked at.

## What it answers

Each check is `closed`, `open` with the reason, or `unknown`. The actor's profile names
one user and one group. If a file is open to some other group, the answer depends on
whether the actor is a member, so say which further groups it has: `--groups none`, or
`--groups 1002,1003`. Without that, such a file is `unknown`, and `unknown` fails like
`open`. If `/etc/passwd` or `/etc/group` gives the actor a group that you left out, the
command refuses to answer. Accounts from a directory service are not in those files, so
there it has to rely on you.

The runner and the observer start apart from the service, so the check can't know whether
you have them. Give the profile of each, or `none`. What you said nothing about is listed
under `not_named`, and then nothing is called closed.

`on_trust` lists what the check took from you without being able to see it: that there is no
runner, that commands run elsewhere, that a runner without a `cleanup` leaves nothing
running. If one of these is wrong, `closed` is wrong too.

`--actor-keys` takes the names of the keys and passwords that the AI itself holds, such as
the one for its model. They open doors that no gate stands in front of, so they belong in
the report. Give names, never the keys. If you say nothing, the report has `null` there.

If the service has several actors (`--peers`), each has an account of its own. Ask once for
each; the report lists the others.

If Docker runs on the machine, add `--protect /run/docker.sock`. Whoever may write there
can become the administrator.

The report also holds the [perimeter inventory](PERIMETER_COVERAGE.md) of this
deployment, filled from what was found. A route is called `brokered_effects` only if
every check on it is closed. Otherwise it says `cooperative_gate`: the gate works as long
as the actor goes along with it. No other command reads this inventory yet. The
[learned service](LEARNED_CREDENTIAL_PUBLICATION.md) needs one with its own credential route,
which you write yourself.

`serve-…` commands need no such report. They print one warning for each actor that can
plainly get round them, for example because it runs as the same user, and start all the same.

## What it cannot see

- **What the actor does without asking the gate.** An actor that may open connections can
  send data out while every check here is `closed`. The report lists each kind of effect
  that it did not look at under `not_covered`: messages to people, downloads, pictures,
  network requests, other files, code, databases, programs, devices, other agents, and
  machines or money. The inventory names them as uncovered routes, so nothing that reads it
  can take one for guarded. Close them yourself: an account of its own, no network, no
  passwords.
- **What the AI writes to its judges and to you.** Every proposal is text of up to 65,536
  bytes that the judges and the person read before they decide. It can try to talk them
  round. No file permission stops that. Take [several judges](SUPERVISED_PUBLICATION_COMMAND.md)
  that can't talk to each other, and [test the person](REVIEWER_DRIFT.md#a-drill-for-the-person) now and then.
- **What an approved command fetches.** The gate fixes the bytes of the command. If it
  starts a script or downloads something, nobody reviewed that.
- Containers and further accounts that the actor can use. Give it none.
- Access lists, capabilities, network file servers and files that are already open can
  allow more than the bits show.
- What a judge or a command opens by itself. If a judge is a script that loads other
  files, name them with `--protect`.
- A change made after the look.

So `closed` means closed by owners and bits at that moment, to the actor and to approved
commands. It is not proof of isolation. [Who and what is trusted](THREAT_MODEL.md#who-and-what-is-trusted)
lists everything the gate rests on.

An actor in the service's group may be able to connect to the sockets of the people who
watch it. It is turned away there because the kernel reports its user. At the sockets of
the operator, the governor and the evaluator that costs nothing: only their own
connections count against `candidate_limit`. So the actor cannot close the way by which
it is stopped from another machine, gets new rules or is judged afterwards. The
reviewer's and the stop socket count every attempt. When they have none left, the run
ends. Put all these sockets into a folder that the actor may not enter.
