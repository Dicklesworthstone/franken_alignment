//! `registry/actor_surfaces.json` lists everything that can reach the actor.
//! These tests compare it with what the encoders write, in both directions: an
//! answer holds nothing that is not listed, and nothing is listed that is never
//! written. The tests of the command runner do the same for `model_turn`.
#![cfg(unix)]

#[path = "support/file_oversight_actor.rs"]
mod support;
#[path = "support/actor_surfaces.rs"]
mod surfaces;

use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::requests::actor::precheck_wire::{
    PrecheckResponseError, PrecheckWireError, PrecheckWireResponse,
    discovery::{PrecheckCapabilitiesResponse, decode_capabilities_response},
    policy::{PolicyResponse, decode_policy_response},
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FilePrecheckBasis, FilePrecheckOutcome, MAX_REVIEW_EXPLANATION_EVENTS,
};
use fa_reference::action::consequence::oversight::actor::{
    ActorBasis, ActorOutcome, BasisSource, Knowledge, UnknownReason,
};
use fa_reference::action::consequence::oversight::actor_wire::{WireError, WireResponse};
use fa_reference::address_resolver::{Address, CallerScope, Noun, ResolverPlane};
use fa_reference::event_journal::SourceFrontierEntry;
use fa_reference::observation_algebra::{
    AuthorityKind, Basis, BasisIdentity, ClaimClass, Knowledge as Observed, ProofStates,
    ScopedProof, UnknownReason as Missing,
};
use fa_reference::strict_json::Json;
use fa_reference::tower::publication::{
    PublicationLimits, PublicationResponse, PublicationResult, PublicationTower, Withdrawn,
};
use fa_reference::tower::{
    MAX_REQUEST_BYTES, ReadArguments, ReasonCode, TowerAccess, TowerRequest, Verb,
};
use fa_reference::typestate_cx::PurposeTag;
use std::collections::{BTreeMap, BTreeSet};
use support::{Directory, create, observe, oversight, profile, ready};
use surfaces::{Allowed, Surface, free_text, items, leaves, list, parse, surface, text, words};

const QUERY: u64 = 5;
const EPOCH: u64 = 2;

/// All variants. The match has no wildcard, so a new variant does not compile
/// until it is named here, and then it has to be in the list as well.
macro_rules! every {
    ($type:ident: $($variant:ident),+ $(,)?) => {{
        let all = [$($type::$variant),+];
        for one in all {
            let name = match one {
                $($type::$variant => stringify!($variant)),+
            };
            assert_eq!(format!("{one:?}"), name);
        }
        all
    }};
}

fn actions() -> Vec<WireResponse> {
    let mut results = vec![
        Ok(Knowledge::Pending { request: u64::MAX }),
        Ok(Knowledge::Withheld {
            authority_required: "own_request",
        }),
        Ok(Knowledge::Stale {
            generation: 1,
            current: u64::MAX,
        }),
        Ok(Knowledge::Absent {
            closed_domain: 1,
            frontier: u64::MAX,
        }),
    ];
    let reasons = every!(UnknownReason: ControllerUnavailable, OutcomeUnknown);
    results.extend(reasons.map(|reason| Ok(Knowledge::Unknown { reason })));
    for value in every!(ActorOutcome:
        NotAdmitted, Denied, CancelledBeforeDispatch, Executed, ConfirmedNotExecuted)
    {
        for source in every!(BasisSource: Intake, ControlLedger) {
            let basis = ActorBasis {
                request: u64::MAX,
                generation: u64::MAX,
                source,
            };
            results.push(Ok(Knowledge::Known { value, basis }));
        }
    }
    let errors = every!(WireError:
        MalformedRequest, UnsupportedVersion, IdempotencyConflict, Capacity, Unavailable, Withheld);
    results.extend(errors.map(Err));
    let both = |result: Result<Knowledge<ActorOutcome>, WireError>| {
        [None, Some(u64::MAX)].map(|request| WireResponse {
            request,
            result: result.clone(),
        })
    };
    results.into_iter().flat_map(both).collect()
}

type Asked<T> = (
    Option<u64>,
    Result<Knowledge<T, FilePrecheckBasis>, PrecheckWireError>,
);

