# Plan: how small can the states of a real model be stored?

Fixed on 2026-12-31, before the first state was taken that is measured here. This file isn't changed any more. A correction becomes a new plan.

The introspection essay assumes that a model's states "appear to live on a lower-dimensional, structured manifold", and that they can therefore be stored cheaply, loaded again and watched. So far this project has only tried it on made-up models. This is the first try on a trained one.

## The model and the texts

- **Model**: Qwen2.5-Math-1.5B-Instruct, revision `aafeb0fc6f22cbf0eaeed126eff8be45b0360a35`, Apache-2.0. Its weight file has the SHA-256 `08faf1e950173bb44c11d26df28c55da7237dc55c77dbc1cbae4a5d7584540d9`. It was already on the machine. It has 28 layers, and each stores keys and values for two heads with 128 numbers.
- **Texts**: pieces of 97 tokens, cut at equal distances out of published texts by Jeffrey Emanuel, as they were in his website's commit `9e3456f`. The model gets 96 tokens as stored states and the last one as a word.
  - 40 measured pieces: the two founding essays, `the_most_impressive_prediction_of_all_time.md` and `hoeffdings_d_explainer.md`.
  - 12 pieces to find directions in: `the_short_case_for_nvda.md` and `ppp_loan_fraud_analysis.md`. The codec accepts no more than this for a model of this size.
- **Before this plan**, the chain was tried on five pieces of `bakery_algorithm.md`, only with the exact copy. All three texts went on with the same 64 words, and no score differed. They don't count.

## The copies

The Rust command `model_states_from_files copy` makes them. Sizes are bits for each stored number. The model itself keeps its states with 16 bits, so **16 is the size to beat**, not 32.

| Copy | Bits | What it keeps |
|---|---|---|
| `exact` | 32 | everything |
| `leading:7` | 16 | sign, exponent and 7 bits of the fraction, the model's own precision |
| `leading:3` | 12 | |
| `leading:0` | 9 | only sign and size class |
| `whole` | 8.25 | a whole number from -127 to 127, and one scale for each head and token |
| `learned:64` | 16 | 64 of 128 directions |
| `learned:32` | 8 | |
| `learned:16` | 4 | |
| `learned:8` | 2 | 8 times smaller than the model's own states |
| `learned:4` | 1 | |
| `learned:2` | 0.5 | |

The directions themselves are stored once for all texts and aren't counted.

## Three questions

1. **Does the chain work?** The model gets the exact copy without its own memory of the text and goes on with 64 words, always the likeliest. It works if all 40 texts get the same 64 words as from the model itself, and no score is off by more than 0.01. If not, nothing below counts.
2. **Do the states use few directions?** For each of the 112 heads, `dimensions` counts them in two ways, next to the same numbers in shuffled order. The answer is yes if the upper end of the 95% interval lies below the shuffled copy's interval for at least 101 of the 112 heads (90%), in both counts. A head that can't be measured counts as no.
3. **How small can a copy be?** A copy is **good enough** if the model goes on as before: it chooses the same word at least 95% of the time, and it loses at most 0.05 bits for each word. For the first number the lower end of the 95% interval counts, from drawing the 40 texts again. We report the smallest copy that is good enough, and say plainly whether `learned:8` is.

For comparison, every text is also continued from the states of another text. That shows how much depends on the states at all. In the trial the model still chose the same word 57% of the time then, because the new words before it were the same. So 95% has to be compared with about that number, not with zero.

## What we expect

Whole numbers are good enough. Eight directions aren't, because a flat surface is too simple for these states and 1,152 tokens are few to find it in.

## What a result would not show

- **It isn't hypothesis H15.** That one asks whether the signs of dangerous thoughts survive in a small copy. It needs at least 2,000 texts, trained probes and a second version of the model, and it stays open.
- Only flat surfaces and plain rounding are tried. The essay proposes a learned, curved code. If a flat one fails, that doesn't refute it.
- It is one small model, made for mathematics, with short English texts.
- The new words' own states stay exact. Only the 96 tokens before them come from the copy.
- Going on with the same words doesn't prove that the order of the tokens is right, because the model can't notice another order. The format and its tests do that.

## Size

52 texts take 286 MB, and each of the eleven copies takes 220 MB. The copies are deleted after the run. The result files and everything needed to repeat the run are kept.
