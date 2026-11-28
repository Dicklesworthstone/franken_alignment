# Native logical cost observation

The native Cost capability exposes the original acknowledged file owner's
recorded numerical accounting through a separately granted, finite read port.
It does not run generation, replay history, capture a source, change the
journal, or grant effect authority.

This is a bounded accounting surface for the existing native and learned
decoder owners. It does not complete the comprehensive plan's cost model or
establish a control overhead ratio.

## API and custody

The public types are exported from
`action::consequence::delivery::persistent::requests::actor`.

`FileActorSupervisor<FileOversight>::cost_port(queries)` returns a
`FileSupervisorCostPort` and a `FileSupervisorCostGrant`. Provisioning requires
`1 <= queries <= MAX_COST_QUERIES`; the maximum is 1024. A conflicting owner
borrow or a storage fault prevents provisioning.

The grant is noncloneable. Keep it alive to retain disclosure custody;
`revoke(self)` or dropping it revokes every port clone. The port is cloneable,
but clones share the same remaining query count. Reinstalling or retrying a
port does not replenish that allowance. Only the trusted supervisor can
provision another grant.

Both the owner and grant references held by a port are weak. A port cannot keep
the writer lock alive after the supervisor disappears. The port binds to the
original gateway, journal identity, and scope; replacing the host with another
owner of equal scope does not transfer the old disclosure grant.

Actor handles have no `cost_port` method. A Cost port exposes neither the host
nor a mutation method. Snapshots have private fields and no conversion to a
permit.

## Reads and query spending

`FileSupervisorCostPort::cost()` returns `FileCostResult`, an
`ActorError` result around `Knowledge<FileCostSnapshot, FileCostBasis>`.

| Condition | Result | Query spending |
| --- | --- | --- |
| Original healthy owner and installed numerical source | Known snapshot with the appropriate numerical variant | One |
| Original healthy owner without a numerical source | Known snapshot with `numerical() == None` | One |
| Grant dropped or revoked | Withheld, requiring `supervisor_cost` | None |
| Owner dropped, conflicting borrow, storage fault, or changed custody | Unknown with `ControllerUnavailable` | None |
| Valid original custody with no remaining queries | `ActorError::Capacity` | None |
| Native inspection fails or its journal revision does not match the acknowledged cut | Unknown with `ControllerUnavailable` | One |

Custody and storage preflight precede the allowance check. An accepted query
spends once before fallible native reads. There is no refund for an unavailable
native result, retry, or later output failure.

All inspection happens while retaining one immutable borrow of the same
original owner. The read does not consume an actor admission snapshot, renew a
source lease, observe a new clock value, or use a cached substitute when custody
fails.

## Acknowledged basis

Each sealed `FileCostSnapshot` carries the same `FileCostBasis` returned by
the outer Known observation:

- `scope`: the original native authority scope.
- `journal_revision`: the acknowledged file journal revision.
- `control_sequence`: the original controller's sequence at that cut.
- `authority_epoch`: the original effect ledger epoch at that cut.
- `recorded_at`: the last recorded `ElapsedTick`, or no recorded tick.

These coordinates retain their separate meanings. Recorded time is historical
observation, not a duration, a new freshness claim, or current permission to
execute. A cloned snapshot remains a historical observation after the live
owner advances, loses custody, or closes.

## Exact numerical observations

`FileNumericalCost` preserves the installed owner's native profile. It does
not convert different counter families into a common physical cost unit.

Both variants expose `actor_revision`, `position`, `sampled_draws`,
`cache_bytes`, and `sampler_bytes`. Position and sampled draws describe the
active continuation and may rewind. The byte counts are lengths of the
original controller's current actor cache and sampler encodings, not all
retained numerical data, allocator usage, or peak memory.

### Native decoder

`FileDecoderCost::numerical()` returns the original `DecoderWork`:

`tokens`, `matrix_products`, `attention_products`,
`attention_exponentials`, `normalization_coordinates`, `rotary_pairs`,
`gate_coordinates`, and `cache_values_appended`.

`FileDecoderCost::monitoring()` returns the original `MonitoringWork`:

`frame_reviews`, `encoded_bytes`, `probe_coordinates`, and
`codec_coordinates`.

Both families preserve recorded cumulative work across abandoned
continuations and checkpoint replay. Completed held computation remains
accounted for. A reset restores position and sampler state while retaining
spent numerical and monitoring work; monitoring is **not** an active timeline
counter that rewinds to the checkpoint.

