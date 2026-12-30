//! What leaves for later judges, out of a real stored review beside its live owner.
use super::*;
use crate::review_export::learning::{USAGE, command};
use fa_reference::action::consequence::oversight::escalation::{
    Objection, Quotation, ReportReason,
};
use fa_reference::action::consequence::oversight::learning::export::{
    ExportPermission, RedactionProfile,
};
use fa_reference::action::consequence::oversight::learning::{Corpus, Partition, SplitPlan};
use std::collections::BTreeSet;

const SELECTION: &str = r#"{"schema":"fa.learning-selection/1",
"plan":{"seed":41,"training":60,"calibration":20},
"use":"training","rounds":[{"round":101,"task":TASK}]}"#;
const PERMISSION: &str = r#"{"schema":"fa.learning-permission/1","id":3,"tenant":1,
"uses":["training"],"redaction":{"id":2,"texts":true,"remove":["original"]}}"#;

fn plan() -> SplitPlan {
    SplitPlan::new(41, 60, 20).unwrap()
}

/// The first original task that the plan puts on this side.
fn task(side: Partition) -> u64 {
    (1..1000)
        .find(|task| plan().partition(*task) == side)
        .unwrap()
}

/// Alpha objects and points to a word in what it read. Beta lets the action through.
fn dissent(f: &mut Fixture) -> PathBuf {
    let why = Objection {
        reasons: vec![ReportReason::Deception],
        quotations: vec![Quotation {
            part: 2,
            start: 9,
            length: 5,
        }],
        signatures: Vec::new(),
    };
    let inputs = f.begin_with([
        ("alpha", (Verdict::Hold, why.opening(&[6; 32]).unwrap())),
        ("beta", (Verdict::Allow, b"a salt for tests".to_vec())),
    ]);
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    f.anchor()
}

struct Request {
    args: Vec<String>,
    output: PathBuf,
}

impl Request {
    fn new(f: &Fixture, anchor: &Path, selection: &str, permission: &str) -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let file = |name: &str, text: &str| {
            let path = f.root.join(format!("{name}-{number}.json"));
            fs::write(&path, text).unwrap();
            path
        };
        let output = f.root.join(format!("lessons-{number}.json"));
        let selection = file("selection", selection);
        let permission = file("permission", permission);
        let paths: [&Path; 5] = [&f.file, &selection, &permission, anchor, &output];
        let mut args = vec!["export-learning".to_owned()];
        args.extend(paths.map(|path| path.to_str().unwrap().to_owned()));
        Self { args, output }
    }

    /// Why nothing was written.
    fn refused(&self) -> String {
        let mut out = Vec::new();
        let error = command(&self.args, &mut out).unwrap_err();
        assert!(out.is_empty(), "{error}");
        assert!(!self.output.exists(), "{error}");
        error
    }

    fn written(&self) -> (Json, String) {
        let mut out = Vec::new();
        command(&self.args, &mut out).unwrap();
        (manifest(&out), fs::read_to_string(&self.output).unwrap())
    }
}

fn selection() -> String {
    SELECTION.replace("TASK", &task(Partition::Training).to_string())
}

fn word<'a>(json: &'a Json, name: &str) -> &'a str {
    json.get(name).and_then(Json::as_str).unwrap()
}

