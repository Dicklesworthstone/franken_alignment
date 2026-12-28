//! `fa doctor`: run the layer checks inside this program and report every layer.
//!
//! The checks play made-up cases through the rules that this build enforces: one that a
//! rule must allow, and a near-identical one that it must refuse. They show whether those
//! rules still hold here and now. No running service is asked and no file is read.
use fa_reference::observation_algebra::{Knowledge, UnknownReason};
use fa_reference::situation_rehearsal::{
    LayerId, ReferenceLayerSuite, fa_doctor_layers, initial_l0_to_l4_conformance_suites,
};
use std::io::Write;

pub(crate) fn command(words: &[String], output: &mut impl Write) -> Result<(), String> {
    if !words.is_empty() {
        return Err(
            "fa doctor takes nothing else: it checks this program on this machine, and no service answers it"
                .into(),
        );
    }
    report(&initial_l0_to_l4_conformance_suites(), output)
}

/// Print every layer, then refuse if a check of any layer failed.
fn report(suites: &[ReferenceLayerSuite], output: &mut impl Write) -> Result<(), String> {
    let mut layers = Vec::new();
    let mut broken = None;
    for (layer, result) in fa_doctor_layers(suites) {
        let suite = suites.iter().find(|suite| suite.layer == layer);
        let found = match result {
            Knowledge::Known { value, .. } => {
                format!("\"state\":\"known\",\"passed\":{}", value.passed_checks)
            }
            Knowledge::Unknown {
                reason: UnknownReason::LowerLayerUnverified,
            } => "\"state\":\"unknown\",\"reason\":\"lower_layer_unverified\"".to_owned(),
            _ if suite.is_none() => {
                "\"state\":\"unknown\",\"reason\":\"no_checks_exist\"".to_owned()
            }
            _ => {
                broken = Some(layer);
                let failed = suite.map(ReferenceLayerSuite::failures).unwrap_or_default();
                format!(
                    "\"state\":\"unknown\",\"reason\":\"checks_failed\",\"failed\":[{}]",
                    failed
                        .iter()
                        .map(|name| format!("\"{name}\""))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            }
        };
        layers.push(format!("{{\"layer\":\"{}\",{found}}}", title(layer)));
    }
    writeln!(
        output,
        "{{\"schema\":\"fa.layer-report/1\",\n\"checked\":\"the rules of this program, with made-up cases\",\n\"not_checked\":\"any running service, its files and its accounts\",\n\"layers\":[\n{}\n]}}",
        layers.join(",\n")
    )
    .and_then(|()| output.flush())
    .map_err(|error| format!("cannot report: {error}"))?;
    match broken {
        None => Ok(()),
        Some(layer) => Err(format!(
            "the checks of {} did not pass; rely on nothing that this program decides there or in a layer above",
            title(layer)
        )),
    }
}

fn title(layer: LayerId) -> String {
    format!("L{} {}", layer as u8, layer.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::situation_rehearsal::LayerCheck;
    use fa_reference::strict_json::{self, Json, Limits};

    fn layers(printed: &[u8]) -> Vec<Json> {
        let report = strict_json::parse(printed, Limits::default()).unwrap();
        assert_eq!(
            report.get("schema").and_then(Json::as_str),
            Some("fa.layer-report/1")
        );
        report.get("layers").unwrap().as_array().unwrap().to_vec()
    }

    fn text<'a>(layer: &'a Json, field: &str) -> Option<&'a str> {
        layer.get(field).and_then(Json::as_str)
    }

    fn run(line: &[&str]) -> (Result<(), String>, Vec<u8>) {
        let args = line.iter().map(|word| (*word).to_owned()).collect();
        let mut output = Vec::new();
        let result = crate::command_with_output(args, &mut output);
        (result, output)
    }

    #[test]
    fn the_command_runs_every_check_and_names_the_layers_that_have_none() {
        let (result, printed) = run(&["fa", "doctor"]);
        result.unwrap();
        let layers = layers(&printed);
        assert_eq!(layers.len(), LayerId::ALL.len());
        for (index, suite) in initial_l0_to_l4_conformance_suites().iter().enumerate() {
            assert_eq!(text(&layers[index], "state"), Some("known"));
            assert_eq!(
                layers[index].get("passed").and_then(Json::as_u64),
                Some(suite.checks.len() as u64)
            );
        }
        // Nothing checks L5 yet, so neither it nor anything above it may look verified.
        for (index, reason) in [
            (5, "no_checks_exist"),
            (6, "lower_layer_unverified"),
            (7, "lower_layer_unverified"),
            (8, "lower_layer_unverified"),
        ] {
            assert_eq!(text(&layers[index], "state"), Some("unknown"));
            assert_eq!(text(&layers[index], "reason"), Some(reason));
            assert!(layers[index].get("passed").is_none());
        }
        assert_eq!(text(&layers[5], "layer"), Some("L5 effect"));
    }

    #[test]
    fn a_broken_rule_is_named_and_nothing_above_it_counts() {
        let refuses: fn() -> Option<bool> = || Some(false);
        let cannot_be_set_up: fn() -> Option<bool> = || None;
        let panics: fn() -> Option<bool> = || panic!("this check panics on purpose");
        for run in [refuses, cannot_be_set_up, panics] {
            for broken in 0..5 {
                let mut suites = initial_l0_to_l4_conformance_suites();
                suites[broken].checks[1] = LayerCheck {
                    name: "broken on purpose",
                    run,
                };
                let mut printed = Vec::new();
                let error = report(&suites, &mut printed).unwrap_err();
                assert!(error.contains(&title(suites[broken].layer)), "{error}");
                let layers = layers(&printed);
                for (index, layer) in layers.iter().enumerate() {
                    let expected = match index.cmp(&broken) {
                        std::cmp::Ordering::Less => None,
                        std::cmp::Ordering::Equal => Some("checks_failed"),
                        std::cmp::Ordering::Greater => Some("lower_layer_unverified"),
                    };
                    assert_eq!(text(layer, "reason"), expected, "L{index}");
                }
                let named = layers[broken].get("failed").unwrap().as_array().unwrap();
                assert_eq!(named.len(), 1);
                assert_eq!(named[0].as_str(), Some("broken on purpose"));
            }
        }
    }

    #[test]
    fn a_suite_without_checks_is_not_a_passed_one() {
        let mut suites = initial_l0_to_l4_conformance_suites();
        suites[2].checks.clear();
        let mut printed = Vec::new();
        assert!(report(&suites, &mut printed).is_err());
        assert_eq!(text(&layers(&printed)[2], "reason"), Some("checks_failed"));
    }

    #[test]
    fn it_never_looks_as_if_a_service_had_answered() {
        for line in [
            &["fa", "doctor", "fa://1/run/3@2"][..],
            &["fa", "doctor", "--as-operator", "/missing/profile.json"],
        ] {
            let (result, printed) = run(line);
            assert!(result.unwrap_err().contains("no service answers it"));
            assert!(printed.is_empty());
        }
    }
}
