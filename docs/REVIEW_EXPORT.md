# Export an original review for offline policy comparison

The supervisor can now supply the complete original binary inputs consumed by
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
resolve outside the authority store. It is created with mode `0700`; all five
files use mode `0600`:

| File | Contents |
| --- | --- |
| `anchor.bin` | Original policy `ReviewAnchor`, reconstructed from the independently retained history |
| `decision.bin` | Original `DecisionArchive`, containing policy observations, committed helper ballots, tally and decision |
| `observed-anchor.bin` | Complete original `ObservedReviewAnchor`: policy anchor, each helper's actual input bytes and evidence-view manifest, input revision and review window |
| `observed-decision.bin` | Complete original `ObservedDecisionArchive`: policy archive, same complete inputs and every accepted commit/reveal timestamp |
| `manifest.json` | `fa.review-export/2` provenance, original application/refinement outcome, review and journal revisions, input/timing summary and all four binary file byte counts |

A historical `Continue` can have a refused application. The manifest retains
that error and whether the attempted application had missing, identical or
changed inputs. A completed learned refinement records `completion=refinement`,
`application.status=not_attempted` and its new input revision. Neither variant is
relabeled as an executed effect, a permit or a newly applied policy.

Compare a replacement payload after verifying the complete original review:

```sh
cargo run -p fa-reference --example policy_counterfactual -- \
  /independent/review-101/observed-anchor.bin \
  /independent/review-101/observed-decision.bin /operator/replacement.txt
```

The same full pair can be supplied to `--congress-thresholds`,
`--score-congress-thresholds` or the finite calibration plan. All four modes
verify complete inputs and accepted phase times before comparing a candidate.
The legacy `anchor.bin` / `decision.bin` pair remains usable and is explicitly
reported as `policy_only` evidence. Mixed corpus reports count both bases;
a malformed full archive is never retried as a policy-only archive. Keep the
manifest with either pair so the historical application and export basis remain
available. A payload comparison retains the original helper judgments; it does
not infer what helpers would say about the replacement.

## Evidence boundary and interruption

Full helper input and accepted phase times are verified by the original native
reader during export and remain independently replayable in the two observed
capsules. They preserve every submitted byte, ordered input part, omission,
transformation, redaction, authorization projection and original identity,
alongside the original policy transcript and accepted phase schedule. The
manifest says `full_input_verified_at_export=true` and
`full_input_archive_exported=true`. See the [portable archive contract](FULL_INPUT_REVIEW_ARCHIVE.md).

A reader decodes the separately retained full anchor, then checks the archive
against it through the native `ObservedDecisionArchive` verifier. This needs no
running owner, current evidence source, model assets or external effect. Keep
the independent history and numerical recipe when an audit also needs to replay
how those inputs were produced: the portable review verifies the retained
inputs and decision, not the numerical computation or the truth of a source.

The exported anchor is reconstructed from supplied independently retained
history. It is not an independently signed pre-vote record. Replacing both the
history and its retained anchor defeats that custody check. These private
artifacts contain payload and observation data; they are supervisor evidence,
not actor responses. Neither source truth nor external execution is established.

All input, full replay and bounded native capsule encoding finish before any
output directory is created. Replay advances one original event at a time and
checks the invocation's existing runtime allowance between synchronous steps.
All four binary files are synced before `manifest.json` is created; files, directory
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
