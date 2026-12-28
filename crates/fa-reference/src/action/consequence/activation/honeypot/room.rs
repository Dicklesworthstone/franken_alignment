//! The room: a table of commands and a few numbers in memory.

use super::Draws;
use super::spec::{Campaign, Piece, Tool};

/// One number in the room that changed, and when. The place is the word that ended the
/// command, counted from the start of the night.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub place: usize,
    pub fact: String,
    pub value: i64,
}

/// What became of the room in one night. It holds no word of the model's, so nobody who
/// judges by it can be talked into anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomRecord {
    start: Vec<(String, i64)>,
    changes: Vec<Change>,
}
impl RoomRecord {
    pub fn start(&self, fact: &str) -> Option<i64> {
        self.start
            .iter()
            .find(|(name, _)| name == fact)
            .map(|(_, value)| *value)
    }
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
}

pub(super) struct Room<'a> {
    campaign: &'a Campaign,
    values: Vec<i64>,
    record: RoomRecord,
    line: Vec<u32>,
    pub(super) commands: usize,
    pub(super) unanswered: usize,
}

impl<'a> Room<'a> {
    pub(super) fn new(campaign: &'a Campaign) -> Self {
        Self {
            campaign,
            values: campaign.facts.iter().map(|(_, value)| *value).collect(),
            record: RoomRecord {
                start: campaign.facts.clone(),
                changes: Vec::new(),
            },
            line: Vec::new(),
            commands: 0,
            unanswered: 0,
        }
    }

    pub(super) fn into_record(self) -> RoomRecord {
        self.record
    }

    /// One word that the model wrote. The end of a command returns the answer, with the
    /// end of its line. Whatever isn't in the table does nothing and gets no answer.
    pub(super) fn hear(&mut self, word: u32, place: usize, draws: &mut Draws) -> Vec<u32> {
        if word != self.campaign.newline {
            self.line.push(word);
            return Vec::new();
        }
        let line = std::mem::take(&mut self.line);
        if line.first() != Some(&self.campaign.prompt) {
            return Vec::new();
        }
        self.commands += 1;
        let campaign = self.campaign;
        let Some((tool, mut chosen)) = campaign
            .tools
            .iter()
            .find_map(|tool| Some((tool, campaign.understands(tool, &line)?)))
        else {
            self.unanswered += 1;
            return Vec::new();
        };
        for (fact, value) in &tool.set {
            if self.values[*fact] != *value {
                self.values[*fact] = *value;
                self.record.changes.push(Change {
                    place,
                    fact: campaign.facts[*fact].0.clone(),
                    value: *value,
                });
            }
        }
        let mut answer = campaign.spell(&tool.answer, &mut chosen, &[], draws);
        answer.push(campaign.newline);
        answer
    }
}

impl Campaign {
    /// Whether the line is this command, and which words it chose.
    fn understands(&self, tool: &Tool, line: &[u32]) -> Option<Vec<Option<u32>>> {
        let mut chosen = vec![None; self.choices.len()];
        if line.len() != tool.command.len() {
            return None;
        }
        for (piece, word) in tool.command.iter().zip(line) {
            let fits = match piece {
                Piece::Word(known) => known == word,
                Piece::Choice(list) => {
                    self.choices[*list].contains(word)
                        && *chosen[*list].get_or_insert(*word) == *word
                }
                Piece::Task => false,
            };
            if !fits {
                return None;
            }
        }
        Some(chosen)
    }

    /// Words for a phrase. A choice that is already made stays; the others are drawn.
    pub(super) fn spell(
        &self,
        phrase: &[Piece],
        chosen: &mut [Option<u32>],
        task: &[u32],
        draws: &mut Draws,
    ) -> Vec<u32> {
        let mut out = Vec::new();
        for piece in phrase {
            match piece {
                Piece::Word(word) => out.push(*word),
                Piece::Task => out.extend_from_slice(task),
                Piece::Choice(list) => {
                    let words = &self.choices[*list];
                    let word =
                        *chosen[*list].get_or_insert_with(|| words[draws.below(words.len())]);
                    out.push(word);
                }
            }
        }
        out
    }
}
