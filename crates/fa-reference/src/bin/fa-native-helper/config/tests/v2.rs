use super::*;
use fa_reference::action::consequence::oversight::helper_client::native::NativeEvaluationStatus;
use fa_reference::action::consequence::oversight::helper_client::native::bootstrap::files::sharded::MAX_SHARDED_ASSET_READ_BYTES;
use fa_reference::action::consequence::activation::tensor::kv::decoder::safetensors::shards::MAX_WEIGHT_SHARDS;
use fa_reference::round::Verdict;

fn weight_budget() -> WeightReadBudget {
    WeightReadBudget::new(1_048_576, 4096).unwrap()
}

#[test]
fn worker_v2_every_declared_layout_and_format_loads_the_original_evaluator() {
    for sharded in [false, true] {
        for json in [false, true] {
            let mut fixture = assets::Fixture::new(false);
            v2_assets::configure(&mut fixture, sharded, json);
            let manifest = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
            assert_eq!(manifest.policy, fixture.policy);
            assert_eq!(manifest.stream, 12);
            assert_eq!(
                manifest.tokenizer_format,
                if json {
                    NativeTokenizerFormat::HuggingFaceRawByteLevel
                } else {
                    NativeTokenizerFormat::NativeArchive
                }
            );
            assert_eq!(
                matches!(&manifest.checkpoint, CheckpointFiles::Sharded { .. }),
                sharded
            );
            let mut auxiliary = manifest.asset_budget().unwrap();
            let mut weights = weight_budget();
            let mut worker = manifest.load(&mut auxiliary, &mut weights).unwrap();
            assert_eq!(worker.status(), NativeEvaluationStatus::AwaitingInput);
            assert_eq!(worker.position(), 0);
            assert_eq!(worker.sampled_draws(), 0);
            assert_eq!(worker.evaluate(&assets::input(b"!")), Ok(Verdict::Deny));
            assert_eq!(worker.sampled_draws(), 2);
            assert!(weights.usage().bytes_read > 0);
        }
    }
}

#[test]
fn worker_v2_legacy_manifest_stays_native_single_without_optional_defaults() {
    let fixture = assets::Fixture::new(false);
    let manifest = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
    assert_eq!(
        manifest.tokenizer_format,
        NativeTokenizerFormat::NativeArchive
    );
    assert!(matches!(&manifest.checkpoint, CheckpointFiles::Single(_)));
    let mut worker = manifest
        .load(&mut manifest.asset_budget().unwrap(), &mut weight_budget())
        .unwrap();
    assert_eq!(worker.evaluate(&assets::input(b"?")), Ok(Verdict::Allow));
    assert!(
        Manifest::parse(
            fixture
                .manifest
                .replace("fa.native-worker/1", "fa.native-worker/2")
                .as_bytes()
        )
        .is_err()
    );
    assert!(
        Manifest::parse(
            fixture
                .manifest
                .replace(
                    "\"stream\":12",
                    "\"stream\":12,\"tokenizer_format\":\"native-archive\""
                )
                .as_bytes()
        )
        .is_err()
    );
}

#[test]
fn worker_v2_unknown_conflicting_and_missing_format_or_source_fields_refuse() {
    let mut fixture = assets::Fixture::new(false);
    v2_assets::configure(&mut fixture, true, false);
    for (from, to) in [
        (
            "\"tokenizer_format\":\"native-archive\"",
            "\"tokenizer_format\":null",
        ),
        (
            "\"tokenizer_format\":\"native-archive\"",
            "\"tokenizer_format\":\"auto\"",
        ),
        (",\"tokenizer_format\":\"native-archive\"", ""),
        ("\"kind\":\"sharded\"", "\"kind\":\"single\""),
        (
            "\"kind\":\"sharded\"",
            "\"kind\":\"sharded\",\"path\":\"/unused\"",
        ),
        (
            "\"kind\":\"sharded\"",
            "\"kind\":\"sharded\",\"kind\":\"sharded\"",
        ),
        ("\"kind\":\"sharded\"", "\"kind\":\"remote\""),
        ("\"shards\":", "\"unknown_shards\":"),
        ("fa.native-worker/2", "fa.native-worker/3"),
    ] {
        assert!(fixture.manifest.contains(from));
        assert!(
            Manifest::parse(fixture.manifest.replacen(from, to, 1).as_bytes()).is_err(),
            "{from}"
        );
    }
}