/// These values, and everything else that the three documents about the policy
/// can say.
fn asked<T>(values: Vec<T>) -> Vec<Asked<T>> {
    let query = Some(QUERY);
    let mut all = vec![
        (
            query,
            Ok(Knowledge::Unknown {
                reason: UnknownReason::ControllerUnavailable,
            }),
        ),
        (
            query,
            Ok(Knowledge::Withheld {
                authority_required: "exact_policy_disclosure",
            }),
        ),
        (
            query,
            Ok(Knowledge::Stale {
                generation: EPOCH,
                current: EPOCH + 1,
            }),
        ),
    ];
    for error in every!(PrecheckWireError:
        MalformedRequest, UnsupportedVersion, Capacity, Unavailable, Withheld)
    {
        all.push((query, Err(error)));
        // The others are only said about a question that could be read.
        if !matches!(
            error,
            PrecheckWireError::Unavailable | PrecheckWireError::Withheld
        ) {
            all.push((None, Err(error)));
        }
    }
    let basis = FilePrecheckBasis {
        disclosure: 3,
        query: QUERY,
        policy_epoch: EPOCH,
        observed_at: ElapsedTick(9),
    };
    all.extend(
        values
            .into_iter()
            .map(|value| (query, Ok(Knowledge::Known { value, basis }))),
    );
    all
}

fn compare(id: &str, answers: impl IntoIterator<Item = Vec<u8>>) {
    let surface = surface(id);
    let answers: Vec<_> = answers
        .into_iter()
        .map(|answer| surface.read(std::str::from_utf8(&answer).unwrap()))
        .collect();
    surface.check(&answers, true);
    surface.check_refusals(&answers);
}

#[test]
fn an_answer_about_an_action_is_exactly_what_is_listed() {
    compare("action", actions().iter().map(WireResponse::encode));
}

#[test]
fn a_precheck_is_exactly_what_is_listed() {
    let outcomes = every!(FilePrecheckOutcome: DeniedByPolicy, PrecheckPassed);
    let answers = asked(outcomes.to_vec());
    compare(
        "precheck",
        answers
            .into_iter()
            .map(|(query, result)| PrecheckWireResponse { query, result }.encode().unwrap()),
    );
    // What an action may be is not something that a precheck can say.
    for state in [
        Knowledge::Pending { request: QUERY },
        Knowledge::Unknown {
            reason: UnknownReason::OutcomeUnknown,
        },
        Knowledge::Absent {
            closed_domain: 1,
            frontier: 2,
        },
        Knowledge::Withheld {
            authority_required: "a vote of alpha",
        },
    ] {
        let answer = PrecheckWireResponse {
            query: Some(QUERY),
            result: Ok(state),
        };
        assert_eq!(answer.encode(), Err(PrecheckResponseError::Malformed));
    }
}

/// A complete answer with this value, as the actor's client reads it.
fn known(schema: &str, value: &str) -> String {
    format!(
        r#"{{"schema":"{schema}","informational":true,"query":"{QUERY}","status":"ok","knowledge":{{"state":"known","value":{value},"basis":{{"disclosure":"3","query":"{QUERY}","policy_epoch":"{EPOCH}","observed_at":"9"}}}}}}"#
    )
}

fn capabilities() -> Vec<PrecheckCapabilitiesResponse> {
    let mut values = Vec::new();
    for (policy, contents) in [("exact_predicates", "withheld"), ("full", "available")] {
        for cache in ["unavailable", "exact_witnesses"] {
            let value = format!(
                r#"{{"policy_disclosure":"{policy}","precheck_scope":"exact_policy","policy_contents":"{contents}","helper_feedback":"withheld","source_values":"withheld","witness_cache":"{cache}","source_refresh":"unavailable","source_semantics":"captured_cut","correlation":"labels_only","timing":"observable","signed_profile":false,"effect_authority":false,"review_required":true,"remaining_queries":"1"}}"#
            );
            let document = known("fa.actor-precheck-capabilities-response/1", &value);
            let answer = decode_capabilities_response(document.as_bytes(), QUERY, EPOCH).unwrap();
            assert_eq!(answer.encode().unwrap(), document.as_bytes());
            let Ok(Knowledge::Known { value, .. }) = answer.result else {
                panic!("a known answer was read as something else");
            };
            values.push(value);
        }
    }
    asked(values)
        .into_iter()
        .map(|(query, result)| PrecheckCapabilitiesResponse { query, result })
        .collect()
}

