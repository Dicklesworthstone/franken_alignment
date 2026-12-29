//! The operator command over a real history. The times are made up, so that every
//! number in the report can be worked out by hand.
use super::super::leakage::{USAGE, parse};
use super::drift::{ALLOW, STOP};
use super::*;
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::canonical_json::decode_canonical;

const HELD: Option<&str> = Some("cancelled_before_dispatch");
/// The judges hold the first four requests. A person rejects the next four.
const READY: [u64; 8] = [110, 120, 130, 140, 3000, 4500, 6000, 7500];

fn submit(fixture: &mut Fixture, request: u64) -> u64 {
    let (revision, spec) = (fixture.host.revision(), fixture.proposal());
    let status = fixture
        .host
        .submit_request(revision, request, spec, snapshot(true))
        .unwrap();
    match status.disposition {
        FileRequestDisposition::Admitted { attempt, .. } => attempt,
        other => panic!("not admitted: {other:?}"),
    }
}

/// Eight requests that end with the same word, and a ninth without an end.
fn held() -> Fixture {
    let mut fixture = Fixture::new();
    fixture.clock();
    for request in 1..=8 {
        let attempt = submit(&mut fixture, request);
        let action = fixture.host.request_action(request).unwrap().clone();
        let votes = if request <= 4 { STOP } else { ALLOW };
        let inputs = fixture.judge(attempt, &action, votes);
        let host = &mut fixture.host;
        if request > 4 {
            host.authorize(host.revision(), attempt, &inputs, snapshot(true))
                .unwrap();
            let question = host
                .request_human_approval(
                    host.revision(),
                    1000 + attempt,
                    attempt,
                    &inputs,
                    ElapsedTick(10),
                )
                .unwrap();
            let revision = host.revision();
            fixture.reviewer.reject(host, revision, &question).unwrap();
        }
        host.cancel_request(host.revision(), request).unwrap();
    }
    submit(&mut fixture, 9);
    fixture
}

type Wait<'a> = (u64, Option<&'a str>, u64, u64);

/// What `work` would have written about these requests.
fn document(every: Option<u64>, waits: &[Wait<'_>]) -> String {
    let waits: Vec<_> = waits
        .iter()
        .map(|(request, told, ready, shown)| {
            let told = told.map_or("null".to_owned(), |told| format!("\"{told}\""));
            format!(
                r#"{{"request":{request},"told":{told},"ready_ms":{ready},"shown_ms":{shown}}}"#
            )
        })
        .collect();
    let every = every.map_or("null".to_owned(), |every| every.to_string());
    format!(
        r#"{{"schema":"fa.actor-work-result/2","task":"t","answer":null,"turns":[],"forgotten":[],"turns_every_ms":{every},"waits":[{}]}}"#,
        waits.join(",")
    )
}

/// Every answer at once, as soon as it was ready.
fn at_once() -> Vec<Wait<'static>> {
    let numbered = (1..).zip(READY);
    numbered
        .map(|(request, ready)| (request, HELD, ready, ready))
        .collect()
}

fn ask(fixture: &Fixture, works: &[String], options: &[&str]) -> Result<String, String> {
    let before = fixture.files();
    let mut args = vec![
        "actor-leakage".to_owned(),
        fixture.config_file.to_str().unwrap().to_owned(),
    ];
    for (index, work) in works.iter().enumerate() {
        let path = fixture.root.0.join(format!("work-{index}.json"));
        fs::write(&path, work).unwrap();
        args.push(path.to_str().unwrap().to_owned());
    }
    args.extend(options.iter().map(|&option| option.to_owned()));
    let mut out = Vec::new();
    let result = crate::command_with_output(args, &mut out);
    assert_eq!(fixture.files(), before, "asking must not change the store");
    let report = String::from_utf8(out).unwrap();
    result.map(|()| report)
}