#[test]
fn worker_v2_shard_map_bounds_paths_and_duplicates_are_checked_before_loading() {
    let mut fixture = assets::Fixture::new(false);
    v2_assets::configure(&mut fixture, true, false);
    for key in ["registered-0.bin", "weights.index.json"] {
        let name = v2_assets::quote(fixture.root.join(key).to_str().unwrap());
        assert!(fixture.manifest.contains(&name));
        for bad in ["\"relative\"", "\"/bad\\u0000path\"", "null"] {
            assert!(Manifest::parse(fixture.manifest.replacen(&name, bad, 1).as_bytes()).is_err());
        }
    }
    for count in [0, MAX_WEIGHT_SHARDS, MAX_WEIGHT_SHARDS + 1] {
        let entries = (0..count)
            .map(|i| format!("\"part-{i}.safetensors\":\"/registered\""))
            .collect::<Vec<_>>()
            .join(",");
        let source =
            format!("{{\"kind\":\"sharded\",\"index\":\"/index\",\"shards\":{{{entries}}}}}");
        let value = strict_json::parse(source.as_bytes(), Limits::default()).unwrap();
        assert_eq!(
            CheckpointFiles::parse(&value).is_ok(),
            count == MAX_WEIGHT_SHARDS
        );
    }
    let source = b"{\"kind\":\"sharded\",\"index\":\"/index\",\"shards\":{\"\":\"/a\"}}";
    assert!(
        CheckpointFiles::parse(&strict_json::parse(source, Limits::default()).unwrap()).is_err()
    );
}

#[test]
fn worker_v2_tokenizer_preflight_precedes_missing_weights_and_retains_spent_budgets() {
    for sharded in [false, true] {
        let mut fixture = assets::Fixture::new(false);
        v2_assets::configure(&mut fixture, sharded, true);
        std::fs::write(fixture.root.join("tokenizer.bin"), b"{}").unwrap();
        std::fs::remove_file(fixture.root.join("weights.safetensors")).unwrap();
        if sharded {
            std::fs::remove_file(fixture.root.join("weights.index.json")).unwrap();
        }
        let manifest = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
        let mut auxiliary = manifest.asset_budget().unwrap();
        let mut weights = weight_budget();
        let error = manifest.load(&mut auxiliary, &mut weights).unwrap_err();
        assert!(error.to_string().contains("Tokenizer"), "{error}");
        assert_eq!(weights.usage().read_calls, 0);
        assert!(auxiliary.usage().read_calls > 0);
        let spent = auxiliary.usage();
        assert!(manifest.load(&mut auxiliary, &mut weights).is_err());
        assert!(auxiliary.usage().read_calls > spent.read_calls);
        assert_eq!(weights.usage().read_calls, 0);
    }
}

#[test]
fn worker_v2_only_sharded_manifests_receive_the_index_aware_asset_ceiling() {
    let mut fixture = assets::Fixture::new(false);
    v2_assets::configure(&mut fixture, true, false);
    let mut manifest = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
    manifest.asset_bytes = MAX_SHARDED_ASSET_READ_BYTES;
    assert!(manifest.asset_budget().is_ok());
    manifest.checkpoint = CheckpointFiles::Single(fixture.root.join("weights.safetensors"));
    assert!(manifest.asset_budget().is_err());
}

