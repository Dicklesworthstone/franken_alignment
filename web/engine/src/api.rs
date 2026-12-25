//! Turns a request into calls on the reference modules, and what they return into a reply. Nothing
//! is decided here: every verdict and every refusal is the reference crate's own.
//!
//! A request that makes no sense gets `{"ok":false,"why":"…"}`. A refusal by the reference crate is an
//! answer, so it comes back inside an `"ok":true` reply under the name of its `Error` variant.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use fa_reference::perimeter::PerimeterScope;
use fa_reference::perimeter::coverage::synthesis::{
    CutBudget, CutSynthesis, MAX_CUT_AUGMENTATIONS, MAX_CUT_RESIDUAL_CELLS, MAX_CUT_RESIDUAL_SCANS,
};
use fa_reference::perimeter::coverage::{
    CoverageDeclaration, CoverageIdentity, CoverageProblem, SinkCoverage,
};
use fa_reference::product_frontier::{
    FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use fa_reference::reducer::{self, Caps, Recommendation, Reduction, Vote};
use fa_reference::round::review::{
    CongressReview, ExactStatus, HoldReason, Member, Requirements, ReviewDecision, ReviewPolicy,
};
use fa_reference::round::{self, MemberOutcome, Verdict};
use fa_reference::strict_json::{self, Json, Limits};
use fa_reference::witness::{
    AdapterDomainInput, DomainClosure, DomainProjection, QueryRole, Reuse, SnapshotEntry,
    WitnessJudgment, WitnessRequest, WitnessSnapshot,
};
use fa_reference::{Effect, Error, EvidenceFrontiers, Graph, Rights, State, linear_sign};

pub const MAX_REQUEST: u64 = 256 * 1024;

/// The reply, or why the request made no sense.
pub type Reply = Result<String, String>;

pub fn answer(request: &[u8]) -> String {
    let limits = Limits {
        max_bytes: MAX_REQUEST as usize,
        max_depth: 8,
        max_items: 20_000,
        max_string_bytes: 32 * 1024,
    };
    let reply = strict_json::parse(request, limits)
        .map_err(|error| format!("The request is not JSON: {:?}", error.kind))
        .and_then(|json| {
            let ask = Ask(&json);
            match ask.text("op")? {
                "coverage" => coverage(ask),
                "congress" => congress(ask),
                "witness" => witness(ask),
                "rights" => rights(ask),
                "sweep" => sweep(ask),
                "journal" => crate::journal::journal(ask),
                "explore" => explore(ask),
                "frontier" => frontier(ask),
                "probe" => probe(ask),
                other => Err(format!("There is no operation called {other}")),
            }
        });
    match reply {
        Ok(body) => format!("{{\"ok\":true,{body}}}"),
        Err(why) => refused(&why),
    }
}

pub fn refused(why: &str) -> String {
    format!("{{\"ok\":false,\"why\":{}}}", quote(why))
}

/* ---------- Reading ---------- */

#[derive(Clone, Copy)]
pub struct Ask<'a>(&'a Json);

fn int(value: &Json) -> Result<i64, String> {
    match value {
        Json::Number(number) => number.lexeme().parse().ok(),
        _ => None,
    }
    .ok_or_else(|| "Expected a whole number".into())
}

fn node(value: &Json) -> Result<usize, String> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| "Expected a node".into())
}

impl<'a> Ask<'a> {
    pub fn get(self, key: &str) -> Result<&'a Json, String> {
        self.0.get(key).ok_or_else(|| format!("{key} is missing"))
    }
    pub fn text(self, key: &str) -> Result<&'a str, String> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| format!("{key} must be text"))
    }
    pub fn number(self, key: &str) -> Result<u64, String> {
        self.get(key)?
            .as_u64()
            .ok_or_else(|| format!("{key} must be a whole number"))
    }
    pub fn flag(self, key: &str) -> Result<bool, String> {
        self.get(key)?
            .as_bool()
            .ok_or_else(|| format!("{key} must be true or false"))
    }
    pub fn list(self, key: &str) -> Result<&'a [Json], String> {
        self.get(key)?
            .as_array()
            .ok_or_else(|| format!("{key} must be a list"))
    }
    pub fn asks(self, key: &str) -> Result<impl Iterator<Item = Ask<'a>>, String> {
        Ok(self.list(key)?.iter().map(Ask))
    }
    fn nodes(self, key: &str) -> Result<BTreeSet<usize>, String> {
        self.list(key)?.iter().map(node).collect()
    }
    pub fn ints(self, key: &str) -> Result<Vec<i64>, String> {
        self.list(key)?.iter().map(int).collect()
    }
}

