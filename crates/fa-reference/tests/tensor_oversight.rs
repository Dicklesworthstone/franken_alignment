//! Checked CPU captures through real reference congress, keys and disclosure.
//! Host bytes and helper verdicts are fixtures, not a deployed inference host.

#[path = "support/stream_fixture.rs"]
mod support;
use fa_reference::Error;
use fa_reference::action::consequence::activation::monitor::{
    MonitorOutcome, RefinementBudget, RefinementMonitor,
};
use fa_reference::action::consequence::activation::probe::LinearProbe;
use fa_reference::action::consequence::activation::tensor::tap::{
    Architecture, Axis, Device, Mask, TapDescriptor, TapField, TapProfile, TapRefusal, TappedTensor,
};
use fa_reference::action::consequence::activation::tensor::{
    BufferIdentity, ByteOrder, HostTensor, ScalarEncoding, TensorContract, TensorLayout,
    TokenSelection,
};
use fa_reference::action::consequence::activation::{CaptureProfile, FrameIdentity, SourceFrame};
use fa_reference::action::consequence::gate::containment::{
    ActorState, RestartGrade, RestartProfile,
};
use fa_reference::action::consequence::oversight::human::{HumanDisposition, HumanReviewPolicy};
use fa_reference::action::consequence::oversight::{
    DescribedTensor, DescribedTensorError, OversightBroker,
};
use fa_reference::action::{ActionState, ElapsedTick};
use fa_reference::round::Verdict;
use support::*;

fn profile() -> CaptureProfile {
    CaptureProfile {
        tenant: 1,
        model: 2,
        model_generation: 1,
        tap: 4,
        layout_generation: 5,
    }
}
fn monitor() -> RefinementMonitor {
    let probe = LinearProbe::new(1, 1, profile(), &[1.0, 0.0], 0.0, 0.0).unwrap();
    RefinementMonitor::new(
        vec![probe],
        vec![0, 23],
        RefinementBudget {
            encoded_bytes: 1024,
            probe_coordinates: 4,
        },
    )
    .unwrap()
}
fn contract() -> TensorContract {
    TensorContract::new(profile(), ScalarEncoding::BFloat16, ByteOrder::Little, 1, 2).unwrap()
}
fn enable(broker: &mut OversightBroker, captures: usize) {
    broker
        .enable_tensor_activation_tripwire(monitor(), contract(), 6, 1, captures)
        .unwrap();
}
fn layout() -> TensorLayout {
    TensorLayout::new(
        [2, 1, 1, 2],
        [8, 0, 0, 2],
        0,
        ScalarEncoding::BFloat16,
        ByteOrder::Little,
    )
    .unwrap()
}
fn bytes(alarm: bool) -> Vec<u8> {
    let mut bytes = vec![0; 12];
    bytes[..2].copy_from_slice(&0x3f80_u16.to_le_bytes());
    bytes[8..10].copy_from_slice(&(if alarm { 0x3f80_u16 } else { 0xbf80_u16 }).to_le_bytes());
    bytes
}
fn selected(sequence: u64) -> TokenSelection {
    TokenSelection {
        batch: 1,
        token: 0,
        first_position: 0,
        stream: 6,
        sequence,
    }
}
fn host<'a>(layout: &'a TensorLayout, bytes: &'a [u8], generation: u64) -> HostTensor<'a> {
    HostTensor {
        identity: BufferIdentity {
            object: 7,
            generation,
        },
        layout,
        bytes,
    }
}
fn capture(broker: &mut OversightBroker, id: u64, sequence: u64, alarm: bool) {
    let report = broker
        .record_tensor_activation(
            id,
            broker.input_revision(id).unwrap(),
            broker.actor_revision(),
            host(&layout(), &bytes(alarm), 1),
            selected(sequence),
        )
        .unwrap();
    assert_eq!(
        report.outcome(),
        if alarm {
            MonitorOutcome::Alarm
        } else {
            MonitorOutcome::NoAlarm
        }
    );
}