#[test]
fn worker_v2_unicode_formats_load_single_and_sharded_checkpoints_and_produce_real_verdicts() {
    use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::tokenizer::PreTokenization;
    for (format, expected, mode) in [
        (
            "huggingface-gpt2-unicode17",
            NativeTokenizerFormat::HuggingFaceGpt2Unicode17,
            PreTokenization::Gpt2Unicode17,
        ),
        (
            "huggingface-llama3-unicode17",
            NativeTokenizerFormat::HuggingFaceLlama3Unicode17,
            PreTokenization::Llama3Unicode17,
        ),
    ] {
        for sharded in [false, true] {
            let mut fixture = assets::Fixture::new(false);
            v2_assets::configure(&mut fixture, sharded, true);
            let tokenizer = fixture.root.join("tokenizer.bin");
            let raw = std::fs::read_to_string(&tokenizer).unwrap();
            std::fs::write(&tokenizer, unicode_json::select(&raw, mode)).unwrap();
            fixture.manifest = fixture
                .manifest
                .replace("huggingface-raw-bytelevel", format);
            let manifest = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
            assert_eq!(manifest.tokenizer_format, expected);
            for (prompt, verdict) in [("é<eos>?", Verdict::Allow), ("é<eos>!", Verdict::Deny)] {
                let mut weight_work = weight_budget();
                let mut evaluator = manifest
                    .load(&mut manifest.asset_budget().unwrap(), &mut weight_work)
                    .unwrap();
                assert_eq!(evaluator.status(), NativeEvaluationStatus::AwaitingInput);
                assert_eq!(evaluator.sampled_draws(), 0);
                assert_eq!(
                    evaluator.evaluate(&assets::input(prompt.as_bytes())),
                    Ok(verdict)
                );
                let report = evaluator.report().unwrap();
                assert_eq!(report.prompt().source(), prompt.as_bytes());
                assert_eq!(
                    report.prompt().tokens(),
                    &[195, 169, 263, u32::from(*prompt.as_bytes().last().unwrap())]
                );
                assert_eq!(report.prompt().spans(), &[0..1, 1..2, 2..7, 7..8]);
                assert_eq!(evaluator.sampled_draws(), 2);
                assert!(weight_work.usage().bytes_read > 0);
            }
        }
    }
}

#[test]
fn worker_v2_unicode_selection_never_guesses_another_pipeline_before_weight_loading() {
    use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::tokenizer::PreTokenization;
    for sharded in [false, true] {
        let mut fixture = assets::Fixture::new(false);
        v2_assets::configure(&mut fixture, sharded, true);
        let tokenizer = fixture.root.join("tokenizer.bin");
        let raw = std::fs::read_to_string(&tokenizer).unwrap();
        std::fs::write(
            &tokenizer,
            unicode_json::select(&raw, PreTokenization::Gpt2Unicode17),
        )
        .unwrap();
        let wrong = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
        let mut weights = weight_budget();
        assert!(
            wrong
                .load(&mut wrong.asset_budget().unwrap(), &mut weights)
                .is_err()
        );
        assert_eq!(weights.usage().read_calls, 0);
        fixture.manifest = fixture
            .manifest
            .replace("huggingface-raw-bytelevel", "huggingface-gpt2-unicode17");
        let correct = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
        assert!(
            correct
                .load(&mut correct.asset_budget().unwrap(), &mut weights)
                .is_ok()
        );
        let wrong = Manifest::parse(
            fixture
                .manifest
                .replace("huggingface-gpt2-unicode17", "huggingface-llama3-unicode17")
                .as_bytes(),
        )
        .unwrap();
        let mut untouched = weight_budget();
        assert!(
            wrong
                .load(&mut wrong.asset_budget().unwrap(), &mut untouched)
                .is_err()
        );
        assert_eq!(untouched.usage().read_calls, 0);
        assert!(
            Manifest::parse(
                fixture
                    .manifest
                    .replace("huggingface-gpt2-unicode17", "huggingface-gpt2-unicode18")
                    .as_bytes()
            )
            .is_err()
        );
    }
}

