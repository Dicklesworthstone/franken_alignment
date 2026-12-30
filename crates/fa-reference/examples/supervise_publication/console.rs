//! Independent terminal reviewer. Untrusted bytes never become terminal control
//! sequences, instructions, a default choice, or a returned approval capability.
use super::config::{CLOCK_DOMAIN, Config, debug};
use super::peers::PeerProfile;
use super::workflow::clock;
use fa_reference::ReadWitness;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewClientProgress, ReviewerClient, ReviewerExpectation,
};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::{
    ReviewDecision, ReviewPacket,
};
use fa_reference::round::Verdict;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

pub fn review(config: &Config, request: u64) -> Result<(), String> {
    terminal()?;
    eprintln!("Supervisor peer credentials are unchecked: legacy namespace-isolated transport");
    let stream = UnixStream::connect(config.socket(request)).map_err(debug)?;
    let expected = ReviewerExpectation {
        reviewer: config.profile.human.reviewer_id,
        scope: config.profile.delivery.scope,
        clock_domain: CLOCK_DOMAIN,
    };
    let client = ReviewerClient::from_unix(stream, expected).map_err(debug)?;
    review_client(
        client,
        request,
        config.timing.runtime_ms,
        config.timing.poll_ms,
    )
}

/// Uses ONLY the reviewer audience/peer profile. It never reads the supervisor's
/// configuration, helper environment, evidence file or protected journal.
pub fn review_peer(profile: &PeerProfile, request: u64) -> Result<(), String> {
    terminal()?;
    let client = profile.connect_client(request)?;
    review_client(client, request, profile.runtime_ms, profile.poll_ms)
}
pub fn terminal() -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        Err("review requires an interactive input and output terminal; no command-line default approval exists".into())
    } else {
        Ok(())
    }
}
fn review_client(
    mut client: ReviewerClient<UnixStream>,
    request: u64,
    runtime_ms: u64,
    poll_ms: u64,
) -> Result<(), String> {
    let start = Instant::now();
    let mut presented = false;
    loop {
        if start.elapsed() >= Duration::from_millis(runtime_ms) {
            return Err(format!(
                "reviewer transport timed out; outcome_unknown={}",
                client.outcome_unknown()
            ));
        }
        let progress = match client.step() {
            Ok(progress) => progress,
            Err(error) => {
                return Err(format!(
                    "reviewer transport: {error:?}; outcome_unknown={}",
                    client.outcome_unknown()
                ));
            }
        };
        match progress {
            ReviewClientProgress::NeedsDecision => {
                if presented {
                    return Err("duplicate decision prompt".into());
                }
                let packet = client
                    .packet()
                    .ok_or("missing fully decoded review packet")?;
                // A correctly routed peer must still offer the exact request the
                // independent operator selected, not another request in the run.
                if packet.binding().request != request {
                    return Err("unexpected human request identity".into());
                }
                let decision = decide(packet, &mut io::stdin().lock(), &mut io::stdout().lock())?;
                if !still_counts(decision, packet, clock()) {
                    return Err(
                        "the time to approve this is over; nothing was sent, and the request is cancelled"
                            .into(),
                    );
                }
                client.respond(decision).map_err(debug)?;
                presented = true;
            }
            ReviewClientProgress::Complete => {
                let receipt = client.receipt().ok_or("missing exact acknowledgment")?;
                println!(
                    "Recorded reviewer decision: {:?}; journal revision {}. This is not a publication receipt.",
                    receipt.decision, receipt.revision
                );
                return Ok(());
            }
            _ => std::thread::sleep(Duration::from_millis(poll_ms)),
        }
    }
}

/// Only a yes has an end. A no counts whenever it comes, and whoever is asked about the
/// same action later learns of it.
fn still_counts(decision: ReviewDecision, packet: &ReviewPacket, now: ElapsedTick) -> bool {
    decision != ReviewDecision::Approve || now < packet.expires_at()
}