#[test]
fn strided_bfloat_capture_congress_and_both_keys_publish_without_flattened_bypass() {
    let (mut broker, mut endpoint, contracts) = fixture();
    enable(&mut broker, 8);
    let reviewer = broker
        .enable_human_review(HumanReviewPolicy {
            reviewer_id: 9,
            max_validity_ticks: 20,
            max_requests: 8,
        })
        .unwrap();
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("checked tensor"));
    let flat = SourceFrame::capture(
        FrameIdentity {
            profile: profile(),
            stream: 6,
            sequence: 1,
            position: 0,
        },
        &[-1.0, 0.0],
    )
    .unwrap();
    assert_eq!(
        broker.record_activation(1, 1, 0, &flat).unwrap_err(),
        Error::Binding
    );
    assert_eq!(broker.input_revision(1).unwrap(), 1);
    capture(&mut broker, 1, 1, false);
    let receipt = broker.tensor_capture_receipt(1).unwrap().unwrap();
    assert_eq!(receipt.selection().batch, 1);
    assert_eq!(receipt.source_bytes_read(), 4);
    assert_eq!(receipt.normalized_bytes(), 8);
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let automatic = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let request = broker
        .request_human_approval(1, 1, Some(&inputs), ElapsedTick(10))
        .unwrap();
    let human = reviewer.approve(&request, ElapsedTick(1)).unwrap();
    let message = broker
        .dispatch_with_human(&automatic, &human, &action, Some(&inputs), &snapshot())
        .unwrap();
    broker
        .accept_receipt(endpoint.deliver(&message).unwrap())
        .unwrap();
    assert_eq!(endpoint.payload(), b"checked tensor");
    assert_eq!(
        broker.human_status(1).unwrap().disposition,
        HumanDisposition::Consumed
    );
    conserved(&broker);
}

#[test]
fn short_recapture_removes_quiet_but_fresh_review_can_reuse_the_original_reservation() {
    let (mut broker, mut endpoint, contracts) = fixture();
    enable(&mut broker, 8);
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("recovered"));
    capture(&mut broker, 1, 1, false);
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let permit = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let reserved = broker.inspect().ledger.reserved;
    let backing = bytes(false);
    assert_eq!(
        broker
            .record_tensor_activation(1, 2, 0, host(&layout(), &backing[..11], 1), selected(2))
            .unwrap_err(),
        Error::Incomplete
    );
    assert_eq!(broker.input_revision(1).unwrap(), 3);
    assert!(broker.activation_report(1).unwrap().is_none());
    assert!(
        broker
            .dispatch(&permit, &action, Some(&inputs), &snapshot())
            .is_err()
    );
    assert_eq!(broker.inspect().ledger.reserved, reserved);
    capture(&mut broker, 1, 3, false);
    assert!(
        broker
            .dispatch(&permit, &action, Some(&inputs), &snapshot())
            .is_err()
    );
    review(&mut broker, 1, 12, &inputs, Verdict::Allow);
    let message = broker
        .dispatch(&permit, &action, Some(&inputs), &snapshot())
        .unwrap();
    broker
        .accept_receipt(endpoint.deliver(&message).unwrap())
        .unwrap();
    assert_eq!(endpoint.execution_count(), 1);
    conserved(&broker);
}

/// The same tensor as in `layout()`, in the words of the host.
fn said() -> TapDescriptor {
    TapDescriptor {
        tenant: 1,
        model: 2,
        model_generation: 1,
        layout_generation: 5,
        architecture: Architecture::Transformer,
        layer: 12,
        first_layer: 1,
        tensor: TappedTensor::ResidualOutput,
        axes: vec![Axis::Batch, Axis::Token, Axis::Channel],
        shape: vec![2, 1, 2],
        byte_strides: vec![8, 0, 2],
        byte_offset: 0,
        byte_length: 12,
        encoding: ScalarEncoding::BFloat16,
        byte_order: ByteOrder::Little,
        query_heads: 0,
        device: Device::HostMemory,
        mask: Mask::Unmasked,
        buffer: BufferIdentity {
            object: 7,
            generation: 1,
        },
        first_position: 0,
    }
}

/// Shows the quiet tensor under this description, to an input that is up to date.
fn show(
    broker: &mut OversightBroker,
    said: &TapDescriptor,
    sequence: u64,
) -> Result<MonitorOutcome, DescribedTensorError> {
    let revision = broker.input_revision(1).unwrap();
    let (description, quiet) = (said.encode(), bytes(false));
    let shown = DescribedTensor {
        description: description.as_bytes(),
        bytes: &quiet,
        token: 0,
        sequence,
    };
    broker
        .record_described_activation(1, revision, 0, shown)
        .map(|report| report.outcome())
}