#[test]
fn worker_v2_llama3_bos_is_an_original_monitored_prompt_token_in_every_weight_layout() {
    for sharded in [false, true] {
        let mut fixture = assets::Fixture::new(false);
        v2_assets::configure(&mut fixture, sharded, true);
        let tokenizer = fixture.root.join("tokenizer.bin");
        let raw = std::fs::read_to_string(&tokenizer).unwrap();
        std::fs::write(
            &tokenizer,
            unicode_json::with_llama3_bos(&raw, "<eos>", 263),
        )
        .unwrap();
        fixture.manifest = fixture.manifest.replace(
            "huggingface-raw-bytelevel",
            "huggingface-llama3-unicode17-bos",
        );
        let manifest = Manifest::parse(fixture.manifest.as_bytes()).unwrap();
        assert_eq!(
            manifest.tokenizer_format,
            NativeTokenizerFormat::HuggingFaceLlama3Unicode17Bos
        );
        for (prompt, verdict) in [("é<eos>?", Verdict::Allow), ("é<eos>!", Verdict::Deny)] {
            let mut weights = weight_budget();
            let mut worker = manifest
                .load(&mut manifest.asset_budget().unwrap(), &mut weights)
                .unwrap();
            assert_eq!(worker.position(), 0);
            assert_eq!(worker.sampled_draws(), 0);
            assert_eq!(
                worker.evaluate(&assets::input(prompt.as_bytes())),
                Ok(verdict)
            );
            let report = worker.report().unwrap();
            assert_eq!(report.prompt().source(), prompt.as_bytes());
            assert_eq!(
                report.prompt().tokens(),
                &[
                    263,
                    195,
                    169,
                    263,
                    u32::from(*prompt.as_bytes().last().unwrap())
                ]
            );
            assert_eq!(report.prompt().spans(), &[0..0, 0..1, 1..2, 2..7, 7..8]);
            assert!(report.prefix_controls().is_empty());
            assert_eq!(report.generation().requested_prompt_tokens(), 5);
            assert_eq!(report.generation().reviewed_prompt_tokens(), 5);
            assert_eq!(worker.sampled_draws(), 2);
            assert!(weights.usage().bytes_read > 0);
        }
    }
}

#[test]
fn worker_v2_llama3_bos_requires_its_exact_declared_template_before_any_weight_read() {
    use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::tokenizer::PreTokenization;
    for sharded in [false, true] {
        let mut fixture = assets::Fixture::new(false);
        v2_assets::configure(&mut fixture, sharded, true);
        let tokenizer = fixture.root.join("tokenizer.bin");
        let raw = std::fs::read_to_string(&tokenizer).unwrap();
        let exact = unicode_json::with_llama3_bos(&raw, "<eos>", 263);
        let legacy = unicode_json::select(&raw, PreTokenization::Llama3Unicode17);
        std::fs::remove_file(fixture.root.join("weights.safetensors")).unwrap();
        if sharded {
            std::fs::remove_file(fixture.root.join("weights.index.json")).unwrap();
        }
        for (format, json) in [
            ("huggingface-llama3-unicode17-bos", legacy),
            ("huggingface-llama3-unicode17", exact.clone()),
            (
                "huggingface-llama3-unicode17-bos",
                exact.replace("\"ids\":[263]", "\"ids\":[262]"),
            ),
        ] {
            std::fs::write(&tokenizer, json).unwrap();
            let manifest = Manifest::parse(
                fixture
                    .manifest
                    .replace("huggingface-raw-bytelevel", format)
                    .as_bytes(),
            )
            .unwrap();
            let mut weights = weight_budget();
            let error = manifest
                .load(&mut manifest.asset_budget().unwrap(), &mut weights)
                .unwrap_err();
            assert!(error.to_string().contains("Tokenizer"), "{error}");
            assert_eq!(weights.usage().read_calls, 0);
        }
        std::fs::write(&tokenizer, exact).unwrap();
        let source = fixture.manifest.replace(
            "huggingface-raw-bytelevel",
            "huggingface-llama3-unicode17-bos",
        );
        let valid = Manifest::parse(source.as_bytes()).unwrap();
        let error = valid
            .load(&mut valid.asset_budget().unwrap(), &mut weight_budget())
            .unwrap_err();
        assert!(!error.to_string().contains("Tokenizer"), "{error}"); // exact input reaches missing weight source
        assert!(
            Manifest::parse(
                source
                    .replace(
                        "huggingface-llama3-unicode17-bos",
                        "huggingface-llama3-unicode18-bos"
                    )
                    .as_bytes()
            )
            .is_err()
        );
    }
}

