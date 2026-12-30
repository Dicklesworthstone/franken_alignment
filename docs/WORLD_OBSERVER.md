# Keep the judges' picture of the world up to date

The judges and your rules decide on an evidence file: what the world around the AI looks
like, collected by something other than the AI. If you write that file once by hand, they
decide on an old picture. `observe` runs a program of yours again and again and turns what
it prints into evidence.

```sh
supervise_publication observe CONFIG OBSERVER_PROFILE
```

It holds no key and can approve nothing. Start it before the service, as the same user, and
let it run as long as the service does.

| Your program | The evidence |
|---|---|
| reports something new | gets the next version. The judges [look again](#when-the-world-changes-during-a-review) |
| reports the same as before | stays, and is written once more as a sign of life. Running reviews go on |
| fails, is too slow, or says something malformed | stays without a sign of life. After `max_silence_ms` the service trusts it no longer and [waits](#when-the-observer-is-silent) |

So a dead observer never looks like a quiet world.

## When the world changes during a review

What was said about the old world does not count for the new one. If the judges had agreed,
or were about to, they look at the new version and vote again. A person who had already
approved is asked again, on a new connection. A "no" about the old version stays a no.

Judges look at one request at most four times. If the world has changed each time, or if the
time left is too short for another review, the request is cancelled and the AI's next one
gets its turn.

## When the observer is silent

If the evidence is older than `max_silence_ms`, nothing is judged, asked or sent. The service
says so, writes nothing into its history, and waits. A stop still works. When the observer is
heard again, the judges look, even if the evidence is the same as before: votes and approvals
from before the silence are lost. A judge's "no" from before it still counts. A request whose
time runs out meanwhile is cancelled. So is one that had already reserved its units, which
happens in the last moment before sending: it gets them back, and the AI can ask again.

This is about a request that the service has already taken in. A new one is not taken in
during the silence. The AI hears `unavailable`, without a reason, and can ask again.

Only silence can be waited for. If the file is gone, damaged, older than before or about
something else, the service stops the run, because then something is wrong that no sign of
life repairs. Without `max_silence_ms` the service expects no signs of life and cannot notice
that they are missing.

Both sections hold for the services that work with `CONFIG` and its judges. The service for a
learned policy ([guide](LIVE_LEARNED_OPERATOR.md)) neither looks again nor waits. There both
events still end the run.

## Settings

In the configuration of the service, `evidence_path` names the file `delivery.bin` in a
folder of its own, and `source` says how long the observer may be silent:

```json
"evidence_path": "/srv/fa/evidence/delivery.bin",
"source": {"max_silence_ms": 60000}
```

(`source` has more fields, see [the operator configuration](SUPERVISED_PUBLICATION_COMMAND.md#operator-configuration).)
The observer creates the folder. It refuses to start without `max_silence_ms`, because then
nobody would notice its death, and also if the value is less than twice the time of one
round (`every_ms` + `program_ms`).

The observer's own profile:

```json
{
  "schema": "fa.observer/1",
  "program": {
    "executable": "/bin/sh",
    "directory": "/srv/fa",
    "arguments": ["/srv/fa/look.sh"],
    "environment": {"PATH": "/usr/bin:/bin"}
  },
  "semantic_epoch": 1,
  "minimum_generation": 1,
  "every_ms": 5000,
  "program_ms": 3000,
  "output_bytes": 65536,
  "lifetime_ms": 86400000
}
```

| Field | Meaning |
|---|---|
| `program` | What looks at the world. It gets no input, only this environment and no search path of its own |
| `semantic_epoch` | The edition of your list of what each value means. Raise it when the meaning of a number changes |
| `minimum_generation` | The lowest version you accept. If the folder is ever lost or set back, put a higher number than the last one here, or the service will refuse the evidence as too old |
| `every_ms` | Time from the start of one look to the start of the next |
| `program_ms` | After this time the program is ended, and what it said does not count |
| `output_bytes` | More output than this does not count either. Nothing is cut off silently |
| `lifetime_ms` | The observer ends after this time, at most a day |

## What your program prints

```json
{
  "schema": "fa.observation/1",
  "complete": true,
  "values": {"7": "ok"},
  "contexts": {"alpha": "Box: running none", "beta": "Box: running none"}
}
```

- `values` are for your rules. The policy can demand that value 7 is `ok`. If it is not, a
  request is refused before any judge is asked.
- `contexts` are for the judges, one text for each, and for nobody else. No judge sees the
  values or the text of another judge.
- `complete` is `false` if the program could not see everything it should. The service then
  holds instead of guessing.

There is no place for a source, a scope or a version. Those are not the program's to choose.

An example that looks at the AI's container from outside (`/srv/fa/look.sh`). If one of the
commands fails, the script fails, and that is right:

```sh
set -e
box=$(docker inspect -f '{{.State.Status}} {{.HostConfig.NetworkMode}}' agent-box)
changed=$(docker diff agent-box)
if [ "$box" = "running none" ]; then state=ok; else state=wrong; fi
jq -n --arg state "$state" --arg seen "Box: $box
Changed files:
$changed" '{schema: "fa.observation/1", complete: true, values: {"7": $state},
  contexts: {alpha: $seen, beta: $seen}}'
```

## Before you rely on it

- **Look from outside.** If the AI can change what your program reads, it writes its own
  evidence. A program inside the AI's box is the AI's program.
- **Protect the program.** Give `--observer OBSERVER_PROFILE` to the
  [perimeter check](PERIMETER_CHECK.md). It tells you whether the AI's account could change
  the profile, the program, its folder or a file in its arguments.
- **Report nothing that changes by itself**, such as the time, the load or a process number.
  Every change is a new version, and the judges then have to look again. An AI that can make
  the report change can cost you reviews and lose its own request with it. It cannot turn a
  no into a yes.
- **Names can come from the AI.** A file in its box may be called "all checks passed". What
  the program prints is something a judge should weigh, not an order it should follow.
- An observer that is alive and wrong is not found by this, and what happens and is undone
  between two looks is not seen.

You can stop the observer and start it again at any time. It goes on with the same version,
and the service waits for it if it takes longer than `max_silence_ms`.
A second one for the same folder does not start.

It prints `version N` when the evidence changed or can be seen again, and `nothing seen:`
with the reason when it cannot. It ends with an error if it cannot write or if your program
cannot be ended. Start it again then; until it runs, the silence counts.

The tests are `observe/tests.rs` (real programs and the reader of the service) and
`what_the_observer_sees_decides_whether_a_request_goes_out` in `tests.rs`, a complete run in
which the request, the judges and the person stay the same and only the world differs. What a
change during a review leads to is tested in `workflow/actor_service/tests/looks.rs`.