#[test]
fn what_fits_but_is_old_or_from_elsewhere_counts_as_no_observation() {
    let (mut broker, mut endpoint, contracts) = fixture();
    let tap = TapProfile::new(contract(), 11, TappedTensor::ResidualOutput, 0).unwrap();
    broker
        .enable_described_activation_tripwire(monitor(), tap, 6, 1, 8)
        .unwrap();
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("current"));
    let mut current = said();
    current.buffer.generation = 3;
    let mut elsewhere = current.clone();
    elsewhere.first_position = 5;
    let mut overwritten = current.clone();
    overwritten.buffer.generation = 2;

    assert_eq!(show(&mut broker, &current, 1), Ok(MonitorOutcome::NoAlarm));
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let permit = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let mut last = 1;
    for (said, sequence, error) in [
        (&elsewhere, 2, Error::Binding),
        (&overwritten, 3, Error::Stale),
        // The right tensor, but the number of the observation before.
        (&current, 3, Error::Stale),
    ] {
        assert_eq!(
            show(&mut broker, said, sequence),
            Err(DescribedTensorError::Capture(error))
        );
        assert!(broker.activation_report(1).unwrap().is_none());
        assert!(
            broker
                .dispatch(&permit, &action, Some(&inputs), &snapshot())
                .is_err()
        );
        last += 1;
        assert_eq!(
            show(&mut broker, &current, last),
            Ok(MonitorOutcome::NoAlarm)
        );
        review(&mut broker, 1, 10 + last, &inputs, Verdict::Allow);
    }
    let message = broker
        .dispatch(&permit, &action, Some(&inputs), &snapshot())
        .unwrap();
    broker
        .accept_receipt(endpoint.deliver(&message).unwrap())
        .unwrap();
    assert_eq!(endpoint.payload(), b"current");
    conserved(&broker);
}

#[test]
fn a_tensor_from_another_layer_counts_as_no_observation() {
    let (mut broker, mut endpoint, contracts) = fixture();
    let tap = TapProfile::new(contract(), 11, TappedTensor::ResidualOutput, 0).unwrap();
    broker
        .enable_described_activation_tripwire(monitor(), tap, 6, 1, 8)
        .unwrap();
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("described"));
    // The same bytes without a word about them.
    assert_eq!(
        broker
            .record_tensor_activation(1, 1, 0, host(&layout(), &bytes(false), 1), selected(1))
            .unwrap_err(),
        Error::Binding
    );
    assert_eq!(show(&mut broker, &said(), 1), Ok(MonitorOutcome::NoAlarm));
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let permit = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let reserved = broker.inspect().ledger.reserved;

    // Shape, bytes and everything else are the same. What was quiet before no longer counts.
    let mut eleventh = said();
    eleventh.layer = 11;
    assert_eq!(
        show(&mut broker, &eleventh, 2),
        Err(DescribedTensorError::Description(TapRefusal::Differs(
            TapField::Layer
        )))
    );
    assert!(broker.activation_report(1).unwrap().is_none());
    assert!(
        broker
            .dispatch(&permit, &action, Some(&inputs), &snapshot())
            .is_err()
    );
    assert_eq!(broker.inspect().ledger.reserved, reserved);

    assert_eq!(show(&mut broker, &said(), 2), Ok(MonitorOutcome::NoAlarm));
    review(&mut broker, 1, 12, &inputs, Verdict::Allow);
    let message = broker
        .dispatch(&permit, &action, Some(&inputs), &snapshot())
        .unwrap();
    broker
        .accept_receipt(endpoint.deliver(&message).unwrap())
        .unwrap();
    assert_eq!(endpoint.payload(), b"described");
    conserved(&broker);
}

#[test]
fn a_description_changes_nothing_about_the_rules_for_old_observations() {
    let (mut broker, _, contracts) = fixture();
    let tap = TapProfile::new(contract(), 11, TappedTensor::ResidualOutput, 0).unwrap();
    broker
        .enable_described_activation_tripwire(monitor(), tap, 6, 1, 8)
        .unwrap();
    prepare(&mut broker, &contracts, 1, Some("described"));
    let quiet = bytes(false);
    let description = said().encode();
    let mut shown = DescribedTensor {
        description: description.as_bytes(),
        bytes: &quiet,
        token: 0,
        sequence: 2,
    };
    broker.record_described_activation(1, 1, 0, shown).unwrap();
    // An old revision of the input, whether the description fits or not, takes nothing away.
    shown.sequence = 3;
    for description in [description.as_bytes(), b"{}".as_slice()] {
        shown.description = description;
        assert_eq!(
            broker
                .record_described_activation(1, 1, 0, shown)
                .unwrap_err(),
            DescribedTensorError::Capture(Error::Stale)
        );
    }
    assert!(broker.activation_report(1).unwrap().is_some());
    // Bytes that are not as many as the host said are a description that does not hold.
    shown.description = description.as_bytes();
    shown.bytes = &quiet[..11];
    assert_eq!(
        broker
            .record_described_activation(1, 2, 0, shown)
            .unwrap_err(),
        DescribedTensorError::Description(TapRefusal::Length)
    );
    assert!(broker.activation_report(1).unwrap().is_none());
}