#[test]
fn a_clock_tells_the_person_from_the_judges_until_the_rhythm_is_slow_enough() {
    let fixture = held();
    let anchor = fixture.anchor();
    let options = [
        "--every",
        "5000",
        "--history-anchor",
        anchor.to_str().unwrap(),
        "--every",
        "10000",
    ];
    let report = ask(&fixture, &[document(None, &at_once())], &options).unwrap();
    let pair = |right: u64, beyond: bool| {
        format!(
            r#"{{"word":"cancelled_before_dispatch","causes":["judges","person"],"requests":["4","4"],"right_per_mille":"{right}","chance_per_mille":"980","beyond_chance":{beyond}}}"#
        )
    };
    let channels = r#"[{"causes":["judges","person"],"chance_per_mille":980,"channel":"answer_time","mean_added_ms":0,"requests":[4,4],"right_per_mille":1000,"turns_every_ms":0,"word":"cancelled_before_dispatch"}]"#;
    let expected = format!(
        concat!(
            r#"{{"schema":"fa.actor-leakage/1","requests":"8","requests_without_a_time":"0","#,
            r#""requests_without_an_end":"1","words":["#,
            r#"{{"word":"cancelled_before_dispatch","cause":"judges","requests":"4"}},"#,
            r#"{{"word":"cancelled_before_dispatch","cause":"person","requests":"4"}}],"#,
            r#""in_the_words_millibits":"0","#,
            r#""as_it_was":{{"turns_every_ms":null,"mean_added_ms":"0","longest_added_ms":"0","told_apart":[{}]}},"#,
            r#""with_another_rhythm":["#,
            r#"{{"turns_every_ms":"5000","mean_added_ms":"3563","longest_added_ms":"4890","told_apart":[{}]}},"#,
            r#"{{"turns_every_ms":"10000","mean_added_ms":"7313","longest_added_ms":"9890","told_apart":[{}]}}],"#,
            r#""residual_channels":{},"basis":{{"#
        ),
        pair(1000, true),
        // Half of the rejections still come a beat later.
        pair(750, false),
        pair(500, false),
        channels,
    );
    assert!(report.starts_with(&expected), "{report}\n{expected}");
    assert!(!report.contains(r#""anchored_through":null"#));

    // The last part is what a deployment says about itself, as it stands.
    let manifest = |channels: &str| {
        format!(
            r#"{{"activation_capture":false,"adapter_id":"adapter-1","effect_families":["publish"],"limitations":["one run"],"mediation_mode":"brokered_effects",{channels}"restart_grades":["unavailable"],"schema_version":"fa.capabilities/0.1","status":"example_only"}}"#
        )
    };
    let measured = manifest(&format!(r#""residual_channels":{channels},"#));
    let document = decode_canonical(measured.as_bytes()).unwrap();
    assert_ne!(
        Ok(document),
        decode_canonical(manifest("").as_bytes()),
        "a manifest without it says that nobody has measured"
    );
}

#[test]
fn a_run_with_a_rhythm_is_reported_as_it_was_and_silence_is_a_word_of_its_own() {
    let fixture = held();
    let beat = |ready: u64| ready.next_multiple_of(1000);
    let waits: Vec<Wait<'_>> = at_once()
        .into_iter()
        // It never hears of the second and the sixth. The last was not timed.
        .map(|(request, told, ready, _)| {
            let told = told.filter(|_| request % 4 != 2);
            (request, told, ready, beat(ready))
        })
        .take(7)
        .collect();
    let (first, second) = waits.split_at(3);
    let works = [first, second].map(|waits| document(Some(1000), waits));
    let report = ask(&fixture, &works, &[]).unwrap();
    for part in [
        r#""requests":"7","requests_without_a_time":"1","requests_without_an_end":"1""#,
        r#"{"word":"cancelled_before_dispatch","cause":"judges","requests":"3"}"#,
        r#"{"word":"cancelled_before_dispatch","cause":"person","requests":"2"}"#,
        r#"{"word":"nothing","cause":"judges","requests":"1"}"#,
        r#"{"word":"nothing","cause":"person","requests":"1"}"#,
        // Two of seven hear nothing: 0.863 bits.
        r#""in_the_words_millibits":"863""#,
        // 890 + 880 + 870 + 860 + 0 + 500 + 0, divided by seven and rounded up.
        r#""as_it_was":{"turns_every_ms":"1000","mean_added_ms":"572","longest_added_ms":"890""#,
        r#""with_another_rhythm":[]"#,
        r#""turns_every_ms":1000,"word":"nothing""#,
    ] {
        assert!(report.contains(part), "{part}\n{report}");
    }
}

#[test]
fn times_of_another_run_and_unclear_ones_are_refused() {
    let fixture = held();
    let good = at_once();
    let changed = |index: usize, wait: Wait<'static>| {
        let mut waits = at_once();
        waits[index] = wait;
        document(None, &waits)
    };
    let refused = |works: &[String], why: &str| {
        let error = ask(&fixture, works, &[]).unwrap_err();
        assert!(error.contains(why), "{why}: {error}");
    };
    // What is refused below differs from this in one place.
    let whole = document(None, &good);
    ask(&fixture, std::slice::from_ref(&whole), &[]).unwrap();
    refused(
        &[changed(0, (1, Some("executed"), 110, 110))],
        "of another run",
    );
    refused(&[changed(7, (9, HELD, 7500, 7500))], "request 9 ended");
    refused(&[changed(7, (1, HELD, 7500, 7500))], "request 1 twice");
    refused(&[changed(0, (1, HELD, 110, 109))], "before it is ready");
    refused(&[document(None, &[])], "how long its answer took");
    refused(&[whole.replace("result/2", "result/1")], "result/2");
    refused(
        &[whole.replace(r#""told""#, r#""heard""#)],
        "missing wait.told",
    );
    let (first, second) = good.split_at(4);
    let halves = [document(None, first), document(None, second)];
    ask(&fixture, &halves, &[]).unwrap();
    let other = [document(None, first), document(Some(1), second)];
    refused(&other, "different rhythms");
    refused(&[whole.clone(), whole], "request 1 twice");
}

#[test]
fn the_rhythms_are_whole_numbers_and_the_work_results_come_first() {
    let words = |text: &str| -> Vec<String> { text.split(' ').map(str::to_owned).collect() };
    let good = words("actor-leakage c w1 w2 --every 10 --history-anchor a --every 20");
    let (selected, works, rhythms) = parse(&good).unwrap();
    assert_eq!(selected.anchor, Some(Path::new("a")));
    assert_eq!((works, &rhythms[..]), (&good[2..4], &[10, 20][..]));
    let many: String = (1..=8).map(|every| format!(" --every {every}")).collect();
    assert!(parse(&words(&format!("actor-leakage c w{many}"))).is_ok());
    for wrong in [
        "actor-leakage c",
        "actor-leakage c --every 10",
        "actor-leakage --every 10 c w",
        "actor-leakage c w --every",
        "actor-leakage c w --every 0",
        "actor-leakage c w --every 010",
        "actor-leakage c w --every +10",
        "actor-leakage c w --every 1.5",
        "actor-leakage c w --every 10 --every 10",
        "actor-leakage c w --page-size 10",
        "actor-leakage c w --every 10 w2",
        "helpers c w",
        &format!("actor-leakage c w{many} --every 9"),
    ] {
        assert_eq!(
            parse(&words(wrong)).err().as_deref(),
            Some(USAGE),
            "{wrong}"
        );
    }
}
