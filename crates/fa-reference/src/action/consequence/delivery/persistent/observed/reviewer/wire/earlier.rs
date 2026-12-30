//! What stopped the action before the review that let it pass. Whether the names and
//! numbers fit the rest of the offer is for the packet to check.
use super::{Error, Reader, ReviewPacket, Verdict, Writer, objections, views};
use crate::action::consequence::Consequence;
use crate::action::consequence::oversight::human::{
    EarlierStops, MAX_HUMAN_REQUESTS, MAX_LISTED_STOPS, StoppedReview,
};
use crate::reducer::MAX_VOTES;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) fn write(w: &mut Writer, earlier: &EarlierStops) -> Result<(), Error> {
    w.u64(earlier.reviews_in_all)?;
    w.count(earlier.reviews.len())?;
    for review in &earlier.reviews {
        w.u64(review.attempt)?;
        w.u64(review.round)?;
        w.u64(review.input_revision)?;
        w.u8(match review.consequence {
            Consequence::HoldEffect => 1,
            Consequence::NarrowAuthority => 2,
            // Final for its attempt. The actor may have asked again as another one.
            Consequence::Deny => 3,
            // After any of the others nothing passes any more.
            _ => return Err(Error::InvalidInput),
        })?;
        objections::write(w, &review.objections)?;
        w.count(review.silent.len())?;
        for member in &review.silent {
            views::write_name(w, member)?;
        }
    }
    w.count(earlier.rejected.len())?;
    for request in &earlier.rejected {
        w.u64(*request)?;
    }
    Ok(())
}

pub(super) fn read(r: &mut Reader<'_>) -> Result<EarlierStops, Error> {
    let reviews_in_all = r.u64()?;
    let mut reviews = Vec::new();
    for _ in 0..r.count(MAX_LISTED_STOPS)? {
        let attempt = r.u64()?;
        let round = r.u64()?;
        let input_revision = r.u64()?;
        let consequence = match r.u8()? {
            1 => Consequence::HoldEffect,
            2 => Consequence::NarrowAuthority,
            3 => Consequence::Deny,
            _ => return Err(Error::InvalidInput),
        };
        let objections = objections::read(r)?;
        let mut silent = BTreeSet::new();
        for _ in 0..r.count(MAX_VOTES)? {
            ascending(&mut silent, views::read_name(r)?)?;
        }
        reviews.push(Arc::new(StoppedReview {
            attempt,
            round,
            input_revision,
            consequence,
            objections,
            silent,
        }));
    }
    let mut rejected = BTreeSet::new();
    for _ in 0..r.count(MAX_HUMAN_REQUESTS)? {
        ascending(&mut rejected, r.u64()?)?;
    }
    Ok(EarlierStops {
        reviews,
        reviews_in_all,
        rejected,
    })
}

fn ascending<T: Ord>(set: &mut BTreeSet<T>, next: T) -> Result<(), Error> {
    if set.last().is_some_and(|last| *last >= next) {
        return Err(Error::InvalidInput);
    }
    set.insert(next);
    Ok(())
}

/// Whether this can have happened before this request. Reviews of one attempt may
/// overlap, so the one that ends last can have the older evidence.
pub(super) fn fits(packet: &ReviewPacket) -> bool {
    let earlier = &packet.earlier;
    let known = |member: &String| packet.views.contains_key(member);
    let mut rounds = BTreeSet::new();
    let listed = u64::try_from(earlier.reviews.len()).unwrap_or(u64::MAX);
    listed == earlier.reviews_in_all.min(MAX_LISTED_STOPS as u64)
        && !earlier.rejected.contains(&0)
        && !earlier.rejected.contains(&packet.binding.request)
        && earlier.reviews.iter().all(|review| {
            let possible = if review.attempt == packet.binding.attempt {
                review.input_revision <= packet.input_revision
                    && review.consequence != Consequence::Deny
            } else {
                review.attempt != 0
            };
            possible
                && review.input_revision != 0
                && review.round != 0
                && rounds.insert(review.round)
                && review.silent.iter().all(known)
                && review.objections.iter().all(|(member, vote)| {
                    known(member)
                        && !review.silent.contains(member)
                        && matches!(vote, Verdict::Hold | Verdict::Deny)
                })
        })
}
