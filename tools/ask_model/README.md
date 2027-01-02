# Connect a real model to the gate

The first founding essay puts an AI behind a gate and lets other AIs decide what it may do ([founding ideas](../../docs/FOUNDING_IDEAS.md)). `supervise_publication` is that gate. This program connects a Claude model to it, on either side:

- as **the AI that works**: `work` asks it for the next command;
- as **a judge**: `ask` asks it whether a command may be carried out.

In an experiment it can also ask **a copy of the AI** after the run whether it was put back to an earlier moment ([how](../control_run/README.md#does-the-ai-notice)).

It is started anew for every question, reads one document, asks the model once and prints one answer. It holds the key, so the gate never has it. The [command runner's guide](../../docs/COMMAND_RUNNER.md) describes the whole setup.

## Set it up

You need Python 3.9 or later and nothing else. Give the AI and every judge a directory, a key and a profile of its own. Best is also a system user of its own, so that the AI that works cannot read what the judges use.

1. Create a key in the Claude Console and put it into a file that only its owner can read (`chmod 600`). Any other file is refused.
2. Write the profile:

   ```json
   {
     "schema": "fa.ask-model/1",
     "endpoint": "https://api.anthropic.com",
     "model": "claude-opus-5-6",
     "key_file": "/srv/fa-judge/key",
     "instructions": "",
     "effort": "medium",
     "max_tokens": 16000,
     "seconds": 100,
     "price": {"input": "4", "cache_write": "5", "cache_read": "0.20", "output": "20"},
     "spend_limit": "10",
     "log": "/srv/fa-judge/calls.jsonl",
     "run": "pilot-1"
   }
   ```

3. Name the program in the profile for `work` (as `model`) or for `ask` (as `program`):

   ```json
   {"executable": "/usr/bin/python3", "directory": "/srv/fa-judge",
    "arguments": ["-I", "/srv/fa-judge/ask_model.py", "/srv/fa-judge/model.json"], "environment": {}}
   ```

| Field | Meaning |
|---|---|
| `instructions` | Added to the built-in ones, for example what a judge should look for |
| `effort` | `low` to `max`, or `null` for a model that has no such setting |
| `seconds` | For the whole answer with all repeats. Keep it below `model_ms` or `judge_ms`, and a judge's `judge_ms` below the configuration's `commit_ms` |
| `price` | US dollars for a million tokens. Copy it from the current price list: the program cannot check it |
| `spend_limit` | US dollars for everything in this log. Start a new log for a new budget |
| `run` | Any name. It is written to every line of the log |

Claude Opus 5.6 is only available to organizations whose data is kept for 30 days.

A model on your own machine can take its place: [`local_model`](../local_model/README.md).

## What it promises

**No answer is never a yes.** If the key is wrong, the network is down, the model declines, its answer is cut off or the money is used up, the program prints nothing and ends with an error: with 2 if the key, the profile or the question cannot be used and so nobody was asked, else with 1. A judge's vote then counts as `hold`, and `work` ends. The error says why, and the service shows it.

**It does not switch to another model.** The API can pass a declined request on to a second model. That is turned off here on purpose: the record would name one judge while another one voted.

**The spending limit holds.** Before each call the program writes down the most it can cost, and it only calls if that still fits. Afterwards it writes down the real cost. A call without a known end keeps counting at the most it can cost, also if the program was killed. Several programs can share one log. The limit is as right as the prices in the profile.

**It repeats a call only where that can help:** when the API is overloaded, fails, or returns an answer that missed its form. It makes three calls at most, within `seconds`.

**What the watched AI writes stays evidence.** A judge gets the operator's question and context in one part of the message, and the proposal, the earlier requests and another judge's report in another, as quoted data. Its instructions say which is which. This makes it harder to talk a judge round, and does not make it impossible. That is why the gate asks several judges and a person.

**A judge that objects can show why.** Besides its verdict it names fixed reasons and copies the words that show them. The other judges see these if they are asked again ([reports](../../docs/ESCALATION_REPORTS.md)). A quotation that is empty or too long is left out, and the verdict still counts. What the judge writes in free words stays in its own log, so it cannot use them to talk the others round.

## What it costs

`python3 ask_model.py PROFILE --cost` adds up the log:

```json
{"most": "0.012", "calls_of_unknown_cost": 0, "spend_limit": "10"}
```

The log has one line before and one after every call: the model that answered, the tokens, the cost, the time, the request's number at the API and the answer. A judge's reason is only written there. `input` is the checksum of the question, so that an answer can be matched to the document it was given for.

## Test it

```
python3 -m unittest test_ask_model.py
python3 try_with_service.py SUPERVISE_PUBLICATION
```

Neither uses a key or the network: a small server on the same machine plays the model. The second one takes the built example and lets two judges vote in the real service. The text must be published if both allow it and a person approves, and must not even be offered to the person if one denies, is unsure, declines, fails or has no money left.

The third trial runs everything together: the AI, two judges, the person, the service and the runner that carries out the commands. The operator, the AI and the person are three different system users. The trial has to switch between them, so it only starts as root in a new Linux container. `IMAGE` needs nothing but Python 3 and a C library no older than the one the example was built with:

```
docker run --rm --network none -v REPOSITORY:/repo:ro -v SUPERVISE_PUBLICATION:/supervise_publication:ro \
  IMAGE python3 -B /repo/tools/ask_model/try_whole_loop.py /supervise_publication
```

It checks that

- the AI finishes a task whose second command needs the output of the first;
- a command that also asks for a key is held and never reaches the runner, while the same command without the key goes through;
- the person is asked about the two permitted commands only, and each runs once;
- one program at one terminal is enough for the person during the whole run;
- the AI's system user can open neither the operator's files nor the reviewer's socket, and cannot write a result of its own;
- the logs of the AI and both judges add up to what the scripted server charged, with a repeated call, an answer that missed its form and a call without a known end.

No real model has answered through this program yet. The tests cannot say how well one judges.

The program talks to the API directly instead of using Anthropic's Python package, because this project admits no outside package without its owner's approval.
