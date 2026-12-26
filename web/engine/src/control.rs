//! The control plane, for the website: one release from proposal to receipt, one stop for a whole
//! fleet, and how much an agent may do by itself. Every permit, receipt, vote count, refund and
//! refusal in a reply is the reference crate's own.
#![forbid(unsafe_code)]

mod ask;
mod fleet;
mod leash;
mod mailbox;
mod trip;

fn main() {
    mailbox::serve(|request| {
        ask::answer(request, |op, ask| match op {
            "trip" => trip::trip(ask),
            "fleet" => fleet::fleet(ask),
            "leash" => leash::leash(ask),
            other => ask::no_such(other),
        })
    });
}
