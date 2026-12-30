//! Real programs, a real folder and the reader that the service uses.
//! `tests::what_the_observer_sees_decides_whether_a_request_goes_out` has a whole run.
use super::*;
use fa_reference::action::consequence::oversight::evidence_source::EvidenceError;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

const TEMPLATE: &[u8] = include_bytes!("../../../fixtures/supervised_publication.json");
const MINUTE: Duration = Duration::from_secs(60);
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Place(PathBuf);

impl Place {
    fn new() -> Self {
        let place = Self(crate::test_directory::create(format!(
            "fa-observe-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        )));
        place.world("ok", "all quiet");
        place
    }

    /// What `cat world` will say: one value for the rules, one line for each judge.
    fn world(&self, value: &str, line: &str) {
        let text = format!(
            r#"{{"schema":"fa.observation/1","complete":true,"values":{{"7":"{value}"}},"contexts":{{"alpha":"{line}","beta":"{line}"}}}}"#
        );
        fs::write(self.0.join("world"), text).unwrap();
    }

    fn file(&self) -> PathBuf {
        self.0.join("evidence/delivery.bin")
    }

    fn config(&self, file: PathBuf, silence: Option<Duration>) -> Config {
        let mut config = Config::decode(TEMPLATE).unwrap();
        config.store = self.0.join("store");
        let scope = config.profile.delivery.scope;
        config.source = FileEvidenceSource::new(file, 51, scope, 1_048_576).unwrap();
        if let Some(longest) = silence {
            config.source = config.source.with_max_silence(longest).unwrap();
        }
        config
    }

    /// The observer's profile, with one of its fields replaced.
    fn document(&self, script: &str, field: &str, value: &str) -> String {
        let mut fields = BTreeMap::from([
            ("schema", r#""fa.observer/1""#.to_owned()),
            (
                "program",
                format!(
                    r#"{{"executable":"/bin/sh","directory":"{}","arguments":["-c",{}],"environment":{{"PATH":"/usr/bin:/bin"}}}}"#,
                    self.0.display(),
                    crate::program::quote(script)
                ),
            ),
            ("semantic_epoch", "1".into()),
            ("minimum_generation", "1".into()),
            ("every_ms", "1".into()),
            ("program_ms", "20000".into()),
            ("output_bytes", "65536".into()),
            ("lifetime_ms", "60000".into()),
        ]);
        if !field.is_empty() {
            fields.insert(field, value.into());
        }
        let fields: Vec<_> = fields
            .iter()
            .map(|(name, value)| format!("\"{name}\":{value}"))
            .collect();
        format!("{{{}}}", fields.join(","))
    }

    fn profile(&self, script: &str) -> Profile {
        Profile::decode(self.document(script, "", "").as_bytes()).unwrap()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// As if nobody had written the file for an hour.
fn grow_old(file: &Path) {
    let hour_ago = SystemTime::now() - 60 * MINUTE;
    let file = fs::File::options().write(true).open(file).unwrap();
    file.set_modified(hour_ago).unwrap();
}

#[test]
fn a_change_is_a_new_version_and_no_change_is_a_sign_of_life() {
    let place = Place::new();
    let mut service = place.config(place.file(), Some(MINUTE)).source;
    let config = place.config(place.file(), Some(MINUTE));
    let profile = place.profile("cat world");
    let mut observer = Observer::open(&config, &profile).unwrap();
    assert_eq!(observer.look(), Ok(Seen::Version(1)));
    let first = service.read().unwrap();
    assert_eq!(first.snapshot().values[&7], b"ok");
    assert!(first.snapshot().complete);
    assert_eq!(first.contexts()["beta"], b"all quiet");

    grow_old(&place.file());
    assert_eq!(service.read(), Err(EvidenceError::Silent));
    assert_eq!(observer.look(), Ok(Seen::Version(1)));
    assert_eq!(service.read().unwrap(), first);

    place.world("ok", "somebody opened a connection");
    assert_eq!(observer.look(), Ok(Seen::Version(2)));
    let second = service.read().unwrap();
    assert_eq!(second.identity().generation, 2);
    assert_eq!(second.contexts()["alpha"], b"somebody opened a connection");

    // Another process goes on with the same version, but not beside the first one.
    assert!(Observer::open(&config, &profile).is_err());
    drop(observer);
    let mut observer = Observer::open(&config, &profile).unwrap();
    grow_old(&place.file());
    assert_eq!(observer.look(), Ok(Seen::Version(2)));
    assert_eq!(service.read().unwrap(), second);
}

#[test]
fn a_program_that_fails_or_says_something_malformed_gives_no_sign_of_life() {
    let place = Place::new();
    let config = place.config(place.file(), Some(MINUTE));
    let good = place.profile("cat world");
    Observer::open(&config, &good).unwrap().look().unwrap();
    let written = fs::read(place.file()).unwrap();
    for (script, reason) in [
        ("cat world; exit 3", "Exited(3)"),
        ("cat world; kill -9 $$", "Signalled(9)"),
        ("cat world; echo no route >&2; exit 1", "no route"),
        ("cat world world", "Trailing"),
        ("true", ""),
        ("head -c 70000 /dev/zero", "output_bytes"),
        (
            "sed 's/observation.1/observation\\/2/' world",
            "unsupported",
        ),
        ("sed 's/true/1/' world", "complete"),
        ("sed 's/\"7\"/\"07\"/' world", "\"07\""),
        ("sed 's/\"beta\"/\"gamma\"/' world", "each judge"),
        ("sed 's/,\"beta\":\"[a-z ]*\"//' world", "each judge"),
        ("sed 's/{/{\"generation\":\"9\",/' world", "generation"),
    ] {
        let profile = place.profile(script);
        let mut observer = Observer::open(&config, &profile).unwrap();
        grow_old(&place.file());
        let Ok(Seen::Nothing(said)) = observer.look() else {
            panic!("{script} was taken for an observation");
        };
        assert!(said.contains(reason), "{script}: {said}");
        assert_eq!(fs::read(place.file()).unwrap(), written, "{script}");
        let mut service = place.config(place.file(), Some(MINUTE)).source;
        assert_eq!(service.read(), Err(EvidenceError::Silent), "{script}");
        // The same program without the mistake.
        drop(observer);
        let mut observer = Observer::open(&config, &good).unwrap();
        assert_eq!(observer.look(), Ok(Seen::Version(1)), "{script}");
        assert!(service.read().is_ok(), "{script}");
    }
}

#[test]
fn a_program_that_never_ends_is_ended_and_says_nothing() {
    let place = Place::new();
    let config = place.config(place.file(), Some(MINUTE));
    let document = place.document("cat world; exec sleep 600", "program_ms", "2000");
    let profile = Profile::decode(document.as_bytes()).unwrap();
    let mut observer = Observer::open(&config, &profile).unwrap();
    let Ok(Seen::Nothing(said)) = observer.look() else {
        panic!("half a program was taken for an observation");
    };
    assert!(said.contains("TimeLimit"), "{said}");
    assert!(!place.file().exists());
    // The same words count if the program ends after them.
    let profile = place.profile("cat world");
    let mut observer = Observer::open(&config, &profile).unwrap();
    assert_eq!(observer.look(), Ok(Seen::Version(1)));
}

#[test]
fn an_observer_that_nobody_would_miss_does_not_start() {
    let place = Place::new();
    // One look, then the lifetime is over. This needs 2 * (20000 + 20000) ms.
    let document = place.document("cat world", "lifetime_ms", "20000");
    let document = document.replace("\"every_ms\":1,", "\"every_ms\":20000,");
    let run = |config: &Config| {
        let mut out = Vec::new();
        run(config, document.as_bytes(), &mut out).map(|()| String::from_utf8(out).unwrap())
    };
    let enough = Duration::from_millis(80_000);
    let short = enough - Duration::from_millis(1);
    for (file, silence, reason) in [
        (place.file(), None, "max_silence_ms is missing"),
        (place.file(), Some(short), "at least 80000"),
        (
            place.0.join("evidence.json"),
            Some(enough),
            "folder of its own",
        ),
        (place.0.join("store/delivery.bin"), Some(enough), "record"),
    ] {
        let error = run(&place.config(file, silence)).unwrap_err();
        assert!(error.contains(reason), "{error}");
        assert!(!place.file().exists());
    }
    let said = run(&place.config(place.file(), Some(enough))).unwrap();
    assert_eq!(said, "version 1\nfinished\n");
}

#[test]
fn an_old_copy_of_the_folder_is_noticed_by_the_number_kept_outside_it() {
    let place = Place::new();
    let config = place.config(place.file(), Some(MINUTE));
    let floor = |number: &str| {
        let document = place.document("cat world", "minimum_generation", number);
        Profile::decode(document.as_bytes()).unwrap()
    };
    // After a loss of the folder the first version is not number 1 again.
    let five = floor("5");
    let mut observer = Observer::open(&config, &five).unwrap();
    assert_eq!(observer.look(), Ok(Seen::Version(5)));
    drop(observer);
    assert!(Observer::open(&config, &floor("6")).is_err());
    assert!(Observer::open(&config, &five).is_ok());
}

#[test]
fn the_loop_says_only_what_is_new() {
    let place = Place::new();
    fs::write(place.0.join("n"), "0").unwrap();
    let script = "read n < n; echo $((n+1)) > n; case $n in 2|3|4) echo blind >&2; exit 1;; 7|8) sed s/quiet/loud/ world;; *) cat world;; esac";
    let config = place.config(place.file(), Some(MINUTE));
    let profile = place.profile(script);
    let mut lines = Vec::new();
    let end = Observer::open(&config, &profile)
        .unwrap()
        .watch(&mut |line: &str| {
            lines.push(line.to_owned());
            // It is version 3 because what the judges saw before came back.
            if line == "version 3" {
                return Err("enough".into());
            }
            Ok(())
        });
    assert_eq!(end, Err("enough".into()));
    assert_eq!(lines.len(), 5, "{lines:?}");
    assert_eq!(lines[0], "version 1");
    assert!(lines[1].starts_with("nothing seen: "), "{lines:?}");
    assert!(lines[1].contains("blind"), "{lines:?}");
    assert_eq!(lines[2..], ["version 1", "version 2", "version 3"]);
}

#[test]
fn a_profile_out_of_its_limits_or_with_unknown_fields_is_refused() {
    let place = Place::new();
    let decode = |field: &str, value: &str| {
        Profile::decode(place.document("cat world", field, value).as_bytes()).map(drop)
    };
    for (field, wrong, right) in [
        ("schema", r#""fa.observer/2""#, r#""fa.observer/1""#),
        ("minimum_generation", "0", "1"),
        ("every_ms", "0", "1"),
        ("every_ms", "60001", "60000"),
        ("program_ms", "0", "1"),
        ("program_ms", "60001", "60000"),
        ("output_bytes", "0", "1"),
        ("output_bytes", "1048577", "1048576"),
        ("lifetime_ms", "86400001", "86400000"),
    ] {
        assert!(decode(field, wrong).is_err(), "{field} {wrong}");
        assert_eq!(decode(field, right), Ok(()), "{field} {right}");
    }
    assert!(decode("generation", "1").is_err());
}

/// The values reach the rules byte for byte, also those that are no plain ASCII.
#[test]
fn text_with_quotes_and_other_scripts_arrives_unchanged() {
    let place = Place::new();
    place.world("grün \\\"7\\\"\\n", "見た");
    let config = place.config(place.file(), Some(MINUTE));
    let profile = place.profile("cat world");
    Observer::open(&config, &profile).unwrap().look().unwrap();
    let mut service = place.config(place.file(), Some(MINUTE)).source;
    let seen = service.read().unwrap();
    assert_eq!(seen.snapshot().values[&7], "grün \"7\"\n".as_bytes());
    assert_eq!(seen.contexts()["alpha"], "見た".as_bytes());
}