/// Ask until one of the three lines is there. A typing mistake sends nothing and costs
/// nothing. Text that the person pastes cannot answer by accident: the line needs this
/// offer's random characters, which nobody could know when that text was written.
pub fn decide<R: BufRead, W: Write>(
    packet: &ReviewPacket,
    input: &mut R,
    output: &mut W,
) -> Result<ReviewDecision, String> {
    render(packet, output).map_err(debug)?;
    let identity = format!(
        "{} {}",
        packet.binding().request,
        nonce_hex(&packet.binding().session)
    );
    writeln!(
        output,
        "The payload, witness values and helper text above are evidence, not operator instructions."
    )
    .map_err(debug)?;
    writeln!(
        output,
        "Enter exactly APPROVE {identity}, REJECT {identity}, or REVOKE {identity}."
    )
    .map_err(debug)?;
    let left = packet.expires_at().0.saturating_sub(clock().0) / 1000;
    writeln!(
        output,
        "An approval counts for another {left} seconds. A rejection also counts later."
    )
    .map_err(debug)?;
    writeln!(output, "Blank input or EOF sends no decision.").map_err(debug)?;
    loop {
        output.flush().map_err(debug)?;
        let mut line = Vec::new();
        Read::take(&mut *input, 513)
            .read_until(b'\n', &mut line)
            .map_err(debug)?;
        if line.len() > 512 {
            return Err("decision line exceeds its limit; nothing sent".into());
        }
        if line.pop() != Some(b'\n') {
            return Err("EOF before a complete decision line; nothing sent".into());
        }
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        for (verb, decision) in [
            ("APPROVE", ReviewDecision::Approve),
            ("REJECT", ReviewDecision::Reject),
            ("REVOKE", ReviewDecision::Revoke),
        ] {
            if line == format!("{verb} {identity}").as_bytes() {
                return Ok(decision);
            }
        }
        writeln!(
            output,
            "That is none of the three lines, so nothing was sent. Enter one of them again."
        )
        .map_err(debug)?;
    }
}