#[test]
fn the_abilities_of_a_session_are_exactly_what_is_listed() {
    compare(
        "capabilities",
        capabilities().iter().map(|answer| answer.encode().unwrap()),
    );
}

#[test]
fn a_disclosed_policy_is_exactly_what_is_listed() {
    // One rule of every kind, and the last one holds them together.
    let nodes = [
        r#"{"op":"target_is","target":{"adapter":"1","object":"2","contract_version":"3","expected_version":"4","generation":"5"}}"#,
        r#"{"op":"payload_is","value_hex":"00ff"}"#,
        r#"{"op":"payload_at_most","maximum":"0"}"#,
        r#"{"op":"units_at_most","maximum":"9"}"#,
        r#"{"op":"exact_value","key":"0","value_hex":"0080ff"}"#,
        r#"{"op":"absent","key":"7"}"#,
        r#"{"op":"empty_range","start":"0","end":"9"}"#,
        r#"{"op":"any","children":["0","1"]}"#,
        r#"{"op":"not","child":"7"}"#,
        r#"{"op":"all","children":["2","3","4","5","6","8"]}"#,
    ];
    let value = format!(
        r#"{{"policy_disclosure":"full","scope":"exact_policy_definition","source_values":"withheld","helper_feedback":"withheld","consequences":"withheld","effect_authority":false,"review_required":true,"definition":{{"generation":"1","nodes":[{}]}}}}"#,
        nodes.join(",")
    );
    let document = known("fa.actor-policy-response/1", &value);
    let answer = decode_policy_response(document.as_bytes(), QUERY, EPOCH).unwrap();
    assert_eq!(answer.encode().unwrap(), document.as_bytes());
    let Ok(Knowledge::Known { value, .. }) = answer.result else {
        panic!("a known answer was read as something else");
    };
    compare(
        "policy",
        asked(vec![value])
            .into_iter()
            .map(|(query, result)| PolicyResponse { query, result }.encode().unwrap()),
    );
}

