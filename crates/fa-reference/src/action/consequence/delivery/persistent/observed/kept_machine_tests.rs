//! An ordinary owner keeps the machine that its last step replaced and moves it forward,
//! instead of replaying the whole history. Both ways must be the same in everything that
//! an owner answers, stores or shows.
use super::containment_storage_tests::{changed, reset_request};
use super::*;
use std::path::Path;

fn kept(host: &FileOversight) -> Option<usize> {
    host.learned_replay
        .as_ref()
        .map(|kept| kept.verified_events())
}

/// The stored history without the folder it lies in, after checking that the owner shows
/// exactly what a full replay of the stored bytes gives.
fn stored(host: &FileOversight) -> Vec<u8> {
    let bytes = host.store.read(host.profile.delivery.limits.bytes).unwrap();
    assert_eq!(
        bytes,
        journal::encode(&host.profile, host.store.identity(), &host.events).unwrap()
    );
    assert_eq!(canonical(host).snapshot(host.events.len()), host.inspect());
    journal::encode(&host.profile, Path::new("/one place"), &host.events).unwrap()
}

struct Run {
    host: FileOversight,
    /// Throw the kept machine away before every step.
    cold: bool,
    seen: Vec<(String, Vec<u8>, FileDeliverySnapshot)>,
}
impl Run {
    fn step<T: std::fmt::Debug>(&mut self, act: impl FnOnce(&mut FileOversight) -> T) -> T {
        if self.cold {
            self.host.learned_replay = None;
        }
        let before = self.host.events.len();
        let answer = act(&mut self.host);
        if self.host.events.len() > before {
            assert_eq!(kept(&self.host), Some(before), "{answer:?}");
        }
        self.look(format!("{answer:?}"));
        answer
    }
    fn look(&mut self, answer: String) {
        let stored = stored(&self.host);
        self.seen.push((answer, stored, self.host.inspect()));
    }
}

fn whole_run(cold: bool) -> Vec<(String, Vec<u8>, FileDeliverySnapshot)> {
    let root = Directory::new();
    let (host, reviewer) = create(&root);
    let mut run = Run {
        host,
        cold,
        seen: Vec::new(),
    };
    run.step(|host| host.record_actor_state(host.revision(), changed(host)))
        .unwrap();
    let checkpoint = run
        .step(|host| host.capture_actor_checkpoint(host.revision(), 77, 1, 0))
        .unwrap();
    let Run { host, seen, .. } = &mut run;
    let (action, inputs, automatic, request) = prepared_each(host, &mut |host| {
        seen.push((String::new(), stored(host), host.inspect()));
        if cold {
            host.learned_replay = None;
        }
    });
    run.look(format!("{action:?}"));
    // One step that the machine refuses, and one that never reaches it.
    run.step(|host| host.open_reveals(host.revision(), 101))
        .unwrap_err();
    run.step(|host| host.observe_time(0, ElapsedTick(2)))
        .unwrap_err();
    let human = run
        .step(|host| {
            let revision = host.revision();
            reviewer.approve(host, revision, &request)
        })
        .unwrap();
    run.step(|host| {
        host.dispatch(
            host.revision(),
            &automatic,
            &human,
            &action,
            &inputs,
            snapshot(),
        )
    })
    .unwrap();
    run.step(|host| host.publish(host.revision(), 1)).unwrap();
    // Two events in one step.
    run.step(|host| host.reconcile_attempt_at(host.revision(), 1, ElapsedTick(2)))
        .unwrap();
    assert_eq!(run.host.inspect().executions, 1);
    run.step(|host| {
        let again = ActionSpec {
            target: Some(host.inspect().target),
            // Admission compiles these from the policy; a proposal must not bring any.
            required_witnesses: Vec::new(),
            ..action.spec().clone()
        };
        host.propose(host.revision(), 2, again, snapshot())
    })
    .unwrap();
    run.step(|host| host.cancel(host.revision(), 2)).unwrap();
    run.step(|host| {
        let request = reset_request(host);
        host.reset_actor(host.revision(), &checkpoint, request)
    })
    .unwrap();
    run.step(|host| {
        let control = host.inspect().control;
        host.request_stop(
            host.revision(),
            StopRequest {
                operation: 9,
                expected_control_sequence: control.sequence,
                expected_authority_epoch: control.ledger.epoch,
            },
        )
    })
    .unwrap();
    run.step(|host| host.observe_time(host.revision(), ElapsedTick(3)))
        .unwrap();
    // The end of a stop replays everything and leaves the kept machine where it was. The
    // step after it must catch up over all that happened since.
    let older = kept(&run.host);
    let end = run
        .host
        .progress_stop(run.host.revision(), ElapsedTick(4))
        .unwrap();
    assert!(end.progress.drained());
    run.look(format!("{end:?}"));
    if !cold {
        assert_eq!(kept(&run.host), older);
        assert!(older.unwrap() + 1 < run.host.events.len());
    }
    run.step(|host| host.observe_time(host.revision(), ElapsedTick(5)))
        .unwrap();
    run.seen
}

#[test]
fn a_run_is_the_same_with_and_without_the_kept_machine() {
    let warm = whole_run(false);
    let cold = whole_run(true);
    assert_eq!(warm.len(), cold.len());
    for (step, (warm, cold)) in warm.iter().zip(&cold).enumerate() {
        assert_eq!(warm.0, cold.0, "answer of step {step}");
        assert!(warm.1 == cold.1, "stored bytes after step {step}");
        assert_eq!(warm.2, cold.2, "state after step {step}");
    }
}

#[test]
fn a_step_that_was_refused_or_not_stored_leaves_no_machine_behind() {
    let root = Directory::new();
    let (mut host, _reviewer) = create(&root);
    assert_eq!(kept(&host), Some(host.events.len() - 1));
    let before = host.inspect();
    host.open_reveals(host.revision(), 999).unwrap_err();
    assert_eq!(kept(&host), None);
    assert_eq!(host.inspect(), before);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    assert_eq!(kept(&host), Some(host.events.len() - 1));
    stored(&host);

    for stage in BARRIERS {
        let root = Directory::new();
        let (mut host, _reviewer) = create(&root);
        let before = host.inspect();
        host.store.fail_once(stage);
        check_failure(
            host.observe_time(host.revision(), ElapsedTick(2))
                .unwrap_err(),
            stage,
        );
        assert_eq!(kept(&host), None);
        assert_eq!(host.inspect(), before);
        assert_eq!(
            host.observe_time(host.revision(), ElapsedTick(2)),
            Err(JournalError::Unavailable)
        );
        drop(host);
        let (mut host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(3)).unwrap();
        assert_eq!(kept(&host), Some(host.events.len() - 1));
        stored(&host);
    }
}
