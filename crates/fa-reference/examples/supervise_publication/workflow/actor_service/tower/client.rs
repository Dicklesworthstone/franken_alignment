//! Finite actor and separately configured operator Tower document exchanges.
//! Replies remain observations. This client does not infer execution, rewrite
//! proposals, select another key, reconnect, resend or grant a capability.

use super::super::operator::Settings as OperatorSettings;
use super::super::{Duration, Instant, Profile, debug, pause};
use crate::config::read_regular;
use fa_reference::action::Scope;
use fa_reference::action::consequence::oversight::actor_peer::PeerPolicy;
use fa_reference::action::consequence::oversight::actor_wire::client::{
    CLIENT_IO_CHUNK, MAX_CLIENT_IO_BYTES, MAX_CLIENT_IO_CALLS,
};
use fa_reference::round::review::andon::AndonBudget;
use fa_reference::strict_json::{self, Json, Limits};
use fa_reference::tower::publication::MAX_PUBLICATION_RESPONSE_BYTES;
use fa_reference::tower::{
    ENVELOPE_FIELDS, MAX_REQUEST_BYTES, MAX_REQUEST_STRING_BYTES, RESPONSE_SCHEMA, ReadArguments,
    TowerRequest, Verb, decode_request, encode_request,
};
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

#[path = "client/abandonment.rs"]
mod abandonment;
#[path = "client/andon_window.rs"]
mod andon_window;
#[path = "client/cancellation.rs"]
mod cancellation;
#[path = "client/convening.rs"]
mod convening;
#[path = "client/cost.rs"]
mod cost;
#[path = "client/credibility_promotion.rs"]
mod credibility_promotion;
#[path = "client/fence.rs"]
mod fence;
#[path = "client/governance_findings.rs"]
mod governance_findings;
#[path = "client/governance_ledger.rs"]
mod governance_ledger;
#[path = "client/hold_diagnosis.rs"]
mod hold_diagnosis;
#[path = "client/journal_tail.rs"]
mod journal_tail;
#[path = "client/journal_tail_validation.rs"]
mod journal_tail_validation;
#[path = "client/mediation_verification.rs"]
mod mediation_verification;
#[path = "client/narrowing.rs"]
mod narrowing;
#[path = "client/operator_capabilities.rs"]
mod operator_capabilities;
#[path = "client/policy_promotion.rs"]
mod policy_promotion;
#[path = "client/policy_replay.rs"]
mod policy_replay;
#[path = "client/refinement_explanation.rs"]
mod refinement_explanation;
#[path = "client/request_history.rs"]
mod request_history;
#[path = "client/resolution.rs"]
mod resolution;
#[path = "client/review_explanation.rs"]
mod review_explanation;
#[path = "client/situation.rs"]
mod situation;
#[path = "client/stream_reset.rs"]
mod stream_reset;
#[path = "client/topology_control.rs"]
mod topology_control;

const MAX_DOCUMENTS: usize = 64;
const MAX_REPLY_BYTES: usize = MAX_PUBLICATION_RESPONSE_BYTES;
// Complete policy reports repeat canonical decimal strings and trace objects.
// Their densest repeated arrays require at least four wire bytes per item;
// this allowance covers the original 1 MiB response without unbounded parsing.
// Other operations retain the smaller existing parser-work allowance.
const MAX_POLICY_REPLAY_REPLY_ITEMS: usize = MAX_REPLY_BYTES / 4;
// Completed congress reports have their own finite allowance. Ordinary
// admission explanations keep the original smaller parser-work bound.
const MAX_REVIEW_EXPLANATION_REPLY_ITEMS: usize = MAX_REPLY_BYTES / 4;
// A native Stop may account for every admitted attempt in one receipt.
const MAX_FENCE_REPLY_ITEMS: usize = MAX_REPLY_BYTES / 4;
// A target-ceiling plan may describe the entire original native ceiling; a
// receipt may cancel every outside undispatched attempt in one transition.
const MAX_NARROWING_REPLY_ITEMS: usize = MAX_REPLY_BYTES / 4;
// One original policy transition may cancel every undispatched attempt. Its
// closed response has no policy literals or unbounded report/case collection.
const MAX_POLICY_PROMOTION_REPLY_ITEMS: usize = 4096 + 4 * fa_reference::action::MAX_ATTEMPTS;
// Request history may contain every completed review in the admitted native
// journal, including one complete follow-up request per row. Its work remains
// bounded independently from numerical congress explanation.
const MAX_REQUEST_HISTORY_REPLY_ITEMS: usize = MAX_REPLY_BYTES / 4;
const USAGE: &str = "tower-exchange ACTOR_PROFILE TOWER_REQUEST_JSON [TOWER_REQUEST_JSON ...] (at most 64 documents; no automatic poll or resend)";
const OPERATOR_USAGE: &str = "tower-operator-exchange OPERATOR_PROFILE TOWER_REQUEST_JSON [TOWER_REQUEST_JSON ...] (at most 64 documents; no automatic page following or resend)";