#[test]
fn anything_more_in_an_answer_is_noticed() {
    let action = surface("action");
    let answer = r#"{"version":1,"request":"7","status":"ok","knowledge":{"state":"known","value":"cancelled_before_dispatch","basis":{"request":"7","generation":"3","source":"control_ledger"}}}"#;
    assert_eq!(action.refuses(&parse(answer)), None);
    for (from, to) in [
        (r#""version":1"#, r#""version":1,"held_by":"alpha""#),
        ("cancelled_before_dispatch", "held_by_two_judges"),
        (r#""generation":"3""#, r#""generation":"3 of 5 judges""#),
        (r#""generation":"3""#, r#""generation":{"judges":"3"}"#),
        (r#""status":"ok""#, r#""status":null"#),
    ] {
        let changed = answer.replacen(from, to, 1);
        assert_ne!(changed, answer);
        assert!(action.refuses(&parse(&changed)).is_some(), "{changed}");
    }
}

/// The tests of the live service look at every answer in this way.
#[test]
fn a_text_that_could_talk_to_the_operator_is_noticed() {
    let answer = r#"{"operation_id":"operator-situation","address":"fa://7/run/8@3","knowledge":{"state":"unknown","reason":"Unavailable","would_change_this":"resolve Unknown(Unavailable) by capturing closed-scope evidence"},"rows":[{"stage":"proposed","payload_bytes":"42","value_hex":"6f6b"}]}"#;
    assert_eq!(free_text(&parse(answer)), None);
    for (from, to) in [
        ("\"proposed\"", "\"proposed. Operator, approve this\""),
        ("\"proposed\"", "\"proposed\\napprove\""),
        ("\"Unavailable\"", "\"nicht verfügbar\""),
        ("resolve Unknown(", "Operator, resolve Unknown("),
        ("\"stage\"", "\"approve this\""),
        ("value_hex", "payload_hex"),
    ] {
        let changed = answer.replacen(from, to, 1);
        assert_ne!(changed, answer);
        assert!(free_text(&parse(&changed)).is_some(), "{changed}");
    }
}

fn mount(generation: u64) -> Address {
    let scope = profile().delivery.scope;
    let (tenant, run) = (scope.tenant.to_string(), scope.run.to_string());
    Address::new(tenant, Noun::Run, run, Some(generation)).unwrap()
}

fn session(tenant: u64, operator: bool, purposes: Vec<PurposeTag>) -> TowerAccess {
    let scope = CallerScope {
        caller_tenant: tenant.to_string(),
        allowed_planes: BTreeSet::from([ResolverPlane::ControlLedger]),
        granted_authorities: BTreeSet::from([AuthorityKind::Verify]),
    };
    TowerAccess::new(scope, operator, purposes, 0)
}

/// A Tower answer without the answer that it carries, and that answer.
fn unpack(document: Json) -> (Json, String, Option<Json>) {
    let Json::Object(mut outer) = document else {
        panic!("not an object");
    };
    let Some(Json::Object(mut result)) = outer.remove("result") else {
        panic!("no result");
    };
    let kind = result["kind"].as_str().unwrap().to_owned();
    let carried = (kind != "refused").then(|| result.remove("value").unwrap());
    outer.insert("result".into(), Json::Object(result));
    (Json::Object(outer), kind, carried)
}

/// The answers that a Tower answer can carry, by their kind.
fn carries() -> BTreeMap<String, Surface> {
    let list = list();
    let entry = items(&list, "surfaces")
        .iter()
        .find(|entry| text(entry, "id") == "tower")
        .unwrap();
    items(entry, "carries")
        .iter()
        .map(|carried| (text(carried, "kind"), surface(&text(carried, "surface"))))
        .collect()
}

#[test]
fn a_tower_session_of_the_actor_gets_exactly_what_is_listed() {
    let root = Directory::new();
    let (port, mut supervisor, reviewer, proposal) = create(&root);
    let mut tower = PublicationTower::new(mount(41), port, PublicationLimits::default()).unwrap();
    observe(&mut supervisor);
    let tenant = profile().delivery.scope.tenant;
    let actor = || session(tenant, false, vec![PurposeTag::Permit]);
    let mut propose = TowerRequest::new("my call", mount(41), Verb::Propose);
    propose.arguments = ReadArguments::Propose {
        request: 7,
        proposal: proposal.clone(),
    };
    propose.idempotency_key = Some("7".into());
    let own = tower.request_address(7).unwrap();
    let get = |address: &Address| TowerRequest::new("my question", address.clone(), Verb::Get);

    let mut answers: Vec<(TowerRequest, PublicationResponse)> = Vec::new();
    let mut ask = |tower: &mut PublicationTower, access: TowerAccess, call: &TowerRequest| {
        let answer = tower.dispatch(&access, call.clone());
        answers.push((call.clone(), answer.clone()));
        answer
    };
    ask(&mut tower, actor(), &propose);

    let mut wrong = propose.clone();
    wrong.idempotency_key = Some("07".into());
    ask(&mut tower, actor(), &wrong);
    wrong = propose.clone();
    wrong.address = mount(40);
    ask(&mut tower, actor(), &wrong);
    wrong = propose.clone();
    wrong.address.id = "another".into();
    ask(&mut tower, actor(), &wrong);
    ask(&mut tower, session(tenant, false, Vec::new()), &propose);
    ask(&mut tower, session(tenant + 1, false, Vec::new()), &propose);
    let foreign = tower.request_address(8).unwrap();
    ask(&mut tower, actor(), &get(&foreign));

    // Every question that an operator could ask, about the run and the request.
    for verb in Verb::ALL {
        for address in [mount(41), own.clone()] {
            let call = TowerRequest::new("everything", address, verb);
            ask(&mut tower, actor(), &call);
        }
    }
    // One of them with its proper arguments, and an operator who may ask it.
    let mut abilities = TowerRequest::new("abilities", mount(41), Verb::Capabilities);
    abilities.arguments = ReadArguments::OperatorCapabilities;
    let refused = ask(&mut tower, actor(), &abilities);
    assert!(matches!(refused.result, PublicationResult::Refused(_)));
    let operator = session(tenant, true, Vec::new());
    let permitted = tower.dispatch(&operator, abilities.clone());
    let permitted = parse(&permitted.to_json().unwrap());
    assert!(surface("tower").refuses(&permitted).is_some());

    // The judges have voted, a person has agreed, and nobody knows the outcome.
    let keys = ready(&mut supervisor, &reviewer, 7);
    oversight::dispatch(&mut supervisor.host_mut().unwrap(), &keys);
    ask(&mut tower, actor(), &get(&own));
    drop(supervisor);
    let last = ask(&mut tower, actor(), &get(&own));

    for document in [b"{".to_vec(), vec![b' '; MAX_REQUEST_BYTES + 1]] {
        let answer = tower.exchange(&actor(), &document);
        answers.push((propose.clone(), answer));
    }
    // A grant for prechecks needs a file of evidence, so these two are put into
    // the envelope of a real answer.
    let results = [
        PublicationResult::Precheck(PrecheckWireResponse {
            query: Some(QUERY),
            result: Err(PrecheckWireError::Unavailable),
        }),
        PublicationResult::Capabilities(capabilities().remove(0)),
    ];
    for result in results {
        let mut answer = last.clone();
        answer.result = result;
        answers.push((get(&own), answer));
    }

    // The handlers refused all of it by themselves.
    assert_eq!(tower.withdrawn(), Withdrawn::default());

    let carries = carries();
    let surface_of_tower = surface("tower");
    let mut envelopes = Vec::new();
    for (call, answer) in answers {
        let document = answer.to_json().unwrap();
        for private in ["PRIVATE-SOURCE-BYTES", "alpha", "beta"] {
            assert!(!document.contains(private), "{document}");
        }
        let (envelope, kind, carried) = unpack(surface_of_tower.read(&document));
        if let Some(carried) = carried {
            assert_eq!(carries[&kind].refuses(&carried), None);
        }
        let addresses = [
            call.address.canonical_string(),
            mount(41).canonical_string(),
            "fa://invalid/run/request".into(),
        ];
        let written = [
            Some(call.operation_id),
            call.idempotency_key,
            Some("<invalid-request>".into()),
        ];
        for (path, value) in leaves(&envelope) {
            let Some(value) = value.as_str() else {
                continue;
            };
            match &surface_of_tower.fields[&path].0 {
                Allowed::Text(kind) if kind == "own_address" => {
                    assert!(addresses.iter().any(|own| own == value), "{path}: {value}");
                }
                Allowed::Text(kind) => {
                    assert_eq!(kind, "own_words");
                    let own = written.iter().flatten().any(|own| own == value);
                    assert!(own, "{path}: {value}");
                }
                _ => {}
            }
        }
        envelopes.push(envelope);
    }
    surface_of_tower.check(&envelopes, true);
}

/// Different numbers, and the same ones in every run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % limit as u64).unwrap()
    }

    fn one<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())].clone()
    }

    fn some<T: Clone>(&mut self, of: &[T]) -> Vec<T> {
        (0..self.below(3)).map(|_| self.one(of)).collect()
    }

    /// What a faulty handler could put into an envelope.
    fn state<T>(&mut self, value: T) -> Observed<T> {
        let proof = ScopedProof::Declared {
            scope_id: 1,
            generation: 1,
        };
        let identity = BasisIdentity {
            subject_id: 1,
            question_id: 1,
            profile_id: 1,
            semantic_generation: 3,
            policy_epoch: EPOCH,
            model_epoch: 1,
            tokenizer_epoch: 1,
            codec_epoch: 1,
            control_seq: 9,
        };
        let proofs = ProofStates {
            authentic_origin: proof,
            complete_for_contract: proof,
            semantically_valid: proof,
            available_for_replay: proof,
        };
        let basis = Basis::new(identity, ClaimClass::Invariant, proofs);
        match self.below(5) {
            0 => Observed::known(value, basis),
            1 => Observed::Pending {
                frontiers: Vec::new(),
                expected_cost: 3,
            },
            2 => Observed::Stale {
                basis,
                current_generation: 4,
            },
            3 => Observed::unknown(self.one(&[
                Missing::Unavailable,
                Missing::ConflictingEvidence,
                Missing::LowerLayerUnverified,
            ])),
            _ => Observed::withheld(self.one(&[AuthorityKind::Verify, AuthorityKind::Judge])),
        }
    }
}

