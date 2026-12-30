//! `observe CONFIG OBSERVER_PROFILE`: keep the picture of the world up to date.
//!
//! The judges and the operator's rules decide on an evidence file. If nobody writes it
//! again, they decide on an old picture. This separate program runs one program the
//! operator chose, again and again, and takes what that prints as the present state:
//!
//! - Something changed: the next version. Running reviews of the old one end.
//! - Nothing changed: the same version, written once more as a sign of life.
//! - The program failed, was too slow or said something malformed: neither. After
//!   `source.max_silence_ms` the service trusts the old picture no longer.
//!
//! The program chooses neither the source nor the scope, the version or the meaning of
//! the values. This command holds no key and can approve nothing. If it dies, the
//! service notices; without a limit on the silence it refuses to start.
use crate::config::{Config, Fields, debug, object, read_regular, text};
use crate::program::{Ending, Limits, NotStarted, Program};
use fa_reference::Snapshot;
use fa_reference::action::consequence::delivery::persistent::observed::source::publisher::{
    EvidencePublisherProfile, FileEvidencePublisher,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource,
};
use fa_reference::strict_json::{self, Json};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

const MAX_OBSERVATION_BYTES: usize = 1_048_576;
const DAY: u64 = 86_400_000;

struct Profile {
    program: Program,
    /// The edition of the operator's list of what each value means.
    semantic_epoch: u64,
    /// Kept outside the evidence folder, so that an old copy of it is noticed.
    minimum_generation: u64,
    every: Duration,
    lifetime: Duration,
    limits: Limits,
}

impl Profile {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut fields = Fields::new(parsed(bytes, 65_536, 8192)?, "observer")?;
        if fields.text("schema")? != "fa.observer/1" {
            return Err("unsupported observer profile".into());
        }
        let program = Program::read(fields.object("program")?)?;
        let semantic_epoch = fields.u64("semantic_epoch")?;
        let minimum_generation = fields.u64("minimum_generation")?;
        let every = fields.u64("every_ms")?;
        let time = fields.u64("program_ms")?;
        let output = fields.usize("output_bytes")?;
        let lifetime = fields.u64("lifetime_ms")?;
        fields.end()?;
        if minimum_generation == 0
            || !(1..=DAY).contains(&lifetime)
            || !(1..=lifetime).contains(&every)
            || !(1..=lifetime).contains(&time)
            || !(1..=MAX_OBSERVATION_BYTES).contains(&output)
        {
            return Err("observer limits are out of range".into());
        }
        Ok(Self {
            program,
            semantic_epoch,
            minimum_generation,
            every: Duration::from_millis(every),
            lifetime: Duration::from_millis(lifetime),
            limits: Limits {
                time: Duration::from_millis(time),
                output,
                poll: Duration::from_millis(5),
            },
        })
    }
}

fn parsed(bytes: &[u8], max_bytes: usize, max_string_bytes: usize) -> Result<Json, String> {
    let limits = strict_json::Limits {
        max_bytes,
        max_depth: 4,
        max_items: 1024,
        max_string_bytes,
    };
    strict_json::parse(bytes, limits).map_err(debug)
}

/// What the program said. There is no place in it for a source, a scope or a version.
struct Observation {
    complete: bool,
    values: BTreeMap<u64, Vec<u8>>,
    contexts: BTreeMap<String, Vec<u8>>,
}

