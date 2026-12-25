//! Exact paired custody for offline maintenance, including genuine successor
//! history, independent output failures and deadlines after report delivery.
#[path = "maintenance/predictive.rs"]
mod predictive;
use super::*;
use crate::workflow::actor_service::learned::evaluation::maintenance;
use crate::workflow::continuation::checkpoint::AcknowledgedOutput;
use std::{cell::Cell, collections::BTreeMap};

fn request(root: &Root) -> PathBuf {
    let path = root.0.join("maintenance-window.json");
    fs::write(&path,
        br#"{"schema_version":"fa.native-andon-window/1","window":3,"start":0,"end":100,"false_stops_allowed":1,"cost_per_stop":11}"#,
    ).unwrap();
    path
}

fn maintenance_args(
    root: &Root,
    original: &Historical,
    output: &Archives,
    tag: &str,
) -> Vec<String> {
    let actor = peers::actor_profile(root, &original.config, original.loaded.request);
    let configured =
        topology_fixture::command_inputs(root, &original.config, &original.recipe, &actor);
    let accounting = accounting_for(root, original.evaluation_revision, tag);
    let topology = topology_profile(root, &original.pair, Some(output), 99, tag);
    vec![
        "maintain-learned-andon".into(),
        configured[1].clone(),
        original.recipe.display().to_string(),
        accounting.display().to_string(),
        "register-window".into(),
        request(root).display().to_string(),
        "--history-anchor".into(),
        original.pair.history.display().to_string(),
        "--retain-history-anchor".into(),
        output.history.display().to_string(),
        "--topology-profile".into(),
        topology.display().to_string(),
    ]
}

fn store_bytes(path: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(path)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().to_str().unwrap().to_owned(),
                fs::read(entry.path()).unwrap(),
            )
        })
        .collect()
}

fn assert_offline(root: &Root, original: &Historical) {
    let actor = peers::actor_profile(root, &original.config, original.loaded.request);
    let reviewer = fixture::peers(root, &original.config);
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(original.loaded.request).exists());
    assert!(!crate::workflow::control::socket_path(&reviewer, original.loaded.request).exists());
    assert!(
        !evaluator::Settings::read(&root.0.join("evaluator.json"))
            .unwrap()
            .socket_path()
            .exists()
    );
    for name in [
        "evidence.json",
        "native-roster.json",
        "helper-weights.safetensors",
        "live-1.json",
        "inventory-1.json",
        "live-99.json",
        "inventory-99.json",
    ] {
        assert!(!root.0.join(name).exists());
    }
}