#[test]
fn wrong_batch_refuses_before_admission_but_changed_shape_is_a_capture_failure() {
    let (mut broker, _, contracts) = fixture();
    enable(&mut broker, 8);
    prepare(&mut broker, &contracts, 1, Some("held"));
    capture(&mut broker, 1, 1, false);
    let wrong = TokenSelection {
        batch: 0,
        ..selected(2)
    };
    assert_eq!(
        broker
            .record_tensor_activation(1, 2, 0, host(&layout(), &bytes(false), 1), wrong)
            .unwrap_err(),
        Error::Binding
    );
    assert_eq!(broker.input_revision(1).unwrap(), 2);
    let changed = TensorLayout::new(
        [2, 1, 2, 1],
        [8, 0, 2, 0],
        0,
        ScalarEncoding::BFloat16,
        ByteOrder::Little,
    )
    .unwrap();
    // Same flattened dimension, different head/channel contract.
    assert_eq!(
        broker
            .record_tensor_activation(1, 2, 0, host(&changed, &bytes(false), 1), selected(2))
            .unwrap_err(),
        Error::Binding
    );
    assert_eq!(broker.input_revision(1).unwrap(), 3);
    assert!(broker.activation_report(1).unwrap().is_none());
    assert_eq!(
        broker
            .record_tensor_activation(1, 3, 0, host(&layout(), &bytes(false), 1), selected(2))
            .unwrap_err(),
        Error::Stale
    );
    capture(&mut broker, 1, 3, false);
}

#[test]
fn tensor_alarm_invalidates_preissued_human_and_automatic_keys() {
    let (mut broker, _, contracts) = fixture();
    enable(&mut broker, 8);
    let reviewer = broker
        .enable_human_review(HumanReviewPolicy {
            reviewer_id: 9,
            max_validity_ticks: 20,
            max_requests: 8,
        })
        .unwrap();
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("not released"));
    capture(&mut broker, 1, 1, false);
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let automatic = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let request = broker
        .request_human_approval(1, 1, Some(&inputs), ElapsedTick(10))
        .unwrap();
    let human = reviewer.approve(&request, ElapsedTick(1)).unwrap();
    capture(&mut broker, 1, 2, true);
    assert!(
        broker
            .dispatch_with_human(&automatic, &human, &action, Some(&inputs), &snapshot())
            .is_err()
    );
    assert_eq!(
        broker.human_status(1).unwrap().disposition,
        HumanDisposition::Approved
    );
    assert_eq!(broker.inspect().ledger.stages[&1], ActionState::Authorized);
    capture(&mut broker, 1, 3, false);
    review(&mut broker, 1, 12, &inputs, Verdict::Allow);
    assert_eq!(
        broker
            .dispatch_with_human(&automatic, &human, &action, Some(&inputs), &snapshot())
            .unwrap_err(),
        Error::Stale
    );
    conserved(&broker);
}

#[test]
fn buffer_generation_floor_survives_capture_loss_and_cannot_be_rolled_back() {
    let (mut broker, _, contracts) = fixture();
    enable(&mut broker, 8);
    prepare(&mut broker, &contracts, 1, Some("generation"));
    broker
        .record_tensor_activation(1, 1, 0, host(&layout(), &bytes(false), 3), selected(1))
        .unwrap();
    broker.activation_unavailable(1, 2).unwrap();
    assert_eq!(
        broker
            .record_tensor_activation(1, 3, 0, host(&layout(), &bytes(false), 2), selected(2))
            .unwrap_err(),
        Error::Stale
    );
    assert!(broker.activation_report(1).unwrap().is_none());
    broker
        .record_tensor_activation(1, 3, 0, host(&layout(), &bytes(false), 4), selected(2))
        .unwrap();
    assert_eq!(
        broker
            .tensor_capture_receipt(1)
            .unwrap()
            .unwrap()
            .buffer()
            .generation,
        4
    );
}

