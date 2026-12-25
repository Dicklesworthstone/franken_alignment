//! Input interchange tests; numerical witnesses remain comparison-only bytes.
use super::*;
use crate::action::consequence::gate::ReviewBinding;

fn request() -> CheckpointRequest {
    CheckpointRequest::Reset {
        checkpoint: 7,
        control: FileResetRequest {
            operation: 1,
            expected_control_sequence: 2,
            expected_actor_revision: 3,
            expected_authority_epoch: 4,
            binding: ReviewBinding {
                round: 9,
                evidence_root: [17; 32],
                reducer_generation: 1,
            },
            retained_targets: Vec::new(),
        },
        budget: DecoderBudget {
            scalar_products: 123,
        },
    }
}

fn stream_reset() -> CheckpointRequest {
    let CheckpointRequest::Reset {
        checkpoint,
        control,
        budget,
    } = request()
    else {
        unreachable!();
    };
    CheckpointRequest::StreamReset {
        checkpoint,
        control,
        budget,
        first_incident_sequence: 2,
    }
}

#[test]
fn checkpoint_input_codec_is_lossless_and_rejects_every_truncation() {
    for original in [
        CheckpointRequest::Capture {
            checkpoint: 7,
            actor_revision: 8,
            epoch: 9,
        },
        request(),
        CheckpointRequest::StreamCapture {
            checkpoint: 7,
            actor_revision: 8,
            epoch: 9,
            after_request: 91,
        },
        stream_reset(),
    ] {
        let mut w = Writer::new(4096);
        write_request(&mut w, &original).unwrap();
        let bytes = w.finish();
        let mut r = Reader::new(&bytes);
        assert_eq!(read_request(&mut r).unwrap(), original);
        r.end().unwrap();
        for end in 0..bytes.len() {
            assert!(read_request(&mut Reader::new(&bytes[..end])).is_err());
        }
        let event =
            DecoderEvent::Checkpoint(original, Rc::from(&b"comparison, never imported state"[..]));
        let mut w = Writer::new(4096);
        super::super::write(&mut w, &event).unwrap();
        let bytes = w.finish();
        assert_eq!(bytes[0], 4); // No previous numerical subtag changes.
        let mut r = Reader::new(&bytes);
        let decoded = super::super::read(&mut r).unwrap();
        r.end().unwrap();
        let mut w = Writer::new(4096);
        super::super::write(&mut w, &decoded).unwrap();
        assert_eq!(w.finish(), bytes);
        for end in 0..bytes.len() {
            assert!(super::super::read(&mut Reader::new(&bytes[..end])).is_err());
        }
    }
}

#[test]
fn ordinary_checkpoint_bytes_do_not_acquire_stream_capture_or_reset_custody() {
    let plain_capture = CheckpointRequest::Capture {
        checkpoint: 7,
        actor_revision: 8,
        epoch: 9,
    };
    let typed_capture = CheckpointRequest::StreamCapture {
        checkpoint: 7,
        actor_revision: 8,
        epoch: 9,
        after_request: 91,
    };
    for (plain, typed, plain_tag, typed_tag) in [
        (plain_capture, typed_capture, 0, 2),
        (request(), stream_reset(), 1, 3),
    ] {
        let mut plain_writer = Writer::new(4096);
        write_request(&mut plain_writer, &plain).unwrap();
        let mut plain_bytes = plain_writer.finish();
        let mut typed_writer = Writer::new(4096);
        write_request(&mut typed_writer, &typed).unwrap();
        let typed_bytes = typed_writer.finish();
        assert_eq!(plain_bytes[0], plain_tag);
        assert_eq!(typed_bytes[0], typed_tag);
        assert_eq!(typed_bytes.len(), plain_bytes.len() + 8);
        assert_eq!(&typed_bytes[1..plain_bytes.len()], &plain_bytes[1..]);
        // Relabeling an ordinary old record cannot manufacture the additional
        // original source request or incident frontier required by the new kind.
        plain_bytes[0] = typed_tag;
        assert!(read_request(&mut Reader::new(&plain_bytes)).is_err());
    }
}

#[test]
fn malformed_checkpoint_inputs_and_missing_comparison_material_are_not_admitted() {
    let mut w = Writer::new(4096);
    assert_eq!(
        write_request(
            &mut w,
            &CheckpointRequest::Capture {
                checkpoint: 0,
                actor_revision: 0,
                epoch: 0
            }
        ),
        Err(Error::InvalidInput)
    );
    let mut invalid = request();
    if let CheckpointRequest::Reset { budget, .. } = &mut invalid {
        budget.scalar_products = MAX_DECODER_PRODUCTS + 1;
    }
    assert_eq!(
        write_request(&mut Writer::new(4096), &invalid),
        Err(Error::Limit)
    );
    let mut invalid = request();
    if let CheckpointRequest::Reset { control, .. } = &mut invalid {
        control.binding.evidence_root = [0; 32];
    }
    assert_eq!(
        write_request(&mut Writer::new(4096), &invalid),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        super::super::write(
            &mut Writer::new(4096),
            &DecoderEvent::Checkpoint(request(), Rc::from(&b""[..]))
        ),
        Err(Error::Incomplete)
    );
    assert_eq!(
        read_request(&mut Reader::new(&[255])),
        Err(Error::InvalidInput)
    );
    assert_eq!(
        write_request(
            &mut Writer::new(4096),
            &CheckpointRequest::StreamCapture {
                checkpoint: 7,
                actor_revision: 8,
                epoch: 9,
                after_request: 0,
            },
        ),
        Err(Error::InvalidInput)
    );
    let mut invalid = stream_reset();
    if let CheckpointRequest::StreamReset {
        first_incident_sequence,
        ..
    } = &mut invalid
    {
        *first_incident_sequence = 0;
    }
    assert_eq!(
        write_request(&mut Writer::new(4096), &invalid),
        Err(Error::InvalidInput)
    );
}