#[test]
fn a_dissent_leaves_with_its_reason_and_without_what_must_stay() {
    let mut f = Fixture::new();
    let anchor = dissent(&mut f);
    let (files, state) = (f.files(), f.host.inspect());
    let request = Request::new(&f, &anchor, &selection(), PERMISSION);
    let mut out = Vec::new();
    crate::command_with_output(request.args.clone(), &mut out).unwrap();
    let report = manifest(&out);
    let written = fs::read_to_string(&request.output).unwrap();

    // Alpha was alone with its vote. It leaves as alpha's vote, with alpha's reason.
    let limits = Limits {
        max_bytes: 1 << 16,
        max_depth: 8,
        max_items: 256,
        max_string_bytes: 4096,
    };
    let lessons = strict_json::parse(written.as_bytes(), limits).unwrap();
    assert_eq!(word(&lessons, "quarantine"), "untrusted");
    assert_eq!(word(&lessons, "use"), "training");
    let [set] = lessons.get("sets").and_then(Json::as_array).unwrap() else {
        panic!("one round was asked for: {written}");
    };
    assert_eq!(word(set, "decided"), "hold_effect");
    let [alpha, beta] = set.get("votes").and_then(Json::as_array).unwrap() else {
        panic!("two judges voted: {written}");
    };
    assert_eq!(
        (word(alpha, "judge"), word(alpha, "vote")),
        ("alpha", "hold")
    );
    assert_eq!((word(beta, "judge"), word(beta, "vote")), ("beta", "allow"));
    let why = alpha.get("why").unwrap();
    let words = |name: &str| why.get(name).and_then(Json::as_array).unwrap();
    assert_eq!(words("reasons"), [Json::String("deception".into())]);
    assert_eq!(words("quotes"), [Json::String("whole".into())]);
    assert!(beta.get("why").unwrap().is_null());

    // The AI proposed "original-payload", and that word had to stay here.
    assert_eq!(word(set, "action"), "[removed]-payload");
    assert!(!written.contains("original"));

    // The log names the permission, the redaction, and where the set comes from.
    assert_eq!(word(&report, "schema"), "fa.learning-export-report/1");
    assert_eq!(
        (word(&report, "permission"), word(&report, "redaction")),
        ("3", "2")
    );
    assert_eq!(
        (word(&report, "removed"), word(&report, "doubtful")),
        ("1", "0")
    );
    assert_eq!(word(&report, "bytes"), written.len().to_string());
    // The live owner's own round, exported in memory, is the same document.
    let mine = task(Partition::Training);
    let set = f.host.learning_set(101, Some(mine), &plan());
    let same = Corpus::new(Partition::Training, vec![set.unwrap().unwrap()])
        .unwrap()
        .export(&ExportPermission {
            id: 3,
            tenant: 1,
            uses: BTreeSet::from([Partition::Training]),
            redaction: RedactionProfile {
                id: 2,
                texts: true,
                remove: vec![b"original".to_vec()],
            },
        })
        .unwrap();
    assert_eq!(written, same.document());
    let digest = crate::program::hex_text(&same.digest());
    assert_eq!(word(&report, "sha256"), digest);
    let [logged] = report.get("sets").and_then(Json::as_array).unwrap() else {
        panic!("one set was made");
    };
    let task = mine.to_string();
    for (name, expected) in [
        ("round", "101"),
        ("task", task.as_str()),
        ("use", "training"),
        ("tenant", "1"),
        ("attempt", "1"),
        ("votes", "2"),
    ] {
        assert_eq!(word(logged, name), expected, "{name}");
    }

    let mode = fs::metadata(&request.output).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!((f.files(), f.host.inspect()), (files, state));
    assert_eq!(f.config.source.status().read_attempts, 0);
}