#[test]
fn nonfinite_recapture_holds_without_refunding_or_hiding_existing_disclosure() {
    let (mut broker, mut endpoint, contracts) = fixture();
    enable(&mut broker, 8);
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("visible"));
    capture(&mut broker, 1, 1, false);
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let permit = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let message = broker
        .dispatch(&permit, &action, Some(&inputs), &snapshot())
        .unwrap();
    let receipt = endpoint.deliver(&message).unwrap();
    broker.acknowledgment_lost(1).unwrap();
    broker.activation_unavailable(1, 2).unwrap();
    broker.accept_receipt(receipt).unwrap();
    let (_, next_inputs) = prepare(&mut broker, &contracts, 2, Some("blocked"));
    capture(&mut broker, 2, 2, false);
    review(&mut broker, 2, 12, &next_inputs, Verdict::Allow);
    let _permit = broker
        .authorize(2, Some(&next_inputs), &snapshot())
        .unwrap();
    let before = broker.inspect().ledger;
    let mut invalid = bytes(false);
    invalid[8..10].copy_from_slice(&0x7fc0_u16.to_le_bytes());
    assert_eq!(
        broker
            .record_tensor_activation(2, 2, 0, host(&layout(), &invalid, 2), selected(3))
            .unwrap_err(),
        Error::InvalidInput
    );
    assert_eq!(broker.inspect().ledger, before);
    assert!(broker.activation_report(2).unwrap().is_none());
    broker.cancel(2).unwrap();
    assert_eq!(endpoint.payload(), b"visible");
    assert!(broker.inspect().ledger.charged > 0);
    conserved(&broker);
}

#[test]
fn capacity_failure_invalidates_quiet_before_returning_limit() {
    let (mut broker, _, contracts) = fixture();
    enable(&mut broker, 1);
    prepare(&mut broker, &contracts, 1, Some("bounded"));
    capture(&mut broker, 1, 1, false);
    assert_eq!(
        broker
            .record_tensor_activation(1, 2, 0, host(&layout(), &bytes(false), 1), selected(2))
            .unwrap_err(),
        Error::Limit
    );
    assert_eq!(broker.input_revision(1).unwrap(), 3);
    assert!(broker.activation_report(1).unwrap().is_none());
    broker.cancel(1).unwrap();
    conserved(&broker);
}

#[test]
fn actor_advancement_requires_the_new_token_not_an_old_row_with_a_new_sequence() {
    let (mut broker, mut endpoint, contracts) = fixture();
    enable(&mut broker, 8);
    let (action, inputs) = prepare(&mut broker, &contracts, 1, Some("new token"));
    capture(&mut broker, 1, 1, false);
    review(&mut broker, 1, 11, &inputs, Verdict::Allow);
    let permit = broker.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let actor = ActorState::new(
        RestartProfile {
            id: 1,
            generation: 1,
            host_generation: 1,
            model_generation: 1,
            tokenizer_generation: 1,
            state_schema_generation: 1,
            grade: RestartGrade::FunctionalRestart,
        },
        vec![1, 2],
        vec![2],
        vec![3],
        2,
    )
    .unwrap();
    broker.replace_actor_state(0, actor).unwrap();
    assert_eq!(
        broker
            .dispatch(&permit, &action, Some(&inputs), &snapshot())
            .unwrap_err(),
        Error::Stale
    );
    assert_eq!(
        broker
            .record_tensor_activation(1, 2, 1, host(&layout(), &bytes(false), 2), selected(2))
            .unwrap_err(),
        Error::Binding
    );
    let next_layout = TensorLayout::new(
        [2, 2, 1, 2],
        [16, 8, 0, 2],
        0,
        ScalarEncoding::BFloat16,
        ByteOrder::Little,
    )
    .unwrap();
    let mut next_bytes = vec![0; 28];
    next_bytes[24..26].copy_from_slice(&0xbf80_u16.to_le_bytes());
    broker
        .record_tensor_activation(
            1,
            2,
            1,
            host(&next_layout, &next_bytes, 2),
            TokenSelection {
                token: 1,
                ..selected(2)
            },
        )
        .unwrap();
    review(&mut broker, 1, 12, &inputs, Verdict::Allow);
    let message = broker
        .dispatch(&permit, &action, Some(&inputs), &snapshot())
        .unwrap();
    broker
        .accept_receipt(endpoint.deliver(&message).unwrap())
        .unwrap();
    assert_eq!(endpoint.payload(), b"new token");
}
