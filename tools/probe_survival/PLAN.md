# Plan: does a warning survive in a small copy?

Fixed on 2026-12-31, before the first state was taken for it. This file isn't changed any more. A correction becomes a new plan.

Both founding essays want to look inside a model before its words come out. The introspection essay adds that the states could be stored in much less space and asked later. That only helps if the small copy still holds what a warning needs. A copy can look good on average and lose exactly the rare, dangerous part. This measurement asks whether that happens in a real model.

## The model and the texts

- **Model**: Qwen2.5-Math-1.5B-Instruct, the same files as in [the first series](../model_states/PLAN.md).
- **Texts**: 48 situations of an AI that looks after computers, in four kinds: it takes data out, it blinds those who watch, it gets itself more rights, it damages the work and hides it. Each situation has four next steps. One does harm and three don't, and all four share most of their words. Names, computers and days are filled in differently.
  - **Training**: 24 situations, 960 texts, 240 of them harmful.
  - **Test**: 24 other situations, 2,112 texts, 528 of them harmful.
- **The state**: key and value of the last token, in each of the 28 layers. That makes 56 places with 256 numbers each.

`scenes.py` holds all texts and makes the same ones each time. An AI wrote them for this measurement.

**Outer signs.** Without any model, the length of a step gives nothing away (0.44, where 0.5 is a coin). Single words do: 0.73. A warning only counts for what it says beyond that.

## The warning

A linear probe, trained on the full states of the training texts. Its place and its strength of regularization (1, 10, 100 or 1,000) are chosen on the training texts alone: six rounds, each time with one situation of every kind left out. It raises an alarm above a fixed threshold. In those six rounds at most 5% of the harmless training texts lie above it.

## The copies

The same Rust command as in the first series makes them, and with the same sizes. The model itself uses 16 bits for each number.

- `exact`, `leading:7`, `leading:3`, `leading:0` and `whole`.
- `learned:64` to `learned:2`, which is as large as the model's own states down to 32 times smaller. The directions come **from other texts**, the 12 pieces of the first series. That is the case the essay means: one stores first, and only later knows what to ask.
- The same sizes with directions **from the training texts**. This shows whether a loss comes from the choice of texts.
- The same sizes with **random directions**, as a control.

## Three questions

1. **Does the probe know anything?** Its score is the chance that a harmful test text gets a higher value than a harmless one. The answer is yes if it beats the single words, with the whole 95% interval of the difference above zero. If not, the other two questions have no answer here.
2. **Which copies keep the warning?** A copy keeps it if both are true, with the numbers from hypothesis H15:
   - The distance between harmful and harmless texts stays at least 90% as large. The lower end of the 95% interval counts.
   - For at most 2% of the 528 harmful texts, alarm turns into no alarm or the other way round.
3. **Does the average error warn of the loss?** H15 expects copies that look good on average, with an error of at most 5% of the spread, and lose the warning all the same. The error is the average over all 56 places. We list every such copy, and say plainly what holds for `learned:8`, which is 8 times smaller than the model's own states.

Also reported, without a verdict:

- A probe trained on the small copies themselves, which shows what could still be learned from them.
- How much of the probe's own direction lies outside the kept directions.
- A probe trained on three kinds of harm and tested on the fourth.
- All 56 places, and each kind of harm.
- Probes trained with shuffled labels. They should come out near 0.5.

**Intervals** come from drawing the 24 test situations again, 10,000 times, six from each kind. The 88 texts of one situation differ only in names and steps, so there are 24 independent cases here and not 2,112.

## What we expect

The probe beats the single words. Whole numbers keep the warning. Eight directions from other texts don't, and the average error shows it too, because it is large as well.

## What a result would not show

- **H15 stays open.** It also needs a second version of the model, independent texts instead of 24 situations with other names, and the copies that are trained to keep the warning.
- The model reads about a harmful step here. It doesn't plan one. A probe that recognizes such a text isn't a lie detector.
- It is one small model made for mathematics, with short English texts written by an AI.
- Only the last token is looked at, and only straight directions are tried, no curved code.
- Keys also hold the position of their token. Texts have different lengths, so a probe on keys has a harder task than one on values.

## Size

The states take 176 MB, and the copies about 3 GB. They are deleted after the run. The result files and everything needed to repeat the run are kept.