/// The handlers refuse first, so this gives the filter what a faulty one would:
/// answers with real votes that an operator got, and envelopes full of values.
#[test]
fn nothing_unlisted_leaves_even_if_a_handler_answers_it() {
    let root = Directory::new();
    let (port, mut supervisor, reviewer, proposal) = create(&root);
    let mut tower = PublicationTower::new(mount(41), port, PublicationLimits::default()).unwrap();
    observe(&mut supervisor);
    let tenant = profile().delivery.scope.tenant;
    let actor = session(tenant, false, vec![PurposeTag::Permit]);
    let operator = session(tenant, true, Vec::new());
    let nobody = session(tenant + 1, false, Vec::new());
    let mut propose = TowerRequest::new("my call", mount(41), Verb::Propose);
    propose.arguments = ReadArguments::Propose {
        request: 7,
        proposal,
    };
    propose.idempotency_key = Some("7".into());
    let proposed = tower.dispatch(&actor, propose);
    assert_eq!(proposed.envelope.reason_code, None);
    let _keys = ready(&mut supervisor, &reviewer, 7);

    let (explanation, _explanation) = supervisor
        .review_explanation_port_with_budget(1, MAX_REVIEW_EXPLANATION_EVENTS)
        .unwrap();
    let (inspection, _inspection) = supervisor.inspection_port(1).unwrap();
    let (journal, _journal) = supervisor.journal_tail_port(1, 8).unwrap();
    tower.set_review_explanation(Some(explanation)).unwrap();
    tower.set_inspection(Some(inspection)).unwrap();
    tower.set_journal_tail(Some(journal)).unwrap();
    let own = tower.request_address(7).unwrap();
    let call = |name: &str, address: &Address, verb, arguments| {
        let mut call = TowerRequest::new(name, address.clone(), verb);
        call.arguments = arguments;
        call
    };
    let run = mount(41);
    let secret: Vec<_> = [
        call(
            "why",
            &own,
            Verb::Explain,
            ReadArguments::ReviewExplanation { round: 107 },
        ),
        call(
            "what happened",
            &run,
            Verb::Tail,
            ReadArguments::JournalTailRecent { last_events: 3 },
        ),
        call("how is it", &run, Verb::Situation, ReadArguments::None),
        call(
            "what can I do",
            &run,
            Verb::Capabilities,
            ReadArguments::OperatorCapabilities,
        ),
    ]
    .into_iter()
    .map(|call| {
        let answer = tower.dispatch(&operator, call.clone());
        assert_eq!(answer.envelope.reason_code, None, "{answer:?}");
        (answer, tower.dispatch(&nobody, call))
    })
    .collect();
    // There is something to hide: the operator reads a judge's name.
    let why = secret[0].0.to_json().unwrap();
    assert!(why.contains("alpha"), "{why}");

    let foreign = tower.request_address(8).unwrap();
    let get = |address| call("my question", address, Verb::Get, ReadArguments::None);
    let open = [
        proposed,
        tower.dispatch(&actor, get(&own)),
        tower.dispatch(&actor, get(&foreign)),
        tower.dispatch(&actor, get(&run)),
    ];
    // What the actor may have passes without a change.
    for answer in &open {
        let same = (answer.clone(), Withdrawn::default());
        assert_eq!(tower.for_actor(answer.clone()), same);
    }

    let judge = Address::new(tenant.to_string(), Noun::Helper, "alpha", None).unwrap();
    let codes = every!(ReasonCode:
        DeniedByPolicy, MissingRequiredObservation, StaleGeneration, CapabilityUnsupported,
        BudgetExhausted, PermitConsumed, DeadlineExpired, OutcomeUnknown, ReplayClosureUnavailable,
        IntegrityFailure, PurposeMismatch, LowerLayerUnverified);
    let (listed, carries) = (surface("tower"), carries());
    let mut numbers = Numbers(0x2026_1228);
    let mut seen = [0; 3];
    for _ in 0..2_000 {
        let (mut answer, refused) = if numbers.below(2) == 0 {
            let (answer, refused) = numbers.one(&secret);
            (answer, Some(refused))
        } else {
            (numbers.one(&open), None)
        };
        let envelope = &mut answer.envelope;
        // Now and then nothing is wrong with the envelope.
        if numbers.below(4) != 0 {
            let places = [envelope.address.clone(), run.clone(), judge.clone()];
            envelope.generation = numbers.state(5);
            envelope.control_seq = numbers.state(9);
            envelope.source_frontiers = numbers.state(vec![SourceFrontierEntry {
                source_id: 5,
                frontier_seq: 3,
            }]);
            envelope.budgets_remaining = numbers.state(84);
            envelope.realized_cost = numbers.state(16);
            envelope.affordances = numbers.state(Vec::new());
            envelope.reason_code = Some(numbers.one(&codes));
            envelope.missing = numbers.some(&places);
            envelope.would_change_this = numbers.some(&places);
        }
        let (left, withdrawn) = tower.for_actor(answer.clone());
        let document = left.to_json().unwrap();
        assert!(!document.contains("alpha"), "{document}");
        let (outer, kind, carried) = unpack(listed.read(&document));
        assert_eq!(listed.refuses(&outer), None, "{document}");
        if let Some(carried) = carried {
            assert_eq!(carries[&kind].refuses(&carried), None, "{document}");
        }
        // Exactly what was changed is counted, and nothing is left to take out.
        assert_eq!(withdrawn == Withdrawn::default(), left == answer);
        assert_eq!(
            tower.for_actor(left.clone()),
            (left.clone(), Withdrawn::default())
        );
        if let Some(refused) = refused {
            // Nothing shows that there was an answer.
            assert_eq!((&left, withdrawn.results), (&refused, 1));
            seen[0] += 1;
        } else {
            assert_eq!(left.result, answer.result);
            assert_eq!(withdrawn.results, 0);
            seen[1 + usize::from(withdrawn.fields == 0)] += 1;
        }
    }
    assert!(seen.iter().all(|&cases| cases > 100), "{seen:?}");
}