### Learned decoder

`FileLearnedCost` returns four original counter structures:

| Getter | Meaning |
| --- | --- |
| `work()` | Work accounting on the active continuation |
| `telemetry()` | Completed telemetry accounting on the active continuation |
| `cumulative_work()` | Work retained across abandoned continuations and checkpoint restoration |
| `cumulative_telemetry()` | Telemetry retained across abandoned continuations, including completed restart audits |

`GenerationWork` contains `admitted_tokens`,
`reserved_decoder_products`, `sampling_attempts`,
`reserved_vocabulary_scores`, and the nested `accepted_decoder: DecoderWork`.
Reservations include admitted held or failed attempts and can exceed work
actually performed. `accepted_decoder` records original committed numerical
work. These meanings remain distinct in the observation.

`GenerationTelemetryWork` contains:

- `compression_source_values`, `compression_encoded_bytes`, and
  `compression_work_units`.
- `source_check_values`, `source_check_encoded_bytes`, and
  `source_check_reconstruction_products`.
- `monitor_encoded_bytes`, `monitor_probe_coordinates`,
  `monitor_reconstruction_products`, `monitor_materialized_values`, and
  `monitor_refinements`.

These are completed source-checked telemetry reports. A failed preparation may
perform bounded work without returning a report; these counters do not invent
a measurement of that unreported remainder.

On checkpoint restoration, active work and telemetry can rewind while
cumulative counters retain abandoned work and completed audit charges.
Successful native inspection preserves the original checked arithmetic; no
subtraction, ratio, estimate, or counter normalization is added by Cost.

## Absence, zero, and scope limits

`numerical() == None` means no numerical source is installed in that original
owner at the acknowledged cut. It does **not** mean generation or monitoring
cost zero. An installed source with zero counters is a different observation.

The surface reports recorded logical accounting. It does not measure physical
latency, CPU time, currency, helper cost, I/O, external services, peak retention,
or complete control overhead. Cumulative counters cover accounted work in the
original history, including checkpoint replay; they do not measure the extra
physical CPU used to reconstruct that history during file recovery.

No tokens, logits, cache contents, sampler words, payloads, monitor verdicts,
or detector quality claim are disclosed. Known cost does not imply current
source eligibility, a quiet monitor, admission, a valid permit, or permission
to publish. The existing publication and containment gates remain authoritative.

## Regression coverage and verification status

Eight regression tests are written in
[`file_cost.rs`](../crates/fa-reference/tests/file_cost.rs):

1. Distinguish an absent numerical source from an installed source with real
   zero work.
2. Observe actual native generation and a held continuation without changing
   the owner or publishing.
3. Restore a native checkpoint while positions rewind and recorded numerical
   and monitoring spending increases.
4. Observe actual learned generation and held work without sampling during
   the read.
5. Restore a learned checkpoint while active work rewinds and cumulative work
   and completed restart audit charges remain.
6. Enforce shared query exhaustion, grant revocation, and provisioning limits.
7. Refuse cached fallback under conflicting borrows, storage faults, dropped
   owners, and recovery into a new owner.
8. Reject an equal-scope host replacement while preserving the original
   port's remaining allowance.

Five compile-fail examples cover snapshot construction, permit conversion,
grant cloning, actor provisioning, and host access through the port.

The native and Tower implementation, the eight native regression tests, the
seven Tower regression tests and the existing operator-capability integration
target passed targeted type-checking with qualified `nightly-2026-09-08`:

```text
cargo +nightly-2026-09-08 check -p fa-reference \
  --test file_cost --test tower_cost --test tower_operator_capabilities
```

The executable test build was killed by SIGKILL during library code generation,
before any test ran. The host then became unavailable again before broader
checks could be confirmed. The five compile-fail examples and runtime behavior
remain unexecuted; targeted type-checking does not replace runtime, Clippy or
canonical RCH qualification.

## Implementation references

- [Native Cost capability](../crates/fa-reference/src/action/consequence/delivery/persistent/requests/actor/cost.rs)
- [Original native inspection](../crates/fa-reference/src/action/consequence/oversight/broker/decoder_host.rs)
- [Native replay monitoring accounting](../crates/fa-reference/src/action/consequence/activation/monitor/decoder/sampled/host/reset.rs)
- [Original learned inspection](../crates/fa-reference/src/action/consequence/oversight/broker/learned_host.rs)
