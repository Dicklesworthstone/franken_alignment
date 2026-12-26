//! The rights journal of `fa-journal`: written here, damaged as asked, and replayed.

use std::fmt::Write;

use fa_journal::{Error, Event, Head, Identity, Journal, Limits};
use fa_reference::Effect;

use crate::ask::{Ask, Reply, list, quote};

fn effect(ask: Ask) -> Result<Effect, String> {
    Ok(Effect {
        principal: ask.text("principal")?.to_owned(),
        resolved_target: ask.text("target")?.to_owned(),
        payload: ask.text("payload")?.as_bytes().to_vec(),
        units: ask.number("units")?,
    })
}

fn event(ask: Ask) -> Result<Event, String> {
    let id = || ask.number("id");
    Ok(match ask.text("do")? {
        "reserve" => Event::Reserve {
            id: id()?,
            effect: effect(ask)?,
        },
        "dispatch" => Event::Dispatch {
            id: id()?,
            effect: effect(ask)?,
        },
        "unknown" => Event::MarkUnknown { id: id()? },
        "abort" => Event::AbortBeforeDispatch { id: id()? },
        "committed" => Event::Reconcile {
            id: id()?,
            occurred: true,
        },
        "never" => Event::Reconcile {
            id: id()?,
            occurred: false,
        },
        "revoke" => Event::RevokeEpoch,
        "rewind" => Event::ResetToCheckpoint {
            keep: Default::default(),
        },
        other => return Err(format!("There is no event called {other}")),
    })
}

fn replayed(bytes: &[u8], identity: Identity, head: Head) -> Result<Journal, Error> {
    Journal::replay(bytes, identity, head, Limits::default())
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// Writes the events to a journal, flips the bits asked for, cuts it where asked, and replays it.
/// `every` flips each bit of it in turn and counts what the replay says.
pub fn journal(ask: Ask) -> Reply {
    let identity = Identity {
        run: [1; 32],
        policy: [2; 32],
        total_units: ask.number("total")?,
    };
    let refused = |error: Error| format!("The journal refused an event: {error:?}");
    let mut journal = Journal::new(identity, Limits::default()).map_err(refused)?;
    let mut bytes = journal.header();
    let mut ends = vec![bytes.len()];
    for step in ask.asks("events")? {
        bytes.extend(journal.append(&event(step)?).map_err(refused)?);
        ends.push(bytes.len());
    }
    let head = journal.head();
    let clean = bytes.clone();
    for bit in ask.ints("flip")? {
        let bit = usize::try_from(bit).map_err(|_| "A bit has a place in the file")?;
        *bytes.get_mut(bit / 8).ok_or("There is no such bit")? ^= 1 << (bit % 8);
    }
    if let Some(cut) = ask.get("cut").ok().and_then(|cut| cut.as_u64()) {
        bytes.truncate(cut as usize);
    }
    let now = match replayed(&bytes, identity, head) {
        Ok(back) => format!(
            "{{\"error\":null,\"available\":{},\"conserved\":{},\"sequence\":{}}}",
            back.rights().available(),
            back.rights().conserved(),
            back.head().sequence
        ),
        Err(error) => format!("{{\"error\":{}}}", quote(&format!("{error:?}"))),
    };
    let every = if ask.flag("every")? {
        let mut copy = clean.clone();
        let mut refused = 0_u64;
        for bit in 0..copy.len() * 8 {
            copy[bit / 8] ^= 1 << (bit % 8);
            refused += u64::from(replayed(&copy, identity, head).is_err());
            copy[bit / 8] ^= 1 << (bit % 8);
        }
        format!("{{\"tried\":{},\"refused\":{refused}}}", clean.len() * 8)
    } else {
        "null".into()
    };
    Ok(format!(
        "\"bytes\":{},\"ends\":{},\"head\":{{\"sequence\":{},\"checksum\":{}}},\"replay\":{now},\"every\":{every}",
        quote(&hex(&bytes)),
        list(ends, |end| end.to_string()),
        head.sequence,
        head.checksum
    ))
}