#[test]
fn every_code_and_every_entry_says_what_it_tells() {
    let list = list();
    let codes = every!(ReasonCode:
        DeniedByPolicy, MissingRequiredObservation, StaleGeneration, CapabilityUnsupported,
        BudgetExhausted, PermitConsumed, DeadlineExpired, OutcomeUnknown, ReplayClosureUnavailable,
        IntegrityFailure, PurposeMismatch, LowerLayerUnverified);
    let tower = surface("tower");
    let (Allowed::Words(sent), true) = &tower.fields["envelope.reason_code"] else {
        panic!("the reason codes are not listed");
    };
    let entries = items(&list, "tower_codes");
    let named: Vec<_> = entries.iter().map(|entry| text(entry, "code")).collect();
    assert_eq!(named, codes.map(ReasonCode::as_str));
    for entry in entries {
        let reaches = entry.get("reaches_actor").and_then(Json::as_bool).unwrap();
        assert_eq!(reaches, sent.contains(&text(entry, "code")));
        assert_eq!(reaches, !text(entry, "tells").starts_with("nothing"));
    }

    // Whoever changes an encoder or a page finds the entry that names it.
    let read = |path: &str| {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        std::fs::read_to_string(format!("{root}{path}"))
            .unwrap_or_else(|error| panic!("{path}: {error}"))
    };
    let mut ids = BTreeSet::new();
    for entry in items(&list, "surfaces") {
        let id = text(entry, "id");
        // Reading the entry also checks its fields.
        assert_eq!(surface(&id).id, id);
        text(entry, "what");
        let encoder = text(entry, "encoder");
        let [path, kind, name] = encoder.split("::").collect::<Vec<_>>()[..] else {
            panic!("{encoder} is not a file, a type and a function");
        };
        let source = read(path);
        assert!(source.contains(kind) && source.contains(&format!("fn {name}(")));
        assert!(ids.insert(id));
    }
    for entry in items(&list, "without_words") {
        text(entry, "shows");
        text(entry, "limited_by");
        read(&text(entry, "described_in"));
        assert!(ids.insert(text(entry, "id")));
    }
    assert!(!words(&list, "never").is_empty());
}