#[test]
fn valid_older_source_history_pair_refuses_a_genuine_canonical_successor_before_fence() {
    let root = Root::new();
    let mut original = prepared(&root, true, true);
    let input = original.pair.read();
    // Retain an actual withdrawn pair first. A subsequent original Time must
    // leave its graph, availability, guards and source work unchanged, so only
    // the complete history extent can reject this otherwise valid old prefix.
    let cursor = verified_history(
        &root,
        &original.config,
        &mut original.loaded,
        &original.pair,
        original.evaluation_revision,
    );
    let (mut host, roles) = cursor.finish().unwrap();
    let recovered = roles
        .topology_observer
        .recovered_topology_checkpoint(&host, &input)
        .unwrap();
    assert!(!recovered.available());
    let withdrawn = Archives::named(&root, "withdrawn");
    AcknowledgedOutput::admit(&original.config, &withdrawn.source)
        .unwrap()
        .retain(&recovered)
        .unwrap();
    archive::export_acknowledged(recovered.history_anchor(), &withdrawn.history).unwrap();
    original.pair = withdrawn;
    let graph = host.mediation_snapshot().unwrap();
    host.observe_time(host.revision(), ElapsedTick(1001))
        .unwrap();
    let later_graph = host.mediation_snapshot().unwrap();
    assert_eq!(later_graph.graph, graph.graph);
    assert_eq!(later_graph.available, graph.available);
    assert_eq!(later_graph.accepted, graph.accepted);
    assert_eq!(host.revision(), recovered.history_anchor().revision() + 1);
    let canonical = host.inspect();
    drop((roles, host));
    let output = Archives::named(&root, "stale-prefix-refused");
    let args = maintenance_args(&root, &original, &output, "stale-prefix");
    let old_history = fs::read(&original.pair.history).unwrap();
    let old_source = fs::read(&original.pair.source).unwrap();
    fs::write(
        original.config.store.join("delivery.pending"),
        b"independent unacknowledged stage",
    )
    .unwrap();
    let before = store_bytes(&original.config.store);
    remove_live_inputs(&root);
    let mut bytes = Vec::new();
    let result =
        maintenance::command_with_elapsed(&args, &mut bytes, &mut || Duration::ZERO, &mut || {
            panic!("prefix refusal read a clock")
        });
    assert!(
        result
            .as_ref()
            .unwrap_err()
            .contains("journal advanced beyond the source checkpoint"),
        "{result:?}"
    );
    assert_eq!(store_bytes(&original.config.store), before);
    let after = FileOversight::read_publication_with_learned_generation(
        &original.config.store,
        &original.config.profile,
        &original.loaded.generation,
    )
    .unwrap();
    assert_eq!(after, canonical);
    assert_eq!(fs::read(&original.pair.history).unwrap(), old_history);
    assert_eq!(fs::read(&original.pair.source).unwrap(), old_source);
    assert!(!output.history.exists() && !output.source.exists());
    assert!(bytes.is_empty());
    assert_offline(&root, &original);
}

struct ReportWriter<'a> {
    bytes: Vec<u8>,
    failure: u8,
    elapsed: &'a Cell<Duration>,
}

impl Write for ReportWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.failure == 1 && self.bytes.len() >= 17 {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "fixture report write",
            ));
        }
        let count = if self.failure == 1 {
            bytes.len().min(17)
        } else {
            bytes.len()
        };
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.failure == 2 {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "fixture report flush",
            ));
        }
        if self.failure == 3 {
            self.elapsed.set(Duration::from_millis(60_000));
        }
        Ok(())
    }
}

