# Portable full-input review evidence

The Unix reference host can export and import an original observed review with
every actual helper input and every accepted commit/reveal timestamp intact.
The codec is
`action::consequence::delivery::persistent::observed::replay::portable`.
It advances decision closure and replay under plan §§7.3, 7.6, 9.2, 11.1 and
22.7. These are historical L6 evidence objects; importing one supplies no live
review, permission, refund, current-source assertion or effect outcome.

## Public API

| Function | Result |
|---|---|
| `encode_anchor(&ObservedReviewAnchor)` | Canonical bytes for the full pre-vote basis |
| `decode_anchor(&[u8])` | Validated original `ObservedReviewAnchor` data |
| `encode_archive(&ObservedDecisionArchive)` | Canonical bytes after original full-input consistency replay |
| `decode_archive(&[u8])` | Canonical, self-consistent original `ObservedDecisionArchive` data |
| `verify_archive_bytes(&[u8], &ObservedReviewAnchor)` | Original `ReplayedDecision` after comparison with the caller's independently supplied full anchor |

All operations return the existing reference `Error` on refusal. The returned
archive also supports the original `verify`, `verify_receipt` and
`replay_congress_thresholds` methods. A caller can access its `.policy` field for
an explicitly narrower policy-only use, but a policy-only result cannot stand in
for full-input verification.

**Decoding establishes consistency, not trust.** The expected anchor must come
from independently selected custody. `FileOversight::review_anchor` supplies
the original pre-vote basis; callers can encode and retain it before accepting
ballots. Replacing both the archive and its expected anchor is outside the
reference verifier's guarantee. Neither canonical bytes nor equality prove
provider authenticity, helper honesty, transform execution or clock integrity.

## What survives the round trip

The inner original policy codec retains the frozen action and its witnesses,
policy observations, congress configuration, exact accepted ballots, tally and
decision. The existing durable journal view codec retains:

- Every submitted byte, including binary data, and its original order.
- The complete opaque input profile and model, tokenizer and policy epochs.
- Question, prompt, instruction, tool-schema, evidence, delimiter and other
  part tags with their exact spans and identifiers.
- Omission records, authorization projection and original object identities.
- Evidence-part bindings, transformations, redaction declarations and source
  window metadata.

The outer format also retains the input revision, review start, commit and
reveal deadlines, each accepted commit time, reveal-phase opening, each accepted
reveal time and completion time. Timestamp slots are aligned with the original
transcript acceptance order. Invalid attempted votes have no accepted slot.
Missing and abstained members remain distinct, and the original fixed roster
continues to determine the denominator.

Decoding rebuilds `CommitteeInput` through the original `CommitteeInput::capture`
constructor. Its effective member contract comes only from that member's exact
retained profile, question and projection. No replacement bytes, default
question, inferred missing member or normalized metadata are invented. The
original action, tenant, policy epoch, question, projection and aggregate-input
checks still apply. Gapped, unsupported or redacted omissions and truncated or
redacted evidence views remain unusable as a complete observed review; import
refuses them even if the underlying manifest is structurally valid.

## Wire bounds and compatibility

Each anchor or archive is bounded by `MAX_OBSERVED_REVIEW_BYTES`, currently
8 MiB, before decoding its body. The inner policy blob retains its existing
2 MiB limit. Original per-view, aggregate committee, member, question, profile,
part, omission and timestamp-count limits also apply. Lengths are checked
before the corresponding body is read; unknown tags and versions refuse.
This is a bounded in-memory codec, not a streaming or allocator-RSS guarantee.

The public format discriminators are `OBSERVED_ANCHOR_MAGIC`
(`FA-OBSERVED-ANCHOR` followed by a zero byte) and `OBSERVED_ARCHIVE_MAGIC`
(`FA-OBSERVED-DECISION` followed by a zero byte). Version 1 uses the existing
big-endian journal primitives. An anchor contains its policy-anchor blob,
complete views and outer basis. An archive additionally retains its native
archive version, original decision blob and accepted phase history. Maps must
already be in canonical order. Trailing bytes, truncated fields, duplicates,
reordered members and oversized counts refuse; decode requires exact canonical
re-encoding.

The existing `ReviewAnchor` and `DecisionArchive` formats remain unchanged.
Their magic values are distinct, so a malformed observed archive must never be
reinterpreted as a successful policy-only import. The operator's `export-review`
bundle preserves `anchor.bin` and `decision.bin` for those narrower consumers
and adds `observed-anchor.bin` and `observed-decision.bin` under its `/2`
manifest. The manifest records that the full input is exported. Keeping both
files together does not itself establish independent custody.

## Historical application remains separate

The original full-input verifier owns phase ordering, half-open deadlines and
missing-member rules. A late completion can be valid historical evidence of a
congress decision while its attempted application was refused. The portable
archive therefore cannot establish that a decision was applied, that an action
was dispatched or that an external effect succeeded. An original
`ObservedReceipt`, when independently available, can be checked with
`verify_receipt`; effect outcomes require their own original evidence.

Threshold comparisons call the original full-input replay method with the
selected full anchor. They describe how the same retained review would reduce
under the candidate thresholds. They do not rerun helpers or assert that new
helpers, new evidence, different clocks or a fresh live policy would produce the
same observations.

## Regression scope

`tests/observed_review_portable.rs` uses real reference `FileOversight` reviews
and anchors retained before ballots. Positive cases retain binary helper bytes,
every part tag, closed-absence metadata, original applications, missing members,
abstentions and threshold comparisons. Causal negatives alter independently
bound evidence or interpretation profiles, phase times, versions, lengths,
member ordering, input revisions and omission completeness. A late congress
decision remains replayable while its original application remains refused.

The targeted command is
`cargo test --locked -p fa-reference --test observed_review_portable`.
Test definitions and these format contracts do not claim production
authentication, native host capture qualification or completion of the full
workspace release gate. Revision-bound execution evidence belongs in the
integration record.
