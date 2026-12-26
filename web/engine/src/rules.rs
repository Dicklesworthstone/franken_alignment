//! The rules, for the website: approvals and budgets, sealed votes, routes, evidence and the journal.
//! One question in, one reply out. Every verdict in a reply is the reference crate's own.
#![forbid(unsafe_code)]

mod api;
mod ask;
mod journal;
mod mailbox;

fn main() {
    mailbox::serve(|request| ask::answer(request, api::answer));
}
