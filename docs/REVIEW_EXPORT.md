# Export an original review for offline policy comparison

The supervisor can now supply the original binary inputs consumed by
`policy_counterfactual` directly from a completed journal review:

```sh
cargo run -p fa-reference --example supervise_publication -- \
  export-review /operator/config.json 101 \
  /independent/history.anchor /independent/review-101
```

For a learned history, add `--learned-recipe /operator/recipe.json`. The original
offline asset loader admits the model, tokenizer, probes and forecast recipe.
Owned K/V predictors use the dedicated owned-consistency reader. An absent or
incompatible recipe fails; it never falls back to ordinary replay.

The supplied history anchor must already exist outside the authority store and
cover the selected review's completion. Its exact original prefix is checked
against one canonical image. The reader verifies every event in that image,
including the suffix after the selected review. It can run beside the original
live writer, without acquiring its lock, invoking helpers, reading a fresh
evidence source, recovering an owner or changing the journal.

## Files and original outcomes

The output directory must be new, its parent must already exist, and it must
resolve outside the authority store. It is created with mode `0700`; the three
files use mode `0600`:

| File | Contents |
| --- | --- |
| `anchor.bin` | Original policy `ReviewAnchor`, reconstructed from the independently retained history |
| `decision.bin` | Original `DecisionArchive`, containing policy observations, committed helper ballots, tally and decision |
| `manifest.json` | `fa.review-export/1` provenance, original application/refinement outcome, review and journal revisions, input/timing summary and file byte counts |

A historical `Continue` can have a refused application. The manifest retains
that error and whether the attempted application had missing, identical or
changed inputs. A completed learned refinement records `completion=refinement`,
`application.status=not_attempted` and its new input revision. Neither variant is
relabeled as an executed effect, a permit or a newly applied policy.

For example, compare a replacement payload using the original policy evidence:

```sh
cargo run -p fa-reference --example policy_counterfactual -- \
  /independent/review-101/anchor.bin \
  /independent/review-101/decision.bin /operator/replacement.txt
```

The same pair can be supplied to `--congress-thresholds`,
`--score-congress-thresholds` or the finite calibration plan. Keep the manifest
with the pair so the historical application and export basis remain available.

## Evidence boundary and interruption

Full helper input and accepted phase times are verified by the original native
reader **during export**. The existing portable policy format carries policy
observations and ballots; it does not serialize the full `CommitteeInput` or
provide a portable full-input timestamp verifier. The manifest says
`full_input_verified_at_export=true` and `full_input_archive_exported=false`.
Retain the independent history, original configuration and numerical recipes
for a later full-input audit.

The exported anchor is reconstructed from supplied independently retained
history. It is not an independently signed pre-vote record. Replacing both the
history and its retained anchor defeats that custody check. These private
artifacts contain payload and observation data; they are supervisor evidence,
not actor responses. Neither source truth nor external execution is established.

All input, full replay and bounded native capsule encoding finish before any
output directory is created. Replay advances one original event at a time and
checks the invocation's existing runtime allowance between synchronous steps.
Both binary files are synced before `manifest.json` is created; files, directory
and parent are synced before successful command output. An I/O failure or elapsed
allowance can leave an incomplete new directory. A missing or malformed manifest
is not a completed export. Existing directories are never overwritten or
automatically deleted. A stdout failure after completion leaves the completed
archive available and reports that fact without retrying the operation. Final
sync and stdout flush are followed by elapsed checks too. A late completed write
returns an elapsed error while preserving the completed archive and saying
whether its report was already emitted.

The local regressions exercise real original journals, exact portable round
trips, stale application preservation, external anchor coverage, corrupt suffixes,
private modes, destination custody, interruption and output failure. This command
does not close source-admission or production qualification gates.