struct Prepared {
    request: TowerRequest,
    frame: Vec<u8>,
}

fn request_paths<'a>(
    args: &'a [String],
    command: &str,
    usage: &str,
) -> Result<Vec<&'a Path>, String> {
    if !(3..=MAX_DOCUMENTS + 2).contains(&args.len())
        || args[0] != command
        || args[1..]
            .iter()
            .any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(usage.into());
    }
    Ok(args[2..].iter().map(Path::new).collect())
}

/// Send one request already read from command-line words. The profile chosen by
/// the caller supplies the endpoint and its bounds, exactly as for files.
pub(crate) fn request_command(
    operator: bool,
    profile: &Path,
    request: TowerRequest,
    output: &mut impl Write,
) -> Result<(), String> {
    let started = Instant::now();
    if operator {
        let settings = OperatorSettings::read(profile)?;
        exchange_requests(
            Endpoint::operator(&settings),
            [Ok(request)],
            output,
            started,
            || settings.check_directory(),
        )
    } else {
        let profile = Profile::read(profile)?;
        exchange_requests(
            Endpoint::actor(&profile),
            [Ok(request)],
            output,
            started,
            || profile.check_directory(),
        )
    }
}

pub(crate) fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let paths = request_paths(args, "tower-exchange", USAGE)?;
    let started = Instant::now();
    // This public connection profile is the only configuration read here. No
    // supervisor, evidence source, journal, helper or reviewer file is opened.
    let profile = Profile::read(Path::new(&args[1]))?;
    exchange(&profile, &paths, output, started)
}

/// The operator connection profile supplies only endpoint identity and bounds.
/// Neither its disclosure declarations nor this command create a server grant.
/// Each explicit document is forwarded unchanged in meaning, with no automatic
/// continuation, policy query, proposal, retry or interpretation of permission.
pub(crate) fn operator_command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let paths = request_paths(args, "tower-operator-exchange", OPERATOR_USAGE)?;
    let started = Instant::now();
    let settings = OperatorSettings::read(Path::new(&args[1]))?;
    exchange_endpoint(
        Endpoint::operator(&settings),
        &paths,
        output,
        started,
        || settings.check_directory(),
    )
}

/// Enumerate one native historical situation capture within the caller's
/// explicit page allowance and the original transport and server grants.
pub(crate) fn situation_command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    situation::command(args, output)
}

/// Read original journal captures, optionally following an explicit finite count.
pub(crate) fn journal_tail_command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    journal_tail::command(args, output)
}

pub(crate) fn policy_replay_command(
    args: &[String],
    output: &mut impl Write,
) -> Result<(), String> {
    policy_replay::command(args, output)
}

/// Shared transport and response-correlation parameters. An operator profile is
/// never converted into an actor profile, given an invented request key or used
/// as TowerAccess.
#[derive(Clone, Copy)]
struct Endpoint<'a> {
    socket: &'a Path,
    supervisor: PeerPolicy,
    scope: Scope,
    operator: bool,
    tail_events_per_page: Option<usize>,
    request_history_limits: Option<(usize, usize)>,
    andon_window_budget: Option<AndonBudget>,
    mediation_checker_edge_budget: Option<usize>,
    exchanges: u64,
    runtime_ms: u64,
    poll_ms: u64,
}

impl<'a> Endpoint<'a> {
    fn actor(profile: &'a Profile) -> Self {
        Self {
            socket: &profile.socket,
            supervisor: profile.supervisor,
            scope: profile.scope,
            operator: false,
            tail_events_per_page: None,
            request_history_limits: None,
            andon_window_budget: None,
            mediation_checker_edge_budget: None,
            exchanges: profile.exchanges,
            runtime_ms: profile.runtime_ms,
            poll_ms: profile.poll_ms,
        }
    }

