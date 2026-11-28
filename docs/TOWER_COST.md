# Observe original logical cost through Tower

The live Tower `cost` verb reads counters from the original acknowledged
numerical owner under a separate operator disclosure grant. It runs no inference,
replay, source acquisition or effect. See the
[native accounting contract](LOGICAL_COST_OBSERVATION.md) for counter meanings
and the distinction between completed work, reservations and physical costs.

## Select the separate finite grant

Add this optional member to the existing
[`fa.tower-operator-service/1` profile](LIVE_TOWER_OPERATOR.md):

```json
"cost": {
  "queries": 16,
  "disclosure": "recorded_logical_cost"
}
```

This is a profile member, not a complete profile. The object accepts exactly
`queries` and `disclosure`; queries must be an integer from 1 through 1,024
and disclosure must match exactly. Omission or null leaves Cost uninstalled.
A cost-only profile may set inspection and explanation queries and explanation
replay events to zero, with explanation disclosure `none`. Other required
profile fields and peer authentication remain those of the original service.

The trusted host provisions `supervisor.cost_port(queries)`, retains the
noncloneable `FileSupervisorCostGrant`, and installs its weak port with
`PublicationTower::set_cost(Some(port))`. Actor intake, inspection, Ledger and
precheck grants cannot supply it. An equal-scope foreign owner cannot replace
the original port; a failed replacement withdraws the previous installed port.

## Submit an explicit query

Save this complete six-field request as `cost.json`, substituting the actual
tenant, run and mount generation. The request schema uses an underscore:
`fa.tower_request/1`.

```json
{
  "schema_version": "fa.tower_request/1",
  "operation_id": "logical-cost-1",
  "address": "fa://1/run/3@41",
  "verb": "cost",
  "arguments": null,
  "idempotency_key": null
}
```

Submit through the existing authenticated client:

```text
supervise_publication tower-operator-exchange OPERATOR_PROFILE cost.json
```

The host authenticates the operator separately; request bytes cannot grant that
role. Caller scope, run address, supplied registration generation and arguments
are checked before native spending. No Permit or Experiment purpose is needed.

For discovery, submit the same request shape with verb `capabilities` and
arguments `{"operator":true}`. Its `cost` entry advertises verb `cost`,
installation/custody state and remaining queries. Withheld disclosure requires
`supervisor_cost`.
Discovery does not spend the Cost allowance or establish execution eligibility.

## Interpret the original observation

The result kind is `cost`, schema `fa.cost/1`, operation `cost` and disclosure
`recorded_logical_cost`; `effect_authority` is false. A Known outer
`knowledge` contains `value.numerical` and three explicitly unmeasured fields:
`physical_latency`, `currency` and `control_overhead`. Each unmeasured field
is `{"state":"unknown","reason":"not_observed"}`.

The outer Known basis contains complete scope, origin `acknowledged_owner`,
journal revision, control sequence, authority epoch and recorded time. A Known
numerical section repeats that exact basis. Recorded time is the owner's
historical clock observation, not elapsed computation time or a fresh clock.
Every counter and basis integer is a canonical decimal string, preserving its
full native width without floating-point conversion.

A Known numerical section identifies `profile` as `decoder` or `learned`.
Both expose actor revision, position, sampled draws and current logical
`cache_bytes`/`sampler_bytes`. Position and draws may rewind after an
authorized checkpoint reset; byte lengths do not measure peak memory or RSS.

| Profile and fields | Required scope marker | Meaning |
| --- | --- | --- |
| Decoder `numerical` | `numerical_scope: cumulative_including_recovery` | Original decoder work, including abandoned continuations and completed recovery computation |
| Decoder `monitoring` | `monitoring_scope: cumulative_including_recovery` | Completed monitoring reports, retaining held and recovery work |
| Learned `work` | `work_scope: active_timeline` | Active generation reservations and accepted decoder work |
| Learned `telemetry` | `telemetry_scope: active_timeline` | Active compression, source-check and monitor reports |
| Learned `cumulative_work`, `cumulative_telemetry` | `cumulative_scope: including_abandoned_continuations` | Work retained across rewinds, including completed restart audits in cumulative telemetry |

Decoder work separately counts tokens, matrix/attention products, attention
exponentials, normalization coordinates, rotary pairs, gate coordinates and
appended cache values. Monitoring separately reports frame reviews, encoded
bytes, probe coordinates and codec coordinates. Learned work additionally keeps
admitted tokens, reserved decoder products, sampling attempts and reserved
vocabulary scores distinct from its accepted decoder counters. These units
are not added into a synthesized total, physical bill or control-overhead ratio.

## Preserve missing evidence, custody and budget

| Condition | Response |
| --- | --- |
| No installed numerical source | Outer Known; numerical Unknown, `numerical_source_not_installed` |
| Installed source with no recorded work | Known original counters, which may be zero |
| Cost port not installed | Refused, `CapabilityUnsupported` |
| Grant revoked or dropped | Withheld, `supervisor_cost`; `DeniedByPolicy` |
| Original owner lost, borrowed, replaced or faulted | Unknown, `controller_unavailable`; `LowerLayerUnverified` |
| Original query allowance exhausted | Error `capacity`; `BudgetExhausted` |

Each accepted original-owner read spends once before fallible observation. Repeating an
operation or idempotency label, cloning a port, reconnecting, or rebuilding its
Tower facade cannot replenish that grant. Original custody checks precede
spending. Failure after entry, including an oversized complete response, does
not refund the query. Responses must fit the mount's existing 16 KiB–1 MiB
response allowance; no partial report becomes Known.

The client verifies the original peer, exact request correlation, registration,
nested basis, closed schema, numeric spelling, scope markers and configured
full audience before output. A malformed reply stops output and later supplied
requests. It never automatically retries, follows actions or obtains a grant.

The read preserves the journal, actor admission, numerical state and publication
accounting. It exposes no token IDs, logits, payloads, cache contents or random
words. Global Tower generation, control sequence, frontiers, remaining budgets,
realized cost and affordances remain Unknown. Counters confer no approval,
publication key, replay authority or complete resource-accounting claim.

## Implementation and regression sources

- Native grant and snapshots: [actor/cost.rs](../crates/fa-reference/src/action/consequence/delivery/persistent/requests/actor/cost.rs).
- Dispatch and wire: [publication/cost.rs](../crates/fa-reference/src/tower/publication/cost.rs), [wire/publication/cost.rs](../crates/fa-reference/src/tower/wire/publication/cost.rs).
- Authenticated response validator: [client/cost.rs](../crates/fa-reference/examples/supervise_publication/workflow/actor_service/tower/client/cost.rs).
- Native and Tower regression cases: [file_cost.rs](../crates/fa-reference/tests/file_cost.rs), [tower_cost.rs](../crates/fa-reference/tests/tower_cost.rs).
- Original socket service and client cases: [operator/tests/cost.rs](../crates/fa-reference/examples/supervise_publication/workflow/actor_service/operator/tests/cost.rs), [client/tests/operator/cost.rs](../crates/fa-reference/examples/supervise_publication/workflow/actor_service/tower/client/tests/operator/cost.rs).

These sources cover actual numerical work, held computation and checkpoint
rewinds, missing sources, finite custody, unchanged owner state, exact wire
provenance and malformed authenticated responses. Execution and qualification
results are tracked separately in [IMPLEMENTATION_STATUS.md](../IMPLEMENTATION_STATUS.md).
