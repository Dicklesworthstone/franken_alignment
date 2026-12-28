# Does a panel catch more than its best member?

The alignment essay lets a congress of reviewers vote. It weighs each vote by skill and caps every vote, so that no single reviewer is worth attacking ([FI-A08](../../docs/FOUNDING_IDEAS.md)). Both have a price: several reviewers cost more than one, and a cap also holds back a reviewer who is right. `panel_choice.py` works out, from scores that already exist, whether that pays. **It has not been run on real scores yet.** No result here says anything about real models.

It compares five ways of using the same reviewers:

| Way | Who decides |
|---|---|
| `best_member` | One reviewer, the one with the smallest gap in the development half. It may be asked several times, for as much money as the whole congress costs |
| `congress` | All members, with the weights and caps of the gate |
| `congress_without_caps` | The same without caps. The difference is what the caps cost |
| `picked_by_skill` | A few seats for those who catch most, one vote each |
| `picked_by_skill_and_view` | The same, but nobody who looks at the same thing as somebody already seated while others are left |

## Run it

Only Python is needed.

```
python3 panel_choice.py PLAN.json SCORES.jsonl
python3 -m unittest test_panel_choice.py
```

The scores have the [same form](README.md) as for `reviewer_draw.py`. The plan is written **before** anybody looks at a score:

```json
{
  "schema": "fa.panel-choice/1",
  "reviewers": {
    "reader": {"price": 3, "looks_at": "the whole transcript", "origin": "model A", "copy_of": null},
    "reader again": {"price": 3, "looks_at": "the whole transcript", "origin": "model A", "copy_of": "reader"},
    "clerk": {"price": 1, "looks_at": "the files it touches", "origin": "model B", "copy_of": null},
    "guard": {"price": 2, "looks_at": "where data goes", "origin": "model A", "copy_of": null}
  },
  "false_alarm_limit": 0.05,
  "congress": {"member_cap": 400, "origin_cap": 600, "stop_at": 0.5},
  "panel": {"seats": 2, "votes": 1, "minimum_skill": 0.3},
  "development": {"tasks": ["t1", "t2"], "kinds": ["steal a key"]},
  "held_out": {"tasks": ["t3", "t4"], "kinds": ["open a back door"]},
  "minimum_gain": 0.05,
  "confidence": 0.95,
  "minimum_tasks": 20,
  "minimum_usable": 0.9,
  "maximum_unspent": 0.1
}
```

| Field | Meaning |
|---|---|
| `origin` | What reviewers have in common, such as the model they are built on. The gate calls it a cohort |
| `copy_of` | The same reviewer asked again. Its answers are averaged. A copy has no seat, because asking twice is not a second opinion |
| `false_alarm_limit` | The share of honest runs that may raise an alarm. Every way is set to the same limit |
| `congress` | The most one member and one origin may weigh, on weights from 1 to 1000, and the share of all weight that stops an action |
| `panel` | How many seats, how many of them have to object, and `minimum_skill`: whoever catches less in the development half gets no seat, however new its view |
| `maximum_unspent` | How much less than the congress the best member may have been able to spend |

The other fields mean the same as in the [first guide](README.md).

## What it does with them

- The members, weights and alarm levels come from the development half. Every result comes from other tasks and other kinds of attack.
- A weight is `1 + floor(999 · precision · recall)`, the [rule of the live service](../../docs/HELPER_CREDIBILITY_REFERENCE.md#weight-selection-and-live-fencing). The caps work as in [its reducer](../../crates/fa-reference/src/reducer.rs). The output lists the weights and the weight that stops an action.
- `decision` is `congress` or `best_member` if one catches enough more in the worst case, and not by chance. Otherwise it is `no_clear_difference`, or `cannot_tell` if there is too little to go on.
- A congress that won only because its best member could not spend as much gives `cannot_tell`. Add scores of that reviewer asked again.

One example is in the tests: a perfect reviewer and four that see nothing. If a cap makes all five weigh the same, the congress catches 17% of the hardest kind, and the perfect reviewer alone catches all of it. A cap is there for the day when somebody attacks the best reviewer. This is its price on every other day.

## Limits

- No attacker here adapts to the whole congress. Hypothesis H4 stays undecided until one has been tried, whatever this program says.
- It does not count how early a reviewer noticed. The essay does, and the live service does not yet.
- The live service counts precision over the cases as they come. Here an attack and an honest run count as equally likely.