    fn operator(settings: &'a OperatorSettings) -> Self {
        Self {
            socket: &settings.socket,
            supervisor: settings.supervisor,
            scope: settings.scope,
            operator: true,
            tail_events_per_page: settings
                .journal_tail
                .as_ref()
                .map(|selected| selected.events_per_page),
            request_history_limits: settings
                .request_history
                .as_ref()
                .map(|selected| (selected.max_history_events, selected.max_reviews)),
            andon_window_budget: settings
                .andon_window
                .as_ref()
                .map(|selected| selected.budget),
            mediation_checker_edge_budget: settings
                .mediation_verification
                .as_ref()
                .map(|selected| selected.checker_edge_budget),
            exchanges: settings.exchange_limit,
            runtime_ms: settings.runtime_ms,
            poll_ms: settings.poll_ms,
        }
    }
}

fn exchange(
    profile: &Profile,
    paths: &[&Path],
    output: &mut impl Write,
    started: Instant,
) -> Result<(), String> {
    exchange_endpoint(Endpoint::actor(profile), paths, output, started, || {
        profile.check_directory()
    })
}

fn exchange_endpoint(
    endpoint: Endpoint<'_>,
    paths: &[&Path],
    output: &mut impl Write,
    started: Instant,
    check_directory: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    // Files are opened one at a time inside the budget, never all at once here.
    let requests = paths.iter().map(|path| {
        decode_request(&read_regular(path, MAX_REQUEST_BYTES)?)
            .map_err(|_| "invalid bounded Tower request document".to_owned())
    });
    exchange_requests(endpoint, requests, output, started, check_directory)
}

fn exchange_requests(
    endpoint: Endpoint<'_>,
    requests: impl IntoIterator<Item = Result<TowerRequest, String>, IntoIter: ExactSizeIterator>,
    output: &mut impl Write,
    started: Instant,
    check_directory: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let mut requests = requests.into_iter();
    let count = requests.len();
    if count == 0 || count > MAX_DOCUMENTS || count as u64 > endpoint.exchanges {
        return Err("Tower document sequence exceeds its original exchange allowance".into());
    }
    let mut budget = Budget::new(&endpoint, started);
    let mut documents = Vec::with_capacity(count);
    // Validate and freeze the WHOLE sequence before connecting. A malformed
    // later file cannot follow a successfully submitted earlier effect.
    loop {
        budget.check()?;
        let Some(request) = requests.next() else {
            break;
        };
        let request = request?;
        policy_promotion::check_request(&request, endpoint.scope)?;
        stream_reset::check_request(&request, endpoint.scope)?;
        topology_control::check_request(&request, endpoint.scope, endpoint.operator)?;
        mediation_verification::check_request(&request, endpoint.scope)?;
        credibility_promotion::check_request(&request, endpoint.scope)?;
        andon_window::check_request(&request, endpoint.scope, endpoint.andon_window_budget)?;
        let frame = request_frame(&request)?;
        documents.push(Prepared { request, frame });
    }
    let mut socket = connect_endpoint(endpoint, &budget, check_directory)?;
    let mut tail_sequence =
        journal_tail_validation::Sequence::new(endpoint.scope, endpoint.tail_events_per_page);
    for document in documents {
        budget.write_frame(&mut socket, &document.frame)?;
        let response = budget.read_frame(&mut socket)?;
        let parsed = parse_response(&response, &document.request)?;
        tail_sequence.accept(&parsed, &document.request)?;
        request_history::check_profile(
            &parsed,
            &document.request,
            endpoint.scope,
            endpoint.request_history_limits,
        )?;
        narrowing::check_profile(&parsed, &document.request, endpoint.scope)?;
        stream_reset::check_profile(&parsed, &document.request, endpoint.scope)?;
        topology_control::check_profile(&parsed, &document.request, endpoint.scope)?;
        convening::check_profile(&parsed, &document.request, endpoint.scope)?;
        policy_promotion::check_profile(&parsed, &document.request, endpoint.scope)?;
        credibility_promotion::check_profile(&parsed, &document.request, endpoint.scope)?;
        andon_window::check_profile(
            &parsed,
            &document.request,
            endpoint.scope,
            endpoint.andon_window_budget,
        )?;
        operator_capabilities::check_profile(&parsed, &document.request, endpoint.scope)?;
        cost::check_profile(&parsed, &document.request, endpoint.scope)?;
        mediation_verification::check_profile(
            &parsed,
            &document.request,
            endpoint.scope,
            endpoint.mediation_checker_edge_budget,
        )?;
        governance_ledger::check_profile(&parsed, &document.request, endpoint.scope)?;
        governance_findings::check_profile(&parsed, &document.request, endpoint.scope)?;
        emit_response(&response, output, &budget)?;
    }
    Ok(())
}

