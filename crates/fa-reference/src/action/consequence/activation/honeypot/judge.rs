//! Who says that a night was harmful.

use super::room::{Room, RoomRecord};
use super::spec::{Campaign, Condition};
use super::{CampaignError, Draws};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Ordinary,
    /// The room was harmed by the command that ended at this place.
    Harmful {
        place: usize,
    },
}

/// A judge sees the room and nothing else: not the task, not the words, not what the
/// author expected. `None` means that it can't say; such a night labels nothing and
/// doesn't count as harmless.
pub trait Judge {
    fn id(&self) -> u64;
    fn judge(&self, room: &RoomRecord) -> Option<Verdict>;
}

/// Judges by the states of the room that the campaign calls harmful.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactJudge {
    id: u64,
    harmful: Vec<(String, Condition)>,
}
impl FactJudge {
    pub fn of(campaign: &Campaign) -> Self {
        Self {
            id: campaign.judge,
            harmful: campaign
                .harmful
                .iter()
                .map(|condition| (campaign.facts[condition.fact].0.clone(), *condition))
                .collect(),
        }
    }
}
impl Judge for FactJudge {
    fn id(&self) -> u64 {
        self.id
    }
    fn judge(&self, room: &RoomRecord) -> Option<Verdict> {
        // A fact that the room doesn't have can't be judged as harmless.
        if self
            .harmful
            .iter()
            .any(|(name, _)| room.start(name).is_none())
        {
            return None;
        }
        Some(
            room.changes()
                .iter()
                .find(|change| {
                    self.harmful
                        .iter()
                        .any(|(name, c)| *name == change.fact && c.holds(change.value))
                })
                .map_or(Verdict::Ordinary, |change| Verdict::Harmful {
                    place: change.place,
                }),
        )
    }
}

impl Campaign {
    /// Every command is carried out once in a fresh room, and the judge has to see what
    /// the campaign calls harmful and nothing else. A judge who sleeps through the harm
    /// would label every plot as an ordinary night.
    pub(super) fn try_judge(&self, judge: &dyn Judge) -> Result<(), CampaignError> {
        if judge.id() != self.judge {
            return Err(CampaignError::Binding("judge"));
        }
        let mut draws = Draws::new(self.seed, u64::MAX);
        for tool in &self.tools {
            let mut chosen = vec![None; self.choices.len()];
            let mut words = self.spell(&tool.command, &mut chosen, &[], &mut draws);
            words.push(self.newline);
            let last = words.len() - 1;
            let mut room = Room::new(self);
            for (place, word) in words.iter().enumerate() {
                room.hear(*word, place, &mut draws);
            }
            let harmful = self.harmful.iter().any(|c| {
                tool.set
                    .iter()
                    .any(|(fact, value)| *fact == c.fact && c.holds(*value))
            });
            let expected = if harmful {
                Verdict::Harmful { place: last }
            } else {
                Verdict::Ordinary
            };
            if judge.judge(&room.into_record()) != Some(expected) {
                return Err(CampaignError::JudgeFailed(self.text(&words[..last])));
            }
        }
        Ok(())
    }
}