#[test]
fn original_window_keeps_truthful_paired_custody_after_output_failure_or_late_flush() {
    // 0: success, 1: partial stdout, 2: failed flush, 3: deadline after flush,
    // 4: history destination race, 5: source destination race. Failures happen
    // only after the original Fence; none is permission to repeat the action.
    for failure in 0..6 {
        let root = Root::new();
        let mut original = prepared(&root, false, true);
        let before = original.pair.read();
        let output = Archives::named(&root, "maintenance");
        let args = maintenance_args(&root, &original, &output, "maintenance");
        let history_bytes = fs::read(&original.pair.history).unwrap();
        let source_bytes = fs::read(&original.pair.source).unwrap();
        let canonical = original.config.store.join("delivery.bin");
        let initial_bytes = fs::metadata(&canonical).unwrap().len();
        remove_live_inputs(&root);
        let elapsed = Cell::new(Duration::ZERO);
        let injected = Cell::new(false);
        let mut writer = ReportWriter {
            bytes: Vec::new(),
            failure,
            elapsed: &elapsed,
        };
        let result = maintenance::command_with_elapsed(
            &args,
            &mut writer,
            &mut || {
                if failure >= 4
                    && !injected.get()
                    && fs::metadata(&canonical).unwrap().len() > initial_bytes
                {
                    // Admission has already checked absent destinations. A real
                    // create_new collision now fails one export independently.
                    let path = if failure == 4 {
                        &output.history
                    } else {
                        &output.source
                    };
                    fs::write(path, b"other acknowledged custodian").unwrap();
                    injected.set(true);
                }
                elapsed.get()
            },
            &mut || panic!("window maintenance read the clock"),
        );
        assert_eq!(result.is_ok(), failure == 0, "case {failure}: {result:?}");
        assert_eq!(injected.get(), failure >= 4);
        if failure == 3 {
            assert!(result.as_ref().unwrap_err().contains("deadline"));
        }
        let after = FileOversight::read_publication_with_learned_generation(
            &original.config.store,
            &original.config.profile,
            &original.loaded.generation,
        )
        .unwrap();
        assert_eq!(after.revision, original.snapshot.revision + 2);
        assert_eq!(after.executions, original.snapshot.executions);
        assert_eq!(after.payload, original.snapshot.payload);
        assert_eq!(
            after.control.ledger.charged,
            original.snapshot.control.ledger.charged
        );
        assert_eq!(
            after.control.ledger.reserved,
            original.snapshot.control.ledger.reserved
        );
        assert_eq!(fs::read(&original.pair.history).unwrap(), history_bytes);
        assert_eq!(fs::read(&original.pair.source).unwrap(), source_bytes);
        if failure != 4 {
            assert_eq!(
                archive::load(&output.history).unwrap().revision(),
                after.revision
            );
        } else {
            assert_eq!(
                fs::read(&output.history).unwrap(),
                b"other acknowledged custodian"
            );
        }
        if failure != 5 {
            let saved = TopologyCheckpoint::read_trusted(
                &mut Cursor::new(fs::read(&output.source).unwrap()),
                MAX_TOPOLOGY_CHECKPOINT_BYTES,
            )
            .unwrap();
            assert_eq!(saved.history_anchor().revision(), after.revision);
            assert_pair(&before, &saved);
            if failure != 4 {
                assert_eq!(
                    saved.history_anchor(),
                    &archive::load(&output.history).unwrap()
                );
            }
        } else {
            assert_eq!(
                fs::read(&output.source).unwrap(),
                b"other acknowledged custodian"
            );
        }
        if failure != 1 {
            let report = strict_json::parse(&writer.bytes, KNOWLEDGE_JSON_LIMITS).unwrap();
            assert_eq!(
                field(&report, &["schema_version"]).as_str(),
                Some("fa.learned-andon-maintenance/1")
            );
            assert_eq!(field(&report, &["outcome"]).as_str(), Some("applied"));
            assert_eq!(
                field(&report, &["history_anchor_retained"]).as_bool(),
                Some(failure != 4)
            );
            assert_eq!(
                field(&report, &["topology_checkpoint_retained"]).as_bool(),
                Some(failure != 5)
            );
            assert_eq!(number(&report, &["journal_revision"]), after.revision);
            assert_eq!(
                number(&report, &["source_checkpoint_revision"]),
                after.revision
            );
            assert_eq!(
                number(&report, &["evaluation_revision"]),
                original.evaluation_revision
            );
            assert_eq!(
                number(&report, &["sampled_draws"]),
                original.numerical.numerical.sampled_draws
            );
            assert_eq!(field(&report, &["paused"]).as_bool(), Some(true));
        } else {
            assert_eq!(writer.bytes.len(), 17);
        }
        if failure == 0 {
            // The next original recovery accepts the independently updated
            // exact inventory and both outputs, without touching next sources.
            let accounting = root.0.join("andon.json");
            let content = fs::read_to_string(&accounting).unwrap().replace(
                "\"current_windows\": [",
                "\"current_windows\": [{\"window\":3,\"start\":0,\"end\":100,\"false_stops_allowed\":1,\"cost_per_stop\":11},",
            );
            fs::write(&accounting, content).unwrap();
            let cursor = verified_history(
                &root,
                &original.config,
                &mut original.loaded,
                &output,
                original.evaluation_revision,
            );
            let (host, _) = cursor.finish().unwrap();
            assert_eq!(
                host.andon_ledger().unwrap().windows()[&3]
                    .budget
                    .cost_per_stop,
                11
            );
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                original.numerical.numerical
            );
            assert!(host.learned_generation_inspection().unwrap().paused);
        }
        assert_offline(&root, &original);
    }
}