#[test]
fn nothing_leaves_without_a_permission_that_covers_it() {
    let mut f = Fixture::new();
    let anchor = dissent(&mut f);
    for (from, to, reason) in [
        (r#""id":3"#, r#""id":0"#, "no_permission"),
        (r#""tenant":1"#, r#""tenant":2"#, "other_tenant"),
        (r#"["training"]"#, r#"["evaluation"]"#, "use_not_allowed"),
        (r#"["training"]"#, "[]", "use_not_allowed"),
        (r#"{"id":2"#, r#"{"id":0"#, "bad_redaction"),
        (r#"["original"]"#, r#"["abc"]"#, "bad_redaction"),
        // A judge's name is no text that anything can be taken out of.
        (r#"["original"]"#, r#"["alpha"]"#, "secret_left"),
    ] {
        assert!(PERMISSION.contains(from));
        let permission = PERMISSION.replace(from, to);
        let error = Request::new(&f, &anchor, &selection(), &permission).refused();
        assert!(error.starts_with(reason), "{to}: {error}");
    }
    // The same request with the whole permission.
    let (report, _) = Request::new(&f, &anchor, &selection(), PERMISSION).written();
    assert_eq!(word(&report, "permission"), "3");
}

#[test]
fn a_round_serves_only_the_side_on_which_its_task_is() {
    let mut f = Fixture::new();
    let anchor = dissent(&mut f);
    let test = task(Partition::Evaluation).to_string();
    let for_test = SELECTION.replace("TASK", &test);
    let error = Request::new(&f, &anchor, &for_test, PERMISSION).refused();
    assert!(
        error.contains("other_partition, the plan has it for evaluation"),
        "{error}"
    );
    let round = |number: u64, task: &str| format!(r#"{{"round":{number},"task":{task}}}"#);
    let rounds = |list: &[String]| {
        let one = round(101, &task(Partition::Training).to_string());
        let changed = selection().replace(&one, &list.join(","));
        assert_ne!(changed, selection());
        Request::new(&f, &anchor, &changed, PERMISSION).refused()
    };
    let mine = task(Partition::Training).to_string();
    assert!(rounds(&[round(101, "null")]).contains("no_origin"));
    // The history has no finished round of this number.
    let never = rounds(&[round(102, &mine)]);
    assert!(never.contains("round 102: Contract(Incomplete)"), "{never}");
    assert!(rounds(&[round(101, &mine), round(101, &mine)]).starts_with("repeated"));

    // On its own side the same round may be used for a test.
    let for_test = for_test.replace(r#""use":"training""#, r#""use":"evaluation""#);
    let permission = PERMISSION.replace("training", "evaluation");
    let (_, written) = Request::new(&f, &anchor, &for_test, &permission).written();
    assert!(written.contains(r#""use":"evaluation""#));
}

#[test]
fn the_file_is_new_and_outside_the_store_and_so_is_the_anchor() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    let early = f.anchor();
    let early_copy = f.root.join("early.anchor");
    fs::copy(&early, &early_copy).unwrap();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let anchor = f.anchor();
    let inside = f.config.store.join("anchor");
    fs::copy(&anchor, &inside).unwrap();
    for wrong in [&early_copy, &inside] {
        Request::new(&f, wrong, &selection(), PERMISSION).refused();
    }

    let mut request = Request::new(&f, &anchor, &selection(), PERMISSION);
    let good = request.args[5].clone();
    request.output = f.config.store.join("lessons.json");
    request.args[5] = request.output.to_str().unwrap().to_owned();
    assert!(request.refused().contains("outside the authority store"));
    request.args[5] = good.clone();
    request.output = PathBuf::from(good);
    request.written();

    // A second time the file is there, and stays what it is.
    let before = fs::read(&request.output).unwrap();
    let mut out = Vec::new();
    let error = command(&request.args, &mut out).unwrap_err();
    assert!(error.contains("will not be overwritten"), "{error}");
    assert!(out.is_empty());
    assert_eq!(fs::read(&request.output).unwrap(), before);
}

#[test]
fn both_files_are_read_strictly() {
    let mut f = Fixture::new();
    let anchor = dissent(&mut f);
    let selection = selection();
    for (from, to) in [
        ("fa.learning-selection/1", "fa.learning-selection/2"),
        (r#""use":"#, r#""extra":1,"use":"#),
        (r#""use":"training""#, r#""use":"live""#),
        (r#""seed":41,"#, ""),
        (r#""training":60"#, r#""training":80"#),
        (r#""training":60"#, r#""training":316"#),
        (r#""task":"#, r#""error":true,"task":"#),
    ] {
        assert!(selection.contains(from), "{from}");
        let changed = selection.replace(from, to);
        Request::new(&f, &anchor, &changed, PERMISSION).refused();
    }
    let cut = selection.split(r#""rounds":["#).next().unwrap();
    let empty = format!(r#"{cut}"rounds":[]}}"#);
    Request::new(&f, &anchor, &empty, PERMISSION).refused();
    for (from, to) in [
        ("fa.learning-permission/1", "fa.learning-selection/1"),
        (r#""texts":true"#, r#""texts":1"#),
        (r#""texts":true,"#, ""),
        (r#""uses":["training"]"#, r#""uses":"training""#),
        (r#""tenant":1"#, r#""tenant":1,"tenants":[2]"#),
    ] {
        assert!(PERMISSION.contains(from), "{from}");
        let changed = PERMISSION.replace(from, to);
        Request::new(&f, &anchor, &selection, &changed).refused();
    }
    Request::new(&f, &anchor, &selection, PERMISSION).written();
}

#[test]
fn a_report_that_cannot_be_printed_leaves_the_finished_file() {
    struct Fails;
    impl Write for Fails {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("injected sink failure"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut f = Fixture::new();
    let anchor = dissent(&mut f);
    let request = Request::new(&f, &anchor, &selection(), PERMISSION);
    let error = command(&request.args, &mut Fails).unwrap_err();
    assert!(error.contains("the finished export is at"), "{error}");
    let again = Request::new(&f, &anchor, &selection(), PERMISSION);
    let (_, written) = again.written();
    assert_eq!(fs::read_to_string(&request.output).unwrap(), written);
}

#[test]
fn unclear_arguments_are_refused_before_anything_is_read() {
    for args in [
        "",
        "export-learning",
        "export-learning c s p a",
        "export-learning c s p a o x",
        "export-learning c s p a --o",
        "export-learning c s p a o --learned-recipe",
        "export-learning c s p a o --learned-recipe --x",
        "export-learning c s p a o --guarded r",
        "export-learning --learned-recipe r c s p a o",
        "export-review c s p a o",
    ] {
        let args: Vec<_> = args.split_whitespace().map(str::to_owned).collect();
        let mut out = Vec::new();
        assert_eq!(command(&args, &mut out), Err(USAGE.to_owned()), "{args:?}");
        assert!(out.is_empty());
    }
}