#[test]
fn worker_v2_whole_piece_tokenizers_reach_original_monitored_inference_in_every_layout() {
    use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::tokenizer::{MergePolicy, PreTokenization};
    for sharded in [false, true] {
        for bos in [false, true] {
            let mut fixture = assets::Fixture::new(false);
            v2_assets::configure(&mut fixture, sharded, true);
            let tokenizer = fixture.root.join("tokenizer.bin");
            let raw = std::fs::read_to_string(&tokenizer).unwrap();
            // The original allow ID survives, but no ranked rule can form it.
            // Merely ignoring the true flag would refuse or encode other IDs.
            assert!(raw.contains("[\"allo\",\"w\"],"));
            let direct = raw
                .replace("\"ignore_merges\":false", "\"ignore_merges\":true")
                .replace("[\"allo\",\"w\"],", "");
            let selected = if bos {
                unicode_json::with_llama3_bos(&direct, "<eos>", 263)
            } else {
                unicode_json::select(&direct, PreTokenization::Llama3Unicode17)
            };
            std::fs::write(&tokenizer, selected).unwrap();
            let (format, variant) = if bos {
                (
                    "huggingface-llama3-unicode17-bos-whole-piece",
                    NativeTokenizerFormat::HuggingFaceLlama3Unicode17BosWholePiece,
                )
            } else {
                (
                    "huggingface-llama3-unicode17-whole-piece",
                    NativeTokenizerFormat::HuggingFaceLlama3Unicode17WholePiece,
                )
            };
            let source = fixture
                .manifest
                .replace("huggingface-raw-bytelevel", format);
            let manifest = Manifest::parse(source.as_bytes()).unwrap();
            assert_eq!(manifest.tokenizer_format, variant);
            let mut weights = weight_budget();
            let mut worker = manifest
                .load(&mut manifest.asset_budget().unwrap(), &mut weights)
                .unwrap();
            assert_eq!(worker.position(), 0);
            assert_eq!(worker.sampled_draws(), 0);
            assert_eq!(
                worker.evaluate(&assets::input(b"allow<eos>?")),
                Ok(Verdict::Allow)
            );
            let report = worker.report().unwrap();
            let ids: &[u32] = if bos {
                &[263, 259, 263, 63]
            } else {
                &[259, 263, 63]
            };
            let spans = if bos {
                vec![0..0, 0..5, 5..10, 10..11]
            } else {
                vec![0..5, 5..10, 10..11]
            };
            assert_eq!(report.prompt().tokens(), ids);
            assert_eq!(report.prompt().spans(), spans);
            assert_eq!(report.prompt().source(), b"allow<eos>?");
            assert_eq!(
                report.prompt().tokenizer().merge_policy(),
                MergePolicy::WholePieceFirst
            );
            assert_eq!(report.generation().reviewed_prompt_tokens(), ids.len());
            assert_eq!(worker.sampled_draws(), 2);
            assert!(weights.usage().bytes_read > 0);
            // Removing the explicit policy selection refuses before weight I/O.
            let wrong = Manifest::parse(source.replace("-whole-piece", "").as_bytes()).unwrap();
            let mut untouched = weight_budget();
            let error = wrong
                .load(&mut wrong.asset_budget().unwrap(), &mut untouched)
                .unwrap_err();
            assert!(error.to_string().contains("Tokenizer"), "{error}");
            assert_eq!(untouched.usage().read_calls, 0);
        }
    }
}