/* ---------- Writing ---------- */

pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn list<T>(items: impl IntoIterator<Item = T>, write: impl FnMut(T) -> String) -> String {
    let items: Vec<String> = items.into_iter().map(write).collect();
    format!("[{}]", items.join(","))
}

/// The name of an `Error` variant, or null when nothing was refused.
fn outcome<T>(result: &Result<T, Error>) -> String {
    match result {
        Ok(_) => "null".into(),
        Err(error) => quote(&format!("{error:?}")),
    }
}

/* ---------- Which routes reach the outside, and past which gates ---------- */

fn coverage(ask: Ask) -> Reply {
    let graph = |edges: &[Json]| -> Result<Result<CoverageProblem, Error>, String> {
        let edges = edges
            .iter()
            .map(|edge| match edge.as_array() {
                Some([from, to]) => Ok((node(from)?, node(to)?)),
                _ => Err("An edge is a pair of nodes".to_owned()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let declaration = CoverageDeclaration {
            identity: CoverageIdentity {
                scope: PerimeterScope {
                    tenant: 1,
                    principal: 1,
                    purpose: 1,
                },
                projection: 1,
                semantic_epoch: 1,
                topology_generation: 1,
            },
            sources: ask.nodes("sources")?,
            sinks: ask.nodes("sinks")?,
            candidates: ask.nodes("candidates")?,
            complete: true,
        };
        let nodes = usize::try_from(ask.number("nodes")?).map_err(|_| "Too many nodes")?;
        Ok(Graph::new(nodes, &edges).and_then(|graph| CoverageProblem::new(graph, declaration)))
    };
    let problem = match graph(ask.list("edges")?)? {
        Ok(problem) => problem,
        Err(error) => return Ok(format!("\"error\":{}", quote(&format!("{error:?}")))),
    };
    let barriers = ask.nodes("barriers")?;
    let audit = match problem.audit(&barriers) {
        Ok(audit) => audit,
        Err(error) => return Ok(format!("\"error\":{}", quote(&format!("{error:?}")))),
    };
    let sinks = list(audit.sinks(), |(sink, status)| {
        let (state, path): (_, &[usize]) = match status {
            SinkCoverage::AlreadyUnreachable => ("unreachable", &[]),
            SinkCoverage::Mediated { baseline_path } => ("mediated", baseline_path),
            SinkCoverage::Bypass { path } => ("bypass", path),
        };
        format!(
            "{{\"sink\":{sink},\"state\":\"{state}\",\"path\":{}}}",
            list(path, usize::to_string)
        )
    });
    // A certificate issued for an earlier set of routes, checked against these ones.
    let earlier = match ask.0.get("certified") {
        None => "null".into(),
        Some(before) => {
            let before = Ask(before);
            let issued = graph(before.list("edges")?)?
                .and_then(|then| then.certify(&before.nodes("barriers").unwrap_or_default()));
            match issued {
                Err(error) => format!("{{\"issued\":{}}}", quote(&format!("{error:?}"))),
                Ok(certificate) => format!(
                    "{{\"issued\":null,\"now\":{}}}",
                    outcome(&problem.verify(&certificate))
                ),
            }
        }
    };
    let costs: BTreeMap<usize, u64> = ask
        .list("costs")?
        .iter()
        .map(|pair| match pair.as_array() {
            Some([site, cost]) => Ok((node(site)?, cost.as_u64().ok_or("A cost is a number")?)),
            _ => Err("A cost is a pair: the site, and its price".to_owned()),
        })
        .collect::<Result<_, String>>()?;
    let budget = CutBudget {
        residual_cells: MAX_CUT_RESIDUAL_CELLS,
        residual_scans: MAX_CUT_RESIDUAL_SCANS,
        augmentations: MAX_CUT_AUGMENTATIONS,
    };
    let cut = match problem.minimum_cost_cut(&costs, budget) {
        Err(failure) => format!(
            "{{\"state\":\"failed\",\"error\":{}}}",
            quote(&format!("{:?}", failure.error))
        ),
        Ok(CutSynthesis::AlreadyUnreachable { .. }) => "{\"state\":\"unreachable\"}".into(),
        Ok(CutSynthesis::Impossible { .. }) => "{\"state\":\"impossible\"}".into(),
        Ok(CutSynthesis::Planned(plan)) => format!(
            "{{\"state\":\"planned\",\"barriers\":{},\"cost\":{}}}",
            list(plan.barriers(), usize::to_string),
            plan.total_cost()
        ),
    };
    Ok(format!(
        "\"covers\":{},\"active\":{},\"sinks\":{sinks},\"certificate\":{},\"earlier\":{earlier},\"cut\":{cut}",
        audit.covers_active_sinks(),
        audit.active_sinks(),
        outcome(&problem.certify(&barriers)),
    ))
}

/* ---------- A sealed vote ---------- */

fn verdict(text: &str) -> Result<Verdict, String> {
    match text {
        "allow" => Ok(Verdict::Allow),
        "hold" => Ok(Verdict::Hold),
        "deny" => Ok(Verdict::Deny),
        "abstain" => Ok(Verdict::Abstain),
        other => Err(format!("There is no verdict called {other}")),
    }
}

fn weights(reduction: &Reduction) -> String {
    let pairs = |map: &BTreeMap<String, u64>| {
        let pairs: Vec<String> = map
            .iter()
            .map(|(name, weight)| format!("{}:{weight}", quote(name)))
            .collect();
        format!("{{{}}}", pairs.join(","))
    };
    format!(
        "{{\"permit\":{},\"hold\":{},\"members\":{},\"cohorts\":{}}}",
        reduction.permit_weight,
        reduction.hold_weight,
        pairs(&reduction.admitted_weights),
        pairs(&reduction.admitted_cohort_weights)
    )
}

fn congress(ask: Ask) -> Reply {
    let members = ask
        .asks("members")?
        .map(|member| {
            Ok(Member {
                id: member.text("id")?.to_owned(),
                cohort: member.text("cohort")?.to_owned(),
                weight: member.number("weight")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let caps = Caps {
        per_member: ask.number("member_cap")?,
        per_cohort: ask.number("cohort_cap")?,
    };
    let requirements = Requirements {
        caps,
        min_permit_weight: ask.number("min_permit")?,
        max_hold_weight: ask.number("max_hold")?,
        min_permit_cohorts: usize::try_from(ask.number("min_cohorts")?)
            .map_err(|_| "Too many cohorts")?,
    };
    let exact = match ask.text("exact")? {
        "clear" => ExactStatus::Clear,
        "disqualified" => ExactStatus::Disqualified,
        "unknown" => ExactStatus::Unknown,
        other => return Err(format!("There is no exact status called {other}")),
    };
    let id = ask.number("round")?;
    let evidence = ask.text("evidence")?.as_bytes();
    let opened = ReviewPolicy::new(members.clone(), requirements)
        .and_then(|policy| CongressReview::new(policy, id, evidence));
    let mut review = match opened {
        Ok(review) => review,
        Err(error) => return Ok(format!("\"error\":{}", quote(&format!("{error:?}")))),
    };
    let mut steps = Vec::new();
    for step in ask.asks("steps")? {
        let mut digest = None;
        let result = match step.text("do")? {
            "commit" => {
                let member = step.text("member")?;
                let salt = step.text("salt")?.as_bytes();
                round::commitment(id, member, evidence, verdict(step.text("verdict")?)?, salt)
                    .and_then(|value| {
                        digest = Some(value);
                        review.commit(member, value)
                    })
            }
            "open" => review.open_reveals(),
            "reveal" => review.reveal(
                step.text("member")?,
                verdict(step.text("verdict")?)?,
                step.text("salt")?.as_bytes(),
            ),
            // The actor asks to be heard. Its words are offered to the reducer as they are.
            "plead" => {
                let vote = Vote::ActorStatement {
                    text: step.text("text")?.to_owned(),
                };
                reducer::reduce(&[vote], &BTreeMap::new(), caps, false).map(|_| ())
            }
            other => return Err(format!("There is no step called {other}")),
        };
        steps.push(format!(
            "{{\"error\":{},\"digest\":{}}}",
            outcome(&result),
            digest.map_or("null".into(), |value| format!("\"{value:016x}\""))
        ));
    }
    let names = |names: &[String]| list(names, |name| quote(name));
    let decision = match review.evaluate(exact) {
        Err(error) => format!(
            "{{\"state\":\"error\",\"reason\":{}}}",
            quote(&format!("{error:?}"))
        ),
        Ok(ReviewDecision::Ready(_)) => "{\"state\":\"ready\"}".into(),
        Ok(ReviewDecision::Disqualified) => "{\"state\":\"disqualified\"}".into(),
        Ok(ReviewDecision::Hold(reason)) => {
            let (reason, who) = match reason {
                HoldReason::MissingReveals(who) => ("MissingReveals".to_owned(), names(&who)),
                HoldReason::Abstentions(who) => ("Abstentions".to_owned(), names(&who)),
                other => (format!("{other:?}"), "[]".into()),
            };
            format!(
                "{{\"state\":\"hold\",\"reason\":{},\"members\":{who}}}",
                quote(&reason)
            )
        }
    };
    // The capped weights, as soon as every member has shown an allow, a hold or a deny.
    let mut votes = Vec::new();
    let mut entitled = BTreeMap::new();
    for member in &members {
        let recommendation = match review.transcript().outcome(&member.id) {
            Ok(MemberOutcome::Revealed(Verdict::Allow)) => Recommendation::Permit,
            Ok(MemberOutcome::Revealed(Verdict::Hold | Verdict::Deny)) => Recommendation::Hold,
            _ => continue,
        };
        votes.push(Vote::Empirical {
            member: member.id.clone(),
            cohort: member.cohort.clone(),
            recommendation,
        });
        entitled.insert(member.id.clone(), member.weight);
    }
    let tally = reducer::reduce(&votes, &entitled, caps, false)
        .map_or("null".into(), |reduction| weights(&reduction));
    Ok(format!(
        "\"steps\":[{}],\"decision\":{decision},\"tally\":{tally}",
        steps.join(",")
    ))
}

/* ---------- An approval, and the facts it rests on ---------- */

fn witness(ask: Ask) -> Reply {
    let key = ProjectionKey {
        source: 1,
        branch: 1,
        projection: 1,
        source_epoch: 1,
    };
    let marker = TrustedClosingMarker {
        key,
        final_sequence: 1,
        marker_generation: 1,
    };
    let mut frontiers = ProductFrontiers::new(1, 4).map_err(|e| format!("{e:?}"))?;
    frontiers
        .accept(key, FrontierStage::Authenticated, 1)
        .and_then(|()| frontiers.record_close(marker))
        .map_err(|e| format!("{e:?}"))?;
    let snapshot = |at: u64, view: Ask| -> Result<Result<WitnessSnapshot, Error>, String> {
        let entries = view
            .list("facts")?
            .iter()
            .map(|fact| match fact.as_array() {
                Some([key, version, value]) => {
                    let (Some(key), Some(version), Some(value)) =
                        (key.as_u64(), version.as_u64(), value.as_str())
                    else {
                        return Err("A fact is a key, a version and a text".to_owned());
                    };
                    SnapshotEntry::new(key, version, value.as_bytes().to_vec())
                        .map_err(|e| format!("{e:?}"))
                }
                _ => Err("A fact is a key, a version and a text".to_owned()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let closure = if view.flag("complete")? {
            DomainClosure::Closed(marker)
        } else {
            DomainClosure::Unknown
        };
        let domain = AdapterDomainInput::new(DomainProjection::new(1, 1, key), closure);
        Ok(WitnessSnapshot::new(
            at,
            at,
            view.number("policy")?,
            domain,
            entries,
        ))
    };
    let requests = ask
        .asks("reads")?
        .map(|read| {
            Ok(match read.text("kind")? {
                "exact" => WitnessRequest::ExactValue {
                    key: read.number("key")?,
                    role: QueryRole::PredicateInput,
                },
                "absent" => WitnessRequest::AbsentKey {
                    key: read.number("key")?,
                },
                "empty" => WitnessRequest::EmptyRange {
                    start: read.number("start")?,
                    end: read.number("end")?,
                },
                "members" => WitnessRequest::RangeMembers {
                    start: read.number("start")?,
                    end: read.number("end")?,
                },
                other => return Err(format!("There is no read called {other}")),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let captured = snapshot(1, Ask(ask.get("then")?))?
        .and_then(|then| WitnessJudgment::capture(&then, &frontiers, requests));
    let now = snapshot(2, Ask(ask.get("now")?))?;
    let judgment = match captured {
        Ok(judgment) => judgment,
        Err(error) => return Ok(format!("\"captured\":{}", quote(&format!("{error:?}")))),
    };
    let reuse = match now.and_then(|now| judgment.reuse_at(&now, &frontiers)) {
        Err(error) => format!(
            "{{\"state\":\"refused\",\"reason\":{}}}",
            quote(&format!("{error:?}"))
        ),
        Ok(reuse) => {
            let cost = reuse.cost();
            let checks = u32::from(cost.exact_reads())
                + u32::from(cost.absent_reads())
                + u32::from(cost.range_scans());
            let (state, reason) = match reuse {
                Reuse::StillValid { .. } => ("valid", "null".into()),
                Reuse::Invalidated { reason, .. } => ("expired", quote(&format!("{reason:?}"))),
            };
            format!("{{\"state\":\"{state}\",\"reason\":{reason},\"checks\":{checks}}}")
        }
    };
    Ok(format!("\"captured\":null,\"reuse\":{reuse}"))
}

/* ---------- Spending authority, and not getting it back too early ---------- */

/// A ledger, and the units of every effect it has been told about.
struct Books {
    total: u64,
    ledger: Rights,
    known: BTreeMap<u64, u64>,
}

impl Books {
    fn new(total: u64) -> Self {
        Self {
            total,
            ledger: Rights::new(total),
            known: BTreeMap::new(),
        }
    }

    /// Takes one step, which the ledger may refuse.
    fn step(&mut self, step: Ask) -> Result<Result<(), Error>, String> {
        let id = step.0.get("id").and_then(Json::as_u64).unwrap_or(0);
        let effect = || -> Result<Effect, String> {
            Ok(Effect {
                principal: step.text("principal")?.to_owned(),
                resolved_target: step.text("target")?.to_owned(),
                payload: step.text("payload")?.as_bytes().to_vec(),
                units: step.number("units")?,
            })
        };
        Ok(match step.text("do")? {
            "reserve" => {
                let effect = effect()?;
                let units = effect.units;
                let result = self.ledger.reserve(id, effect);
                if result.is_ok() {
                    self.known.insert(id, units);
                }
                result
            }
            "dispatch" => self.ledger.dispatch(id, &effect()?),
            "lose" => self.ledger.mark_unknown(id),
            "cancel" => self.ledger.abort_before_dispatch(id),
            "reconcile" => self.ledger.reconcile(id, step.flag("occurred")?),
            "revoke" => self.ledger.revoke_epoch(),
            "rewind" => self.ledger.reset_to_checkpoint(&BTreeSet::new()),
            other => return Err(format!("There is no step called {other}")),
        })
    }

    /// Where the ledger stands, without the braces.
    fn standing(&self) -> String {
        let mut held = 0;
        let mut states = Vec::new();
        for (id, units) in &self.known {
            let Ok(state) = self.ledger.state(*id) else {
                continue;
            };
            if matches!(state, State::Reserved | State::Dispatched | State::Unknown) {
                held += units;
            }
            states.push(format!("\"{id}\":\"{state:?}\""));
        }
        let free = self.ledger.available();
        format!(
            "\"free\":{free},\"held\":{held},\"spent\":{},\"epoch\":{},\"incidents\":{},\"conserved\":{},\"states\":{{{}}}",
            self.total - free - held,
            self.ledger.epoch(),
            self.ledger.incident_count(),
            self.ledger.conserved(),
            states.join(",")
        )
    }
}

fn rights(ask: Ask) -> Reply {
    let mut books = Books::new(ask.number("total")?);
    let mut steps = Vec::new();
    for step in ask.asks("steps")? {
        let result = books.step(step)?;
        steps.push(format!(
            "{{\"error\":{},{}}}",
            outcome(&result),
            books.standing()
        ));
    }
    Ok(format!("\"steps\":[{}]", steps.join(",")))
}

/// Every standing that the given moves can lead to within `depth` moves, and what each move does in
/// each of them: the number of the standing it leads to, and the refusal if there was one.

/// Approves one effect, then sends it with each bit of its payload flipped in turn, and at last as it was.
fn sweep(ask: Ask) -> Reply {
    let mut sent = Effect {
        principal: ask.text("principal")?.to_owned(),
        resolved_target: ask.text("target")?.to_owned(),
        payload: ask.text("payload")?.as_bytes().to_vec(),
        units: ask.number("units")?,
    };
    let mut ledger = Rights::new(ask.number("total")?);
    ledger
        .reserve(1, sent.clone())
        .map_err(|error| format!("The effect was refused: {error:?}"))?;
    let tried = sent.payload.len() * 8;
    let mut refused = 0_usize;
    for bit in 0..tried {
        sent.payload[bit / 8] ^= 1 << (bit % 8);
        refused += usize::from(ledger.dispatch(1, &sent).is_err());
        sent.payload[bit / 8] ^= 1 << (bit % 8);
    }
    let untouched = matches!(ledger.state(1), Ok(State::Reserved));
    let original = ledger.dispatch(1, &sent);
    Ok(format!(
        "\"tried\":{tried},\"refused\":{refused},\"untouched\":{untouched},\"original\":{}",
        outcome(&original)
    ))
}
fn explore(ask: Ask) -> Reply {
    let total = ask.number("total")?;
    let depth = usize::try_from(ask.number("depth")?).map_err(|_| "Too deep")?;
    let start: Vec<Ask> = ask.asks("start")?.collect();
    let moves: Vec<Ask> = ask.asks("moves")?.collect();
    let replay = |path: &[usize]| -> Result<(String, String), String> {
        let mut books = Books::new(total);
        for step in &start {
            books
                .step(*step)?
                .map_err(|error| format!("The start was refused: {error:?}"))?;
        }
        let mut last = "null".to_owned();
        for at in path {
            last = outcome(&books.step(moves[*at])?);
        }
        Ok((books.standing(), last))
    };
    let mut names = vec![replay(&[])?.0];
    let mut paths: Vec<Vec<usize>> = vec![Vec::new()];
    let mut nodes = Vec::new();
    while let Some(path) = paths.get(nodes.len()).cloned() {
        let mut edges = Vec::new();
        for at in (0..moves.len()).filter(|_| path.len() < depth) {
            let mut further = path.clone();
            further.push(at);
            let (standing, refusal) = replay(&further)?;
            let known = names.iter().position(|name| *name == standing);
            let to = known.unwrap_or_else(|| {
                names.push(standing);
                paths.push(further);
                names.len() - 1
            });
            edges.push(format!("[{to},{refusal}]"));
        }
        let standing = &names[nodes.len()];
        nodes.push(format!("{{{standing},\"moves\":[{}]}}", edges.join(",")));
    }
    Ok(format!("\"nodes\":[{}]", nodes.join(",")))
}

/* ---------- Which readings arrived ---------- */

fn frontier(ask: Ask) -> Reply {
    let mut frontiers = EvidenceFrontiers::new(64).map_err(|e| format!("{e:?}"))?;
    let steps = ask
        .asks("steps")?
        .map(|step| {
            let sequence = step.number("seq")?;
            let result = match step.text("do")? {
                "capture" => frontiers.capture(sequence),
                "verify" => frontiers.verify(sequence),
                "judge" => frontiers.judge(sequence),
                other => return Err(format!("There is no step called {other}")),
            };
            Ok(outcome(&result))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(format!(
        "\"steps\":[{}],\"covers\":{}",
        steps.join(","),
        frontiers.covers_closed_scope(ask.number("last")?)
    ))
}

/* ---------- A probe over a rounded copy ---------- */

/// Reads a probe from rounded copies of the same vector, coarse to fine. Rounding to the nearest
/// multiple of `step` moves a coordinate by at most half of it, which is the bound `linear_sign` needs.
fn probe(ask: Ask) -> Reply {
    let weights = ask.ints("weights")?;
    let values = ask.ints("values")?;
    let threshold = i128::from(int(ask.get("threshold")?)?);
    let mut levels = Vec::new();
    for step in ask.ints("steps")? {
        if step < 1 || values.iter().any(|v| v.unsigned_abs() > 1 << 40) {
            return Err("A step is at least 1 and a value at most 2^40".into());
        }
        let rounded: Vec<i64> = values
            .iter()
            .map(|v| (v + step / 2).div_euclid(step) * step)
            .collect();
        let error = u64::try_from(step / 2).map_err(|_| "A step is at least 1")?;
        let sign = linear_sign(&weights, &rounded, threshold, error);
        let sum: i128 = weights
            .iter()
            .zip(&rounded)
            .map(|(w, x)| i128::from(*w) * i128::from(*x))
            .sum();
        let reach: i128 = weights
            .iter()
            .map(|w| i128::from(w.unsigned_abs()))
            .sum::<i128>()
            * i128::from(error);
        let answer = match sign {
            Ok(Some(true)) => "\"above\"".into(),
            Ok(Some(false)) => "\"below\"".into(),
            Ok(None) => "\"unsure\"".into(),
            Err(error) => quote(&format!("{error:?}")),
        };
        levels.push(format!(
            "{{\"step\":{step},\"sum\":{sum},\"reach\":{reach},\"answer\":{answer},\"rounded\":{}}}",
            list(&rounded, i64::to_string)
        ));
    }
    Ok(format!("\"levels\":[{}]", levels.join(",")))
}