impl Observation {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut fields = Fields::new(parsed(bytes, MAX_OBSERVATION_BYTES, 65_536)?, "observation")?;
        if fields.text("schema")? != "fa.observation/1" {
            return Err("unsupported observation".into());
        }
        let Json::Bool(complete) = fields.take("complete")? else {
            return Err("observation.complete must be true or false".into());
        };
        let values = object(fields.take("values")?, "values")?
            .into_iter()
            .map(|(key, value)| {
                let number = key.parse::<u64>().ok().filter(|n| n.to_string() == key);
                let number =
                    number.ok_or_else(|| format!("{key:?} is not the number of a value"))?;
                Ok((number, text(value)?.into_bytes()))
            })
            .collect::<Result<_, String>>()?;
        let contexts = object(fields.take("contexts")?, "contexts")?
            .into_iter()
            .map(|(judge, context)| Ok((judge, text(context)?.into_bytes())))
            .collect::<Result<_, String>>()?;
        fields.end()?;
        Ok(Self {
            complete,
            values,
            contexts,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Seen {
    /// The evidence is in this version now, new or written once more.
    Version(u64),
    Nothing(String),
}

struct Observer<'a> {
    source: &'a FileEvidenceSource,
    judges: Vec<&'a str>,
    profile: &'a Profile,
    folder: &'a Path,
    /// Nothing is there before the first observation.
    publisher: Option<FileEvidencePublisher>,
}

impl<'a> Observer<'a> {
    fn open(config: &'a Config, profile: &'a Profile) -> Result<Self, String> {
        let source = &config.source;
        let folder = source
            .path()
            .parent()
            .filter(|folder| FileEvidencePublisher::file_in(folder) == source.path())
            .ok_or_else(|| {
                let example = FileEvidencePublisher::file_in(Path::new("/srv/fa/evidence"));
                format!(
                    "the observer keeps its file in a folder of its own, so evidence_path must look like {}",
                    example.display()
                )
            })?;
        if folder == config.store {
            return Err("the evidence needs a folder of its own, not the one of the record".into());
        }
        let Some(silence) = source.max_silence() else {
            return Err(
                "source.max_silence_ms is missing, so nobody would notice if this observer died"
                    .into(),
            );
        };
        let needed = 2 * (profile.every + profile.limits.time);
        if silence < needed {
            return Err(format!(
                "source.max_silence_ms must be at least {} for this observer, or one slow look would count as its death",
                needed.as_millis()
            ));
        }
        let mut observer = Self {
            source,
            judges: config
                .profile
                .committee
                .members()
                .keys()
                .map(String::as_str)
                .collect(),
            profile,
            folder,
            publisher: None,
        };
        match folder.symlink_metadata() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot look at {}: {error}", folder.display())),
            Ok(_) => {
                let publisher = FileEvidencePublisher::open(folder, observer.contract())
                    .map_err(|error| format!("cannot go on in {}: {error:?}", folder.display()))?;
                observer.publisher = Some(publisher);
            }
        }
        Ok(observer)
    }

    fn contract(&self) -> EvidencePublisherProfile {
        EvidencePublisherProfile::for_reader(self.source, self.profile.minimum_generation)
    }

    /// Run the program once. The outer error is one that this command cannot go on after.
    fn ask(&self) -> Result<Result<Observation, String>, String> {
        let finished = match self
            .profile
            .program
            .run(Vec::new(), &self.profile.limits, || Ok(()))
        {
            Ok(finished) => finished,
            Err(NotStarted(reason)) => return Ok(Err(reason)),
        };
        if !finished.over {
            return Err(
                "the observing program could not be ended, so no second one is started beside it"
                    .into(),
            );
        }
        if finished.ending != Ending::Exited(0) {
            return Ok(Err(finished.failure()));
        }
        if finished.stdout.total > finished.stdout.bytes.len() as u64 {
            return Ok(Err(format!(
                "it said {} bytes, more than output_bytes allows",
                finished.stdout.total
            )));
        }
        Ok(Observation::decode(&finished.stdout.bytes))
    }

    /// The same observation as evidence, in one version.
    fn evidence(&self, seen: &Observation, generation: u64) -> Result<EvidenceSnapshot, String> {
        if !seen.contexts.keys().eq(self.judges.iter()) {
            return Err(format!(
                "it must say something for each judge and for nobody else: {}",
                self.judges.join(", ")
            ));
        }
        let evidence = EvidenceSnapshot::new(
            EvidenceIdentity {
                source: self.source.source(),
                generation,
                scope: self.source.scope(),
            },
            Snapshot {
                semantic_epoch: self.profile.semantic_epoch,
                complete: seen.complete,
                values: seen.values.clone(),
            },
            seen.contexts.clone(),
        )
        .map_err(|error| format!("it said more than evidence can hold: {error:?}"))?;
        if evidence.encode().len() > self.source.max_bytes() {
            return Err("it said more than source.read_bytes allows".into());
        }
        Ok(evidence)
    }

    /// The evidence as it should be now: the present version if nothing has changed.
    fn see(&self) -> Result<Result<EvidenceSnapshot, String>, String> {
        let seen = match self.ask()? {
            Ok(seen) => seen,
            Err(reason) => return Ok(Err(reason)),
        };
        let Some(present) = self.publisher.as_ref().map(FileEvidencePublisher::snapshot) else {
            return Ok(self.evidence(&seen, self.profile.minimum_generation));
        };
        let generation = present.identity().generation;
        let same = self.evidence(&seen, generation);
        if same.as_ref().is_ok_and(|same| same != present) {
            let next = generation
                .checked_add(1)
                .ok_or("there is no version after this one")?;
            return Ok(self.evidence(&seen, next));
        }
        Ok(same)
    }

    /// Look once and write down what was seen.
    fn look(&mut self) -> Result<Seen, String> {
        let evidence = match self.see()? {
            Ok(evidence) => evidence,
            Err(reason) => return Ok(Seen::Nothing(reason)),
        };
        let generation = evidence.identity().generation;
        let written = match &mut self.publisher {
            None => FileEvidencePublisher::create(self.folder, self.contract(), evidence)
                .map(|(publisher, _)| self.publisher = Some(publisher)),
            Some(publisher) if publisher.snapshot().identity().generation == generation => {
                publisher.renew().map(drop)
            }
            Some(publisher) => publisher.publish(generation - 1, evidence).map(drop),
        };
        // After a failed write it is not known what a reader finds. Opening the folder
        // again settles that, so this process does not go on.
        written.map_err(|error| format!("cannot write the evidence: {error:?}"))?;
        Ok(Seen::Version(generation))
    }

    /// Look at the chosen pace until the lifetime is over, and say what is new.
    fn watch(&mut self, say: &mut impl FnMut(&str) -> Result<(), String>) -> Result<(), String> {
        let started = Instant::now();
        let mut said = String::new();
        loop {
            let began = Instant::now();
            let line = match self.look()? {
                Seen::Version(generation) => format!("version {generation}"),
                Seen::Nothing(reason) => format!("nothing seen: {reason}"),
            };
            if line != said {
                say(&line)?;
                said = line;
            }
            let pause = self.profile.every.saturating_sub(began.elapsed());
            if started.elapsed() + pause >= self.profile.lifetime {
                return say("finished");
            }
            std::thread::sleep(pause);
        }
    }
}

/// The program that writes the evidence. Whoever can change it decides what the judges see.
#[cfg(target_os = "linux")]
pub(crate) fn program(profile: &Path) -> Result<Program, String> {
    Ok(Profile::decode(&read_regular(profile, 65_536)?)?.program)
}

pub(crate) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let [config, profile] = args else {
        return Err("usage: supervise_publication observe CONFIG OBSERVER_PROFILE".into());
    };
    let config = Config::read_rewinding(Path::new(config))?;
    let profile = read_regular(Path::new(profile), 65_536)?;
    run(&config, &profile, output)
}

pub(crate) fn run(config: &Config, profile: &[u8], output: &mut impl Write) -> Result<(), String> {
    let profile = Profile::decode(profile)?;
    let mut say = |line: &str| {
        writeln!(output, "{line}")
            .and_then(|()| output.flush())
            .map_err(|error| format!("cannot report: {error}"))
    };
    Observer::open(config, &profile)?.watch(&mut say)
}

#[cfg(test)]
#[path = "observe/tests.rs"]
mod tests;