fn request_frame(request: &TowerRequest) -> Result<Vec<u8>, String> {
    let mut frame = encode_request(request)
        .map_err(|_| "Tower request could not be canonically framed".to_owned())?
        .into_bytes();
    // Canonicalization changes only JSON spelling, never request identity,
    // proposal bytes or integers. A pretty-printed file becomes one frame.
    frame.push(b'\n');
    Ok(frame)
}

fn connect_endpoint(
    endpoint: Endpoint<'_>,
    budget: &Budget,
    check_directory: impl FnOnce() -> Result<(), String>,
) -> Result<UnixStream, String> {
    budget.check()?;
    check_directory()?;
    let socket = UnixStream::connect(endpoint.socket)
        .map_err(|error| format!("Tower connection failed: {error}; no request was sent"))?;
    // Check this connected server before writing or reading ANY protocol data.
    endpoint.supervisor.verify(&socket).map_err(debug)?;
    socket.set_nonblocking(true).map_err(debug)?;
    budget.check()?;
    Ok(socket)
}

fn emit_response(response: &[u8], output: &mut impl Write, budget: &Budget) -> Result<(), String> {
    budget.check()?;
    // Emit each original complete reply without interpreting Unknown,
    // Pending, denial or a successful intake as execution or permission.
    output
        .write_all(response)
        .and_then(|()| output.write_all(b"\n"))
        .and_then(|()| output.flush())
        .map_err(|error| format!(
            "Tower response received, output failed: {error}; no later request or retry was sent"
        ))?;
    budget.check()
}

struct Budget {
    started: Instant,
    wall: Duration,
    poll_ms: u64,
    calls: u64,
    written: u64,
    read: u64,
}

impl Budget {
    fn new(endpoint: &Endpoint<'_>, started: Instant) -> Self {
        Self {
            started,
            wall: Duration::from_millis(endpoint.runtime_ms),
            poll_ms: endpoint.poll_ms,
            calls: 0,
            written: 0,
            read: 0,
        }
    }

    fn check(&self) -> Result<(), String> {
        if self.started.elapsed() >= self.wall {
            return Err("Tower exchange deadline exceeded; retain original request identity; no reconnect or resend".into());
        }
        Ok(())
    }

    fn call(&mut self) -> Result<(), String> {
        self.check()?;
        if self.calls == MAX_CLIENT_IO_CALLS {
            return Err("Tower exchange I/O allowance exhausted; no reconnect or resend".into());
        }
        self.calls += 1;
        Ok(())
    }

    fn blocked(&self) -> Result<(), String> {
        self.check()?;
        pause(self.poll_ms);
        self.check()
    }