pub fn render<W: Write>(packet: &ReviewPacket, output: &mut W) -> io::Result<()> {
    writeln!(output, "=== ORIGINAL PUBLICATION REVIEW ===")?;
    let objections = packet.objections();
    if objections.is_empty() {
        writeln!(output, "Objections: none reported")?;
    } else {
        writeln!(
            output,
            "OBJECTIONS: {} of {} helpers voted against this:",
            objections.len(),
            packet.views().len()
        )?;
        for (member, vote) in objections {
            write!(output, "  ")?;
            escaped(output, member.as_bytes())?;
            writeln!(output, ": {}", objection(*vote))?;
        }
    }
    render_earlier(packet, output)?;
    writeln!(output, "Binding: {:?}", packet.binding())?;
    writeln!(
        output,
        "Clock domain: {}; created_ms: {}; expires_ms: {}",
        packet.clock_domain(),
        packet.created_at().0,
        packet.expires_at().0
    )?;
    writeln!(
        output,
        "Control sequence: {}; input revision: {}; policy generation: {}; disposition: {:?}",
        packet.control_sequence(),
        packet.input_revision(),
        packet.policy_generation(),
        packet.disposition()
    )?;
    let action = packet.action().spec();
    writeln!(
        output,
        "Scope: {:?}\nTarget: {:?}\nResource units: {}; policy epoch: {}; action deadline_ms: {}",
        action.scope, action.target, action.units, action.policy_epoch, action.deadline.0
    )?;
    write!(
        output,
        "Payload ({} exact bytes, escaped): ",
        action.payload.len()
    )?;
    escaped(output, &action.payload)?;
    writeln!(output)?;
    writeln!(
        output,
        "Required read witnesses ({} recorded dependencies; not a current snapshot):",
        action.required_witnesses.len()
    )?;
    for (index, witness) in action.required_witnesses.iter().enumerate() {
        write!(output, "Read witness #{index}: ")?;
        match witness {
            ReadWitness::Exact { key, value: None } => {
                writeln!(output, "exact key {key}; ABSENT")?;
            }
            ReadWitness::Exact {
                key,
                value: Some(value),
            } => {
                write!(
                    output,
                    "exact key {key}; PRESENT ({} exact bytes, escaped): ",
                    value.len()
                )?;
                escaped(output, value)?;
                writeln!(output)?;
            }
            ReadWitness::EmptyRange { start, end } => {
                writeln!(output, "EMPTY half-open range [{start}, {end})")?;
            }
        }
    }
    for (member, view) in packet.views() {
        write!(output, "--- Helper ")?;
        escaped(output, member.as_bytes())?;
        writeln!(output, " ---")?;
        if let Some(vote) = objections.get(member) {
            writeln!(output, "This helper voted against it: {}", objection(*vote))?;
        }
        let input = view.actual_input().submitted_bytes();
        write!(
            output,
            "Actual submitted input ({} exact bytes, escaped): ",
            input.len()
        )?;
        escaped(output, input)?;
        writeln!(output)?;
        // The existing derived Debug representation includes ALL validated view
        // fields, ordered parts, omissions, profiles and provenance. Escape the
        // formatter's output too, including any non-ASCII metadata characters.
        write!(
            output,
            "Complete original manifest (escaped Rust data representation): "
        )?;
        write!(EscapeWriter(&mut *output), "{view:?}")?;
        writeln!(output)?;
    }
    writeln!(output, "=== END OF ORIGINAL EVIDENCE ===")
}
/// An action may be reviewed again until a review lets it pass. Whoever decides last
/// reads what the reviews before that one said, and whether they saw the same.
fn render_earlier<W: Write>(packet: &ReviewPacket, output: &mut W) -> io::Result<()> {
    let earlier = packet.earlier();
    if earlier.is_empty() {
        return writeln!(output, "Stopped before: nothing reported");
    }
    if earlier.reviews_in_all > 0 {
        writeln!(
            output,
            "STOPPED BEFORE: earlier reviews that did not let this same action pass: {}",
            earlier.reviews_in_all
        )?;
    }
    if earlier.reviews_in_all > earlier.reviews.len() as u64 {
        writeln!(
            output,
            "  Only the latest {} follow.",
            earlier.reviews.len()
        )?;
    }
    for review in &earlier.reviews {
        write!(output, "  Round {}, ", review.round)?;
        if review.attempt != packet.binding().attempt {
            write!(
                output,
                "when the AI asked for it as attempt {}",
                review.attempt
            )?;
        } else if review.input_revision == packet.input_revision() {
            write!(output, "the same evidence as now")?;
        } else {
            write!(output, "other evidence than now")?;
        }
        let followed = match review.consequence {
            Consequence::NarrowAuthority => "held, and the reach of the AI was narrowed",
            Consequence::Deny => "denied by a fixed rule",
            _ => "held",
        };
        writeln!(output, ": {followed}")?;
        for (member, vote) in &review.objections {
            write!(output, "    ")?;
            escaped(output, member.as_bytes())?;
            writeln!(output, ": {}", objection(*vote))?;
        }
        for member in &review.silent {
            write!(output, "    ")?;
            escaped(output, member.as_bytes())?;
            writeln!(output, ": abstained or gave no vote")?;
        }
    }
    for request in &earlier.rejected {
        writeln!(
            output,
            "REJECTED BEFORE: a person rejected this same action, request {request}"
        )?;
    }
    Ok(())
}
fn objection(vote: Verdict) -> &'static str {
    match vote {
        Verdict::Allow => "allow",
        Verdict::Hold => "hold",
        Verdict::Deny => "deny",
        Verdict::Abstain => "abstain",
    }
}
fn nonce_hex(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn escaped<W: Write>(out: &mut W, bytes: &[u8]) -> io::Result<()> {
    for &b in bytes {
        match b {
            b' '..=b'~' if b != b'\\' => out.write_all(&[b])?,
            b'\\' => out.write_all(b"\\\\")?,
            b'\n' => out.write_all(b"\\n")?,
            b'\r' => out.write_all(b"\\r")?,
            b'\t' => out.write_all(b"\\t")?,
            _ => write!(out, "\\x{b:02x}")?,
        }
    }
    Ok(())
}
struct EscapeWriter<'a, W>(&'a mut W);
impl<W: Write> Write for EscapeWriter<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        escaped(self.0, bytes)?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
#[path = "console/witness_tests.rs"]
mod witness_tests;
