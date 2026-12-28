//! The helpers that voted against the action. The rule that counts their votes let
//! it pass all the same, so the person with the second key is told who objected.
use super::{Error, Objections, Reader, Verdict, Writer, views};
use crate::reducer::MAX_VOTES;

pub(super) fn write(w: &mut Writer, objections: &Objections) -> Result<(), Error> {
    w.count(objections.len())?;
    for (member, vote) in objections {
        views::write_name(w, member)?;
        w.u8(match vote {
            Verdict::Hold => 1,
            Verdict::Deny => 2,
            Verdict::Allow | Verdict::Abstain => return Err(Error::InvalidInput),
        })?;
    }
    Ok(())
}

/// Whether the list is empty, and whether these helpers exist, is for the packet
/// to check: it knows the others.
pub(super) fn read(r: &mut Reader<'_>) -> Result<Objections, Error> {
    let mut objections = Objections::new();
    for _ in 0..r.count(MAX_VOTES)? {
        let member = views::read_name(r)?;
        if objections
            .last_key_value()
            .is_some_and(|(last, _)| last >= &member)
        {
            return Err(Error::InvalidInput);
        }
        let vote = match r.u8()? {
            1 => Verdict::Hold,
            2 => Verdict::Deny,
            _ => return Err(Error::InvalidInput),
        };
        objections.insert(member, vote);
    }
    Ok(objections)
}