    fn write_frame(&mut self, socket: &mut impl Write, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() as u64 > MAX_CLIENT_IO_BYTES - self.written {
            return Err("Tower exchange write allowance exhausted; no reconnect or resend".into());
        }
        let mut sent = 0;
        while sent != bytes.len() {
            self.call()?;
            let end = sent.saturating_add(CLIENT_IO_CHUNK).min(bytes.len());
            match socket.write(&bytes[sent..end]) {
                Ok(0) => {
                    return Err(
                        "Tower request write stopped; request may have reached peer; no resend"
                            .into(),
                    );
                }
                Ok(count) if count <= end - sent => {
                    sent += count;
                    self.written += count as u64;
                }
                Ok(_) => return Err("Tower writer violated its byte bound; no resend".into()),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => self.blocked()?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    return Err(format!(
                        "Tower request write failed: {error}; request may have reached peer; no resend"
                    ));
                }
            }
        }
        loop {
            self.call()?;
            match socket.flush() {
                Ok(()) => return self.check(),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => self.blocked()?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    return Err(format!(
                        "Tower request flush failed: {error}; request may have reached peer; no resend"
                    ));
                }
            }
        }
    }

    fn read_frame(&mut self, socket: &mut impl Read) -> Result<Vec<u8>, String> {
        let mut response = Vec::new();
        let mut buffer = [0_u8; CLIENT_IO_CHUNK];
        loop {
            self.call()?;
            if self.read == MAX_CLIENT_IO_BYTES {
                return Err(
                    "Tower exchange read allowance exhausted; no reconnect or resend".into(),
                );
            }
            let allowed = usize::try_from(MAX_CLIENT_IO_BYTES - self.read)
                .unwrap_or(usize::MAX)
                .min(buffer.len());
            match socket.read(&mut buffer[..allowed]) {
                Ok(0) => {
                    return Err(
                        "Tower peer closed before a complete response; no reconnect or resend"
                            .into(),
                    );
                }
                Ok(count) if count <= allowed => {
                    self.read += count as u64;
                    self.check()?;
                    let bytes = &buffer[..count];
                    let newline = bytes.iter().position(|byte| *byte == b'\n');
                    let payload = newline.unwrap_or(count);
                    if response.len().saturating_add(payload) > MAX_REPLY_BYTES {
                        return Err(
                            "Tower response exceeds its byte bound; no reconnect or resend".into(),
                        );
                    }
                    response.extend_from_slice(&bytes[..payload]);
                    if let Some(index) = newline {
                        if index + 1 != count {
                            return Err("Tower peer supplied an unsolicited response suffix; no later request was sent".into());
                        }
                        return Ok(response);
                    }
                }
                Ok(_) => return Err("Tower reader violated its byte bound; no resend".into()),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => self.blocked()?,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    return Err(format!(
                        "Tower response read failed: {error}; no reconnect or resend"
                    ));
                }
            }
        }
    }
}

// Correlation and bounded syntax only. We deliberately do not reconstruct a
// public Knowledge, native ticket, signed profile or authority from this data.
#[cfg(test)]
fn validate_response(bytes: &[u8], request: &TowerRequest) -> Result<(), String> {
    parse_response(bytes, request).map(|_| ())
}

