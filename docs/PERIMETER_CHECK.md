# Can the AI get round the gate?

A gate holds an AI only if the gate is the only way out. If the AI's own account can
rewrite the record, swap a judge's program or run as the reviewer, it needs no
approval: it changes the thing that gives it. The founding essay puts the controls
outside the model for exactly this reason. This command checks that they really are
outside its reach, for one deployment of the [live service](LIVE_ACTOR_SERVICE.md).

```sh
supervise_publication perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE \
  --groups none --runner RUNNER_PROFILE --observer OBSERVER_PROFILE \
  --operator OPERATOR_PROFILE --governor GOVERNOR_PROFILE --evaluator EVALUATOR_PROFILE \
  --protect /srv/fa/weights.safetensors
```

Run it as the operator, on the machine of the service, before you start the service and
after every change to accounts or files. It reads owners and permission bits and changes
nothing. It ends with an error if anything is open or cannot be decided, so a start
script can simply put it first. Give it the profile of every part that your deployment has:

```sh
supervise_publication perimeter … && supervise_publication serve-create …
```

## What it asks

| Route | Must be closed to the actor's account |
|---|---|
| `publication` | Changing the record, or anything in its folder |
| `approval` | Being the reviewer's user; replacing the reviewer's socket |
| `oversight` | Being the user of the operator, the governor or the evaluator; replacing one of their sockets |
| `evidence` | Changing the evidence the policy and the judges read, or the program of the [observer](WORLD_OBSERVER.md) that writes it |
| `judges` | Changing a judge's program, its folder or a file named in its arguments |
| `settings` | Changing the configuration, any profile named here or a file given with `--protect` |
| `service` | Being the service's user; changing the service's program |
| `commands` | Changing the runner's state, its returned results or the programs it starts |
| `secrets` | Reading the configuration, the record or the runner's state, which show the policy and the judges' questions |

Every folder and link on the way to a file counts too. A private file in a folder that
the actor may write to can be replaced, so it is open.

## What it answers

Each check is `closed`, `open` with the reason, or `unknown`. The actor's profile names
one user and one group. If a file is open to some other group, the answer depends on
whether the actor is a member, so say which further groups it has: `--groups none`, or
`--groups 1002,1003`. Without that, such a file is `unknown`, and `unknown` fails like
`open`. If `/etc/passwd` or `/etc/group` gives the actor a group that you left out, the
command refuses to answer. Accounts from a directory service are not in those files, so
there it has to rely on you.

If Docker runs on the machine, add `--protect /run/docker.sock`. Whoever may write there
can become the administrator.

The command cannot know which parts your deployment has. A runner, an observer, an
operator, a governor or an evaluator that you did not name was not looked at, and the
report lists it under `not_named`. `closed` says nothing about those. If one of them
exists, name it and ask again.

The report also holds the [perimeter inventory](PERIMETER_COVERAGE.md) of this
deployment, filled from what was found. A route is called `brokered_effects` only if
every check on it is closed. Otherwise it says `cooperative_gate`: the gate works as long
as the actor goes along with it.

`serve-…` commands print one warning when they start if their actor can plainly get
round them, for example because both run as the same user.

## What it cannot see

- **What the actor does without asking the gate.** An actor that may open connections can
  send data out while every check here is `closed`. The report lists each kind of effect
  that it did not look at under `not_covered`: messages to people, downloads, pictures,
  network requests, other files, code, databases, programs, devices, other agents, and
  machines or money. The inventory names them as uncovered routes, so nothing that reads it
  can take one for guarded. Close them yourself: an account of its own, no network, no
  passwords.
- Containers and further accounts that the actor can use. Give it none.
- Access lists, capabilities, network file servers and files that are already open can
  allow more than the bits show.
- What a judge or a command opens by itself. If a judge is a script that loads other
  files, name them with `--protect`.
- A change made after the look.

So `closed` means closed by owners and bits at that moment. The check finds the ways round
that a wrong folder or a shared account opens. It is not proof of isolation.

An actor in the service's group may be able to connect to the sockets of the people who
watch it. It is turned away there because the kernel reports its user. At the sockets of
the operator, the governor and the evaluator that costs nothing: only their own
connections count against `candidate_limit`. So the actor cannot close the way by which
it is stopped from another machine, gets new rules or is judged afterwards. The
reviewer's and the stop socket count every attempt. When they have none left, the run
ends. Put all these sockets into a folder that the actor may not enter.
