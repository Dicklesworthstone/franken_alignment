//! An already acquired cooperative forecast is never discarded by a reset
//! opportunity. Missing custody and lost statistical coverage remain failures.
use super::super::super::super::super::{generation, live_reset, prediction};
use super::*;

#[test]
fn opening_the_prompt_reset_requires_the_original_unacquired_observer_without_spending_work() {
    // Clean custody opens once. The paired negatives differ only in whether the
    // original observer is missing, has acquired a forecast, or lost coverage.
    for failure in 0..4 {
        let root = Root::new();
        let mut config = configured_reset(&root);
        let path = restart_fixture(&root);
        forecast::install_restart(&root, &path, 60_000);
        evidence(&root, &config, 1, true, false);
        let mut loaded = recipe::load(&path, &config, true).unwrap();
        loaded.checkpoint_on_generation = Some(checkpoint());
        let peers = fixture::peers(&root, &config);
        let actor = actor_profile(&root, &config, 1);
        let (_, selected) = reset_at_prompt(&root, &actor);
        selected
            .check(&config, &loaded, &actor, &peers, None)
            .unwrap();
        let (host, _reviewer, observer, _identity) =
            recovery::create_selected(&config, &loaded).unwrap();
        let mut predictor = prediction::Session::new(loaded.request, observer.unwrap());
        let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
        let mut driver = FileSupervisedDriver::new(supervisor);
        let deadline = deadline();
        for _ in 0..16 {
            let current = driver
                .supervisor()
                .host()
                .unwrap()
                .learned_generation_inspection()
                .unwrap()
                .numerical;
            if current.status == GenerationStatus::Generating {
                break;
            }
            assert!(current.status.is_active());
            refresh(&mut driver, &mut config, &deadline, &mut || {
                ElapsedTick(1000)
            })
            .unwrap();
            let mut host = driver.supervisor_mut().host_mut().unwrap();
            let revision = host.revision();
            host.advance_learned_generation(revision, current.actor_revision, current.position)
                .unwrap()
                .unwrap();
        }
        checkpoint()
            .capture(&mut *driver.supervisor_mut().host_mut().unwrap())
            .unwrap();
        let mut service = Some(selected.start(&actor, port, &driver, &deadline).unwrap());
        if failure >= 2 {
            let mut host = driver.supervisor_mut().host_mut().unwrap();
            predictor.begin_message(&mut host).unwrap();
            assert!(predictor.has_message());
            if failure == 3 {
                let forecast = host.action_consistency_deadline().unwrap().unwrap();
                assert!(
                    predictor
                        .expire_forecast(&mut host, forecast, forecast.expires_at)
                        .unwrap()
                );
                assert!(host.action_consistency_snapshot().unwrap().coverage_lost);
            }
        }
        let (numerical_before, consistency_before, usage_before) = {
            let host = driver.supervisor().host().unwrap();
            (
                host.learned_generation_inspection().unwrap(),
                host.action_consistency_snapshot().unwrap(),
                host.learned_recovery_usage().unwrap(),
            )
        };
        let disk = fs::read(config.store.join("delivery.bin")).unwrap();
        let mut numerical = Some(generation::Session::new());
        let result = live_reset::prepare(
            &mut service,
            &mut driver,
            &mut numerical,
            true,
            if failure == 1 { None } else { Some(&predictor) },
        );
        assert_eq!(result.is_ok(), failure == 0, "case {failure}: {result:?}");
        assert_eq!(service.as_ref().unwrap().stream_reset_open(), failure == 0);
        assert_eq!(numerical.is_none(), failure == 0);
        assert_eq!(predictor.has_message(), failure >= 2);
        let host = driver.supervisor().host().unwrap();
        assert_eq!(
            host.learned_generation_inspection().unwrap(),
            numerical_before
        );
        assert_eq!(
            host.action_consistency_snapshot().unwrap(),
            consistency_before
        );
        assert_eq!(host.learned_recovery_usage().unwrap(), usage_before);
        assert_eq!(fs::read(config.store.join("delivery.bin")).unwrap(), disk);
    }
}