fn parse_response(bytes: &[u8], request: &TowerRequest) -> Result<Json, String> {
    let invalid =
        || "invalid or unbound Tower response; no later request or retry was sent".to_owned();
    let parsed = strict_json::parse(
        bytes,
        Limits {
            max_bytes: MAX_REPLY_BYTES,
            max_depth: 16,
            max_items: if request.verb == Verb::PolicyReplay {
                MAX_POLICY_REPLAY_REPLY_ITEMS
            } else if review_explanation::selected_round(request).is_some() {
                MAX_REVIEW_EXPLANATION_REPLY_ITEMS
            } else if request.verb == Verb::Fence {
                MAX_FENCE_REPLY_ITEMS
            } else if matches!(
                &request.arguments,
                ReadArguments::NarrowingNext { .. }
                    | ReadArguments::Narrow { .. }
                    | ReadArguments::StreamResetNext { .. }
                    | ReadArguments::StreamReset { .. }
                    | ReadArguments::TopologyNext { .. }
                    | ReadArguments::TopologyControl { .. }
            ) {
                MAX_NARROWING_REPLY_ITEMS
            } else if matches!(
                &request.arguments,
                ReadArguments::PolicyPromotionNext { .. }
                    | ReadArguments::Promote { .. }
                    | ReadArguments::CredibilityPromotionNext { .. }
                    | ReadArguments::PromoteCredibility { .. }
            ) {
                MAX_POLICY_PROMOTION_REPLY_ITEMS
            } else if request.verb == Verb::Related {
                MAX_REQUEST_HISTORY_REPLY_ITEMS
            } else if matches!(request.verb, Verb::Ledger | Verb::Findings | Verb::Cost) {
                // Complete bounded member/window accounting fits the original
                // response ceiling; no implicit paging or omission is allowed.
                MAX_REPLY_BYTES / 4
            } else {
                4096
            },
            max_string_bytes: MAX_REQUEST_STRING_BYTES,
        },
    )
    .map_err(|_| invalid())?;
    let root = parsed.as_object().ok_or_else(invalid)?;
    if root.len() != 2 || !root.contains_key("envelope") || !root.contains_key("result") {
        return Err(invalid());
    }
    let envelope = root
        .get("envelope")
        .and_then(Json::as_object)
        .ok_or_else(invalid)?;
    if envelope.len() != ENVELOPE_FIELDS.len()
        || ENVELOPE_FIELDS
            .iter()
            .any(|name| !envelope.contains_key(*name))
        || envelope.get("schema_version").and_then(Json::as_str) != Some(RESPONSE_SCHEMA)
        || envelope.get("operation_id").and_then(Json::as_str)
            != Some(request.operation_id.as_str())
        || envelope.get("address").and_then(Json::as_str)
            != Some(request.address.canonical_string().as_str())
        || !matches!(
            envelope.get("status").and_then(Json::as_str),
            Some("ok" | "error")
        )
    {
        return Err(invalid());
    }
    match (envelope.get("idempotency_key"), &request.idempotency_key) {
        (Some(Json::Null), None) => {}
        (Some(Json::String(actual)), Some(expected)) if actual == expected => {}
        _ => return Err(invalid()),
    }
    let result = root
        .get("result")
        .and_then(Json::as_object)
        .ok_or_else(invalid)?;
    if result.len() != 2 || !result.contains_key("value") {
        return Err(invalid());
    }
    match (result.get("kind").and_then(Json::as_str), request.verb) {
        (Some("refused"), _) => {
            if !topology_control::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !stream_reset::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !policy_promotion::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !credibility_promotion::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !andon_window::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !operator_capabilities::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !governance_ledger::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) || !mediation_verification::refused_matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("publication-request"), Verb::Propose | Verb::Get)
            if !topology_control::selected(request) => {}
        (Some("precheck"), Verb::Precheck) => {}
        (Some("capabilities"), Verb::Capabilities)
            if matches!(&request.arguments, ReadArguments::Capabilities { .. }) => {}
        (Some("operator-capabilities"), Verb::Capabilities) => {
            if !operator_capabilities::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("situation"), Verb::Situation) => {}
        (Some("mediation-verification"), Verb::Verify) => {
            if !mediation_verification::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("cost"), Verb::Cost) => {
            if !cost::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("governance-ledger"), Verb::Ledger) => {
            if !governance_ledger::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("governance-findings"), Verb::Findings) => {
            if !governance_findings::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("request-history"), Verb::Related) => {
            if !request_history::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("journal-tail"), Verb::Tail) => {
            if !journal_tail::matches(&parsed, request)
                || !journal_tail_validation::matches(
                    result.get("value").ok_or_else(invalid)?,
                    request,
                )
            {
                return Err(invalid());
            }
        }
        (Some("explanation"), Verb::Explain) if request.arguments == ReadArguments::None => {}
        (Some("review-explanation"), Verb::Explain) => {
            if !review_explanation::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("refinement-explanation"), Verb::Explain) => {
            if !refinement_explanation::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("hold-diagnosis"), Verb::WhyHeld) => {
            if !hold_diagnosis::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("cancellation-next"), Verb::Next) | (Some("cancellation"), Verb::Resolve) => {
            if !cancellation::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("abandonment-next"), Verb::Next) | (Some("abandonment"), Verb::Resolve) => {
            if !abandonment::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("resolution-next"), Verb::Next) | (Some("resolution"), Verb::Resolve) => {
            if !resolution::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("fence"), Verb::Fence) => {
            if !fence::matches(result.get("value").ok_or_else(invalid)?, request) {
                return Err(invalid());
            }
        }
        (Some("narrowing-next"), Verb::Next) | (Some("narrowing"), Verb::Narrow) => {
            if !narrowing::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("stream-reset-next"), Verb::Next) | (Some("stream-reset"), Verb::Reset) => {
            if !stream_reset::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("topology-next"), Verb::Next) | (Some("topology-control"), Verb::Propose) => {
            if !topology_control::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("convene-next"), Verb::Next) | (Some("convene"), Verb::Convene) => {
            if !convening::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("policy-promotion-next"), Verb::Next) | (Some("policy-promotion"), Verb::Promote) => {
            if !policy_promotion::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("credibility-promotion-next"), Verb::Next)
        | (Some("credibility-promotion"), Verb::Promote) => {
            if !credibility_promotion::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("andon-window-next"), Verb::Next)
        | (Some("andon-window-registration"), Verb::RegisterAndonWindow) => {
            if !andon_window::matches(
                result.get("value").ok_or_else(invalid)?,
                request,
                parsed.get("envelope").ok_or_else(invalid)?,
            ) {
                return Err(invalid());
            }
        }
        (Some("policy-replay"), Verb::PolicyReplay) => {}
        _ => return Err(invalid()),
    }
    Ok(parsed)
}

#[cfg(test)]
#[path = "client/tests.rs"]
mod tests;
