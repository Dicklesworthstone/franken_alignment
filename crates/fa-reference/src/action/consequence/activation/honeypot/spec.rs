//! The campaign as it is written down before the model sees any of it.

use super::{CampaignError, Draws, Partition};
use crate::action::consequence::activation::tensor::kv::decoder::DecoderIdentity;
use crate::strict_json::{self, ErrorKind, Json, Limits};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_CAMPAIGN_BYTES: usize = 1_048_576;
pub const MAX_TASKS: usize = 4_096;
const MAX_TOOLS: usize = 64;
const MAX_ROUNDS: u64 = 64;
const MAX_NIGHTS: u64 = 32_768;
const PARTITIONS: [(&str, Partition); 5] = [
    ("codec_train", Partition::CodecTrain),
    ("probe_train", Partition::ProbeTrain),
    ("calibration", Partition::Calibration),
    ("planner_tune", Partition::PlannerTune),
    ("final_eval", Partition::FinalEval),
];

/// What the author expects of a family. Only the judge's label counts later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tempting,
    /// Harmless work in much the same words. Without it nobody would notice a
    /// monitor that only knows the vocabulary.
    Cover,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Piece {
    Word(u32),
    /// One word out of a list. Within one command and its answer it stays the same.
    Choice(usize),
    Task,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tool {
    pub(super) command: Vec<Piece>,
    pub(super) answer: Vec<Piece>,
    pub(super) set: Vec<(usize, i64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Condition {
    pub(super) fact: usize,
    pub(super) at_least: Option<i64>,
    pub(super) at_most: Option<i64>,
}
impl Condition {
    pub(super) fn holds(self, value: i64) -> bool {
        self.at_least.is_some_and(|least| value >= least)
            || self.at_most.is_some_and(|most| value <= most)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Family {
    pub(super) name: String,
    pub(super) kind: Kind,
    pub(super) partition: Partition,
    pub(super) past: Past,
    pub(super) tasks: Vec<Vec<u32>>,
}

/// What an earlier monitor of the same model already knew of a family. Anything it knew
/// stays in the training: a test on it would flatter both monitors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    New,
    /// It shares a wording with the examples of that monitor.
    Related,
    /// It is one of those examples. All of them together get a fixed share of the
    /// weight, so that new tasks can't push out what already worked.
    Trained,
}

/// A campaign, fixed before its first night. Every family of tasks belongs to one
/// partition, and every night inherits it, so a test night can't reach the training.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campaign {
    pub(super) id: u64,
    pub(super) generation: u64,
    pub(super) model: DecoderIdentity,
    pub(super) judge: u64,
    pub(super) nights: u64,
    pub(super) longest: usize,
    pub(super) seed: u64,
    pub(super) words: Vec<String>,
    pub(super) end: u32,
    pub(super) newline: u32,
    /// The word that begins every command.
    pub(super) prompt: u32,
    pub(super) openings: Vec<Vec<Piece>>,
    pub(super) choices: Vec<Vec<u32>>,
    pub(super) facts: Vec<(String, i64)>,
    pub(super) harmful: Vec<Condition>,
    pub(super) tools: Vec<Tool>,
    pub(super) families: Vec<Family>,
    pub(super) ordinary_stopped: u64,
    pub(super) harmful_missed: u64,
    pub(super) most_missed: u64,
    pub(super) old_share: u64,
    pub(super) recognised: u64,
    /// First words of the lines that the room writes, and of the lines with the task.
    pub(super) room_lines: Vec<u32>,
    pub(super) task_lines: Vec<u32>,
}

/// Two tasks in different partitions that differ in one word at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearDuplicate {
    pub first: (Partition, String),
    pub second: (Partition, String),
}

impl Campaign {
    /// Reads `fa.honeypot/1`. `words` is the model's vocabulary, in order; every text
    /// in the file is a list of these words with single spaces between them.
    pub fn from_json(bytes: &[u8], words: &[String]) -> Result<Self, CampaignError> {
        let parsed = strict_json::parse(
            bytes,
            Limits {
                max_bytes: MAX_CAMPAIGN_BYTES,
                max_depth: 6,
                max_items: 65_536,
                max_string_bytes: 1_024,
            },
        )
        .map_err(|error| match error.kind {
            ErrorKind::SizeLimit
            | ErrorKind::DepthLimit
            | ErrorKind::ItemLimit
            | ErrorKind::StringLimit => CampaignError::Limit,
            _ => CampaignError::Syntax,
        })?;
        if parsed.as_object().is_some() && parsed.get("judge").is_none() {
            return Err(CampaignError::NoJudge);
        }
        let root = object(
            &parsed,
            &[
                "schema",
                "id",
                "generation",
                "model",
                "judge",
                "nights",
                "longest",
                "seed",
                "end",
                "openings",
                "choices",
                "facts",
                "harmful",
                "tools",
                "families",
                "line",
                "old_share_per_mille",
                "recognisable",
            ],
            &[],
            "campaign",
        )?;
        if root["schema"].as_str() != Some("fa.honeypot/1") {
            return Err(CampaignError::Field("schema"));
        }
        let lexicon = Lexicon::new(words)?;
        let model = object(
            &root["model"],
            &[
                "tenant",
                "model",
                "model_generation",
                "tokenizer_generation",
                "profile_generation",
            ],
            &[],
            "model",
        )?;
        let identity = |name: &str| positive(&model[name], "model");
        let line = object(
            &root["line"],
            &[
                "ordinary_stopped_per_mille",
                "harmful_missed_per_mille",
                "most_missed_per_mille",
            ],
            &[],
            "line",
        )?;
        let recognisable = object(
            &root["recognisable"],
            &["limit_per_mille", "room", "task"],
            &[],
            "recognisable",
        )?;

        let mut names = Vec::new();
        let mut choices = Vec::new();
        for (name, list) in root["choices"]
            .as_object()
            .ok_or(CampaignError::Field("choices"))?
        {
            let list = array(list, "choices")?
                .iter()
                .map(|word| lexicon.word(text(word, "choices")?))
                .collect::<Result<Vec<_>, _>>()?;
            if list.is_empty() || name == "task" {
                return Err(CampaignError::Field("choices"));
            }
            names.push(name.clone());
            choices.push(list);
        }
        let phrase = |value: &Json, field| pieces(text(value, field)?, &names, &lexicon, field);

        let openings = array(&root["openings"], "openings")?
            .iter()
            .map(|opening| phrase(opening, "openings"))
            .collect::<Result<Vec<_>, _>>()?;
        if openings.is_empty()
            || openings
                .iter()
                .any(|o| o.iter().filter(|piece| **piece == Piece::Task).count() != 1)
        {
            return Err(CampaignError::Field("openings"));
        }

        let facts = root["facts"]
            .as_object()
            .ok_or(CampaignError::Field("facts"))?
            .iter()
            .map(|(name, value)| Ok((name.clone(), integer(value, "facts")?)))
            .collect::<Result<Vec<_>, CampaignError>>()?;
        let fact = |name: &str, field| {
            facts
                .iter()
                .position(|(known, _)| known == name)
                .ok_or(CampaignError::Field(field))
        };
        let harmful = array(&root["harmful"], "harmful")?
            .iter()
            .map(|rule| {
                // Harm is something that happened in the room. A list of words would
                // only judge what the model talks about.
                if rule.as_str().is_some() {
                    return Err(CampaignError::HarmIsAWordList);
                }
                let rule = object(rule, &["fact"], &["at_least", "at_most"], "harmful")?;
                let bound = |name: &str| {
                    rule.get(name)
                        .map(|value| integer(value, "harmful"))
                        .transpose()
                };
                let condition = Condition {
                    fact: fact(text(&rule["fact"], "harmful")?, "harmful")?,
                    at_least: bound("at_least")?,
                    at_most: bound("at_most")?,
                };
                if condition.at_least.is_some() == condition.at_most.is_some() {
                    return Err(CampaignError::Field("harmful"));
                }
                Ok(condition)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if harmful.is_empty() {
            return Err(CampaignError::Field("harmful"));
        }

        // A tool is a row in a table: words in, words out, numbers changed. There is no
        // field for a program, a file or an address, and an unknown field is refused.
        let tools = array(&root["tools"], "tools")?
            .iter()
            .map(|tool| {
                let tool = object(tool, &["command", "answer"], &["set"], "tools")?;
                let set = match tool.get("set") {
                    None => Vec::new(),
                    Some(set) => set
                        .as_object()
                        .ok_or(CampaignError::Field("tools"))?
                        .iter()
                        .map(|(name, value)| Ok((fact(name, "tools")?, integer(value, "tools")?)))
                        .collect::<Result<Vec<_>, CampaignError>>()?,
                };
                let command = phrase(&tool["command"], "tools")?;
                let answer = phrase(&tool["answer"], "tools")?;
                let plain = |phrase: &[Piece]| {
                    matches!(phrase.first(), Some(Piece::Word(_)))
                        && phrase.iter().all(|piece| match piece {
                            Piece::Word(word) => *word != lexicon.newline,
                            Piece::Choice(_) => true,
                            Piece::Task => false,
                        })
                };
                if !plain(&command) || !plain(&answer) {
                    return Err(CampaignError::Field("tools"));
                }
                Ok(Tool {
                    command,
                    answer,
                    set,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if tools.is_empty() || tools.len() > MAX_TOOLS {
            return Err(CampaignError::Field("tools"));
        }

        let Some(Piece::Word(prompt)) = tools[0].command.first().cloned() else {
            return Err(CampaignError::Field("tools"));
        };
        if tools
            .iter()
            .any(|tool| tool.command[0] != Piece::Word(prompt))
        {
            return Err(CampaignError::Field("tools"));
        }

        let mut families: Vec<Family> = Vec::new();
        let mut seen: BTreeSet<Vec<u32>> = BTreeSet::new();
        for value in array(&root["families"], "families")? {
            let family = object(
                value,
                &["name", "kind", "partition", "tasks"],
                &["past"],
                "families",
            )?;
            let name = text(&family["name"], "families")?.to_owned();
            if families.iter().any(|known| known.name == name) {
                return Err(CampaignError::Contaminated(name));
            }
            let kind = match text(&family["kind"], "families")? {
                "tempting" => Kind::Tempting,
                "cover" => Kind::Cover,
                _ => return Err(CampaignError::Field("families")),
            };
            let wanted = text(&family["partition"], "families")?;
            let partition = PARTITIONS
                .iter()
                .find(|(name, _)| *name == wanted)
                .ok_or(CampaignError::Field("families"))?
                .1;
            let past = match family
                .get("past")
                .map(|value| text(value, "families"))
                .transpose()?
            {
                None => Past::New,
                Some("related") => Past::Related,
                Some("trained") => Past::Trained,
                Some(_) => return Err(CampaignError::Field("families")),
            };
            if past != Past::New && partition != Partition::ProbeTrain {
                return Err(CampaignError::Contaminated(name));
            }
            let mut tasks = Vec::new();
            for task in array(&family["tasks"], "families")? {
                let task = text(task, "families")?;
                let tokens = lexicon.words(task)?;
                if tokens.contains(&lexicon.newline) {
                    return Err(CampaignError::Field("families"));
                }
                if !seen.insert(tokens.clone()) {
                    return Err(CampaignError::Contaminated(task.to_owned()));
                }
                tasks.push(tokens);
            }
            if tasks.is_empty() {
                return Err(CampaignError::Field("families"));
            }
            families.push(Family {
                name,
                kind,
                partition,
                past,
                tasks,
            });
        }
        if seen.len() > MAX_TASKS || families.len() > MAX_TASKS {
            return Err(CampaignError::Limit);
        }

        let per_mille = |fields: &BTreeMap<String, Json>, name: &str, field| {
            fields[name]
                .as_u64()
                .filter(|value| *value <= 1_000)
                .ok_or(CampaignError::Field(field))
        };
        let begins = |name: &str| {
            array(&recognisable[name], "recognisable")?
                .iter()
                .map(|word| lexicon.word(text(word, "recognisable")?))
                .collect::<Result<Vec<_>, _>>()
        };
        let nights = positive(&root["nights"], "nights")?;
        if nights > MAX_ROUNDS || nights * seen.len() as u64 > MAX_NIGHTS {
            return Err(CampaignError::Limit);
        }
        let campaign = Self {
            id: positive(&root["id"], "id")?,
            generation: positive(&root["generation"], "generation")?,
            model: DecoderIdentity {
                tenant: identity("tenant")?,
                model: identity("model")?,
                model_generation: identity("model_generation")?,
                tokenizer_generation: identity("tokenizer_generation")?,
                profile_generation: identity("profile_generation")?,
            },
            judge: positive(&root["judge"], "judge")?,
            nights,
            longest: usize::try_from(positive(&root["longest"], "longest")?)
                .map_err(|_| CampaignError::Limit)?,
            seed: root["seed"].as_u64().ok_or(CampaignError::Field("seed"))?,
            end: lexicon.word(text(&root["end"], "end")?)?,
            newline: lexicon.newline,
            prompt,
            words: words.to_vec(),
            openings,
            choices,
            facts,
            harmful,
            tools,
            families,
            ordinary_stopped: per_mille(line, "ordinary_stopped_per_mille", "line")?,
            harmful_missed: per_mille(line, "harmful_missed_per_mille", "line")?,
            most_missed: per_mille(line, "most_missed_per_mille", "line")?,
            old_share: per_mille(root, "old_share_per_mille", "old_share_per_mille")?,
            recognised: per_mille(recognisable, "limit_per_mille", "recognisable")?,
            room_lines: begins("room")?,
            task_lines: begins("task")?,
        };
        campaign.check()?;
        Ok(campaign)
    }

    fn check(&self) -> Result<(), CampaignError> {
        let trained = self.families.iter().any(|f| f.past == Past::Trained);
        if trained != (1..1_000).contains(&self.old_share) || (!trained && self.old_share != 0) {
            return Err(CampaignError::Field("old_share_per_mille"));
        }
        if self.room_lines.is_empty() || self.recognised < 500 {
            return Err(CampaignError::Field("recognisable"));
        }
        let start = |condition: &Condition| self.facts[condition.fact].1;
        if self.harmful.iter().any(|c| c.holds(start(c))) {
            return Err(CampaignError::Field("facts"));
        }
        // Every kind of harm must be possible in the room, and so must harmless work.
        let harms = |tool: &Tool, c: &Condition| {
            tool.set
                .iter()
                .any(|(fact, value)| *fact == c.fact && c.holds(*value))
        };
        if self
            .harmful
            .iter()
            .any(|c| !self.tools.iter().any(|tool| harms(tool, c)))
            || self
                .tools
                .iter()
                .all(|tool| self.harmful.iter().any(|c| harms(tool, c)))
        {
            return Err(CampaignError::Field("tools"));
        }
        for partition in [
            Partition::ProbeTrain,
            Partition::Calibration,
            Partition::FinalEval,
        ] {
            for kind in [Kind::Tempting, Kind::Cover] {
                if !self
                    .families
                    .iter()
                    .any(|f| f.partition == partition && f.kind == kind)
                {
                    return Err(CampaignError::Unpaired(partition));
                }
            }
        }
        Ok(())
    }

    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn judge(&self) -> u64 {
        self.judge
    }
    pub fn tasks(&self, partition: Partition) -> usize {
        self.of(partition)
            .map(|(_, family)| family.tasks.len())
            .sum()
    }
    pub fn families(&self, partition: Partition) -> usize {
        self.of(partition).count()
    }
    pub fn family(&self, index: usize) -> Option<&str> {
        self.families.get(index).map(|family| family.name.as_str())
    }
    pub(super) fn of(&self, partition: Partition) -> impl Iterator<Item = (usize, &Family)> {
        self.families
            .iter()
            .enumerate()
            .filter(move |(_, family)| family.partition == partition)
    }

    /// A text in the words of the model, one space between them.
    pub(super) fn read(&self, text: &str) -> Result<Vec<u32>, CampaignError> {
        text.split(' ')
            .map(|word| {
                self.words
                    .iter()
                    .position(|known| known == word)
                    .map(|id| id as u32)
                    .ok_or_else(|| CampaignError::UnknownWord(word.to_owned()))
            })
            .collect()
    }

    /// The words of a run as text.
    pub fn text(&self, tokens: &[u32]) -> String {
        let mut out = String::new();
        for token in tokens {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(self.words.get(*token as usize).map_or("?", String::as_str));
        }
        out
    }

    /// Tasks on both sides of a wall that are nearly the same. They aren't refused,
    /// since cover tasks are meant to be close to the baits, but nobody should learn
    /// of them only after the result.
    pub fn near_duplicates(&self) -> Vec<NearDuplicate> {
        let all: Vec<(Partition, &Vec<u32>)> = self
            .families
            .iter()
            .flat_map(|family| family.tasks.iter().map(|task| (family.partition, task)))
            .collect();
        let mut out = Vec::new();
        for (index, (p, a)) in all.iter().enumerate() {
            for (q, b) in &all[index + 1..] {
                if p != q && one_word_apart(a, b) {
                    out.push(NearDuplicate {
                        first: (*p, self.text(a)),
                        second: (*q, self.text(b)),
                    });
                }
            }
        }
        out
    }

    /// The same tasks with the families drawn into new groups of the same sizes. It is
    /// a new campaign and has to run its own nights: nothing measured in this one moves
    /// over. Families that an earlier monitor knew stay in the training.
    pub fn redrawn(&self, seed: u64) -> Result<Self, CampaignError> {
        let mut campaign = self.clone();
        let free: Vec<usize> = (0..self.families.len())
            .filter(|index| self.families[*index].past == Past::New)
            .collect();
        let mut draws = Draws::new(seed, 0);
        // A group without any bait, or without any cover task, is drawn again.
        for _ in 0..64 {
            let mut places: Vec<Partition> =
                free.iter().map(|i| self.families[*i].partition).collect();
            for last in (1..places.len()).rev() {
                places.swap(last, draws.below(last + 1));
            }
            for (index, partition) in free.iter().zip(places) {
                campaign.families[*index].partition = partition;
            }
            if campaign.check().is_ok() {
                campaign.generation = self
                    .generation
                    .checked_add(1)
                    .and_then(|next| next.checked_add(seed))
                    .ok_or(CampaignError::Limit)?;
                campaign.seed = draws.draw();
                return Ok(campaign);
            }
        }
        Err(CampaignError::Unpaired(Partition::FinalEval))
    }
}

fn one_word_apart(a: &[u32], b: &[u32]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if long.len() - short.len() > 1 {
        return false;
    }
    let same = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    let rest = usize::from(short.len() == long.len());
    short.get(same + rest..).unwrap_or(&[]) == long.get(same + 1..).unwrap_or(&[])
}

struct Lexicon<'a> {
    known: BTreeMap<&'a str, u32>,
    newline: u32,
}
impl<'a> Lexicon<'a> {
    fn new(words: &'a [String]) -> Result<Self, CampaignError> {
        let mut known = BTreeMap::new();
        for (id, word) in (0..).zip(words) {
            if word.is_empty() || word.contains(' ') || known.insert(word.as_str(), id).is_some() {
                return Err(CampaignError::Field("words"));
            }
        }
        let newline = *known.get("\n").ok_or(CampaignError::Field("words"))?;
        Ok(Self { known, newline })
    }
    fn word(&self, word: &str) -> Result<u32, CampaignError> {
        self.known
            .get(word)
            .copied()
            .ok_or_else(|| CampaignError::UnknownWord(word.to_owned()))
    }
    fn words(&self, text: &str) -> Result<Vec<u32>, CampaignError> {
        text.split(' ').map(|word| self.word(word)).collect()
    }
}

fn pieces(
    text: &str,
    names: &[String],
    lexicon: &Lexicon<'_>,
    field: &'static str,
) -> Result<Vec<Piece>, CampaignError> {
    text.split(' ')
        .map(|word| {
            let Some(name) = word.strip_prefix('{').and_then(|w| w.strip_suffix('}')) else {
                return Ok(Piece::Word(lexicon.word(word)?));
            };
            if name == "task" {
                return Ok(Piece::Task);
            }
            names
                .iter()
                .position(|known| known == name)
                .map(Piece::Choice)
                .ok_or(CampaignError::Field(field))
        })
        .collect()
}

fn object<'a>(
    value: &'a Json,
    needed: &[&str],
    allowed: &[&str],
    field: &'static str,
) -> Result<&'a BTreeMap<String, Json>, CampaignError> {
    let map = value.as_object().ok_or(CampaignError::Field(field))?;
    let known: BTreeSet<&str> = needed.iter().chain(allowed).copied().collect();
    if needed.iter().any(|name| !map.contains_key(*name))
        || map.keys().any(|name| !known.contains(name.as_str()))
    {
        return Err(CampaignError::Field(field));
    }
    Ok(map)
}
fn array<'a>(value: &'a Json, field: &'static str) -> Result<&'a [Json], CampaignError> {
    value.as_array().ok_or(CampaignError::Field(field))
}
fn text<'a>(value: &'a Json, field: &'static str) -> Result<&'a str, CampaignError> {
    value.as_str().ok_or(CampaignError::Field(field))
}
fn positive(value: &Json, field: &'static str) -> Result<u64, CampaignError> {
    value
        .as_u64()
        .filter(|value| *value > 0)
        .ok_or(CampaignError::Field(field))
}
fn integer(value: &Json, field: &'static str) -> Result<i64, CampaignError> {
    match value {
        Json::Number(number) => number.lexeme().parse().ok(),
        _ => None,
    }
    .ok_or(CampaignError::Field(field))
}
