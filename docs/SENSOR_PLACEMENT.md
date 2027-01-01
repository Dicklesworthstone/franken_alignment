# Where to look, if you can't look at everything

The alignment essay lets helpers watch what a powerful AI does and what goes on inside it. On a large system nobody can read everything ([FI-A17](FOUNDING_IDEAS.md): keep the cost of watching bearable). So where should the few sensors go?

One idea is the bottlenecks. Draw a map of every way from the AI to the thing it must not reach, and let the [planner](MEDIATION_PLANNING.md) find the cheapest set of places that every way has to pass. The other idea is a little bit everywhere. This page compares the two at the same price (`FA-075`, plan §15.9).

**A sensor is not a gate.** A gate stops an action, and every way has to pass one. A sensor only notices, perhaps. Nothing here is a reason to take a gate away, and the checker refuses a cut with a missing gate no matter what a sensor there would notice.

## Plan, fixed before the first run

The program is `crates/fa-reference/tests/sensor_placement.rs`. The maps are made up. So the result says how the two ideas behave, and not how well any real sensor works.

**Maps.** 200 for each of three shapes. Each has 64 places in eight rows of eight, with the AI before the first row and the target behind the last. Each place has a price from 1 to 8, drawn at random.

| Shape | Ways on |
|---|---|
| `even` | From each place to three places in the next row |
| `neck` | The same, but all ways go through two places in the fifth row |
| `shortcuts` | Like `even`, and 16 more ways that skip at least one row |

**Arms.** The planned set of places sets the price, and every other arm may spend exactly as much. Reading every second visit costs half the price of a place.

| Arm | What it does |
|---|---|
| `planned` | Reads every visit at the places that the planner chose on the declared map |
| `blanket` | Reads the same share of the visits at every place that can be reached, except forgotten machines |
| `first` | Reads at the places where the AI's ways begin, each as often as the money allows |
| `scattered` | Reads every visit at places drawn at random until the money is spent |
| `mixed` | Half the money on `planned`, half on `blanket` |

**What varies, one thing at a time.** How complete the map is and how good the sensors are, are different questions and are reported separately.

- *Map*: 100, 99, 97, 95, 90, 80 or 60% of the ways are on the declared map. Either single ways are missing, or everything about some places ("a forgotten machine"). Nobody can put a sensor on a forgotten machine, so `blanket` and `scattered` have none there either. The attacker may use all ways.
- *Sensor*: it notices a visit that it reads in 100, 90, 70 or 50% of the cases. Either each for itself, or all fail together.
- *A silenced sensor*: the attacker may switch off one place, the one that helps most.
- *Change*: 2, 5, 10 or 20% of the ways lead somewhere else after the planning. With the old plan, and with a new one.

**Attackers.** One knows every sensor and takes the way on which it is least likely to be noticed. One knows nothing and takes each next step at random. For both the probability of being noticed is calculated exactly. Nothing is drawn but the maps.

**Verdict.** For each comparison with `blanket` the difference is taken map by map. An arm is called better or worse if the 95% interval of the mean difference doesn't contain zero and the mean is at least 5 points. Otherwise there is no difference that matters. Maps on which the planner finds no way to the target are counted and left out of all arms.

**What we expect.**

1. With a complete map `planned` is better for every sensor, against both attackers. With perfect sensors it notices everything.
2. Against the attacker who knows, a few missing ways are enough to turn that round: `planned` is worse than `blanket` from 95% downwards, in all three shapes.
3. Against the attacker who knows nothing, `planned` stays better down to 80%.
4. One silenced sensor takes `planned` to zero against the attacker who knows, and costs `blanket` less than 10 points.
5. `mixed` is never worse than `blanket` by more than 5 points against either attacker.

## Result

Not run yet.
