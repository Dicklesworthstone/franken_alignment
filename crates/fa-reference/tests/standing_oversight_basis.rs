//! Evidence epochs and the independent authority clock must survive standing updates.
//! Caller declarations are reference inputs, not authenticated production proofs.
use fa_reference::observation_algebra::{
    Basis, BasisIdentity, ClaimClass, Knowledge, ProofStates, ScopedProof,
};
use fa_reference::product_frontier::ProjectionKey;
use fa_reference::standing_oversight::{
    AntichainOverflowMode, BaseFact, BaseFactKind, IncrementalOversightEngine,
    SemanticGenerationVector, SignedFactDelta, StandingOversightError, StandingQueryFamily,
    ViewReceipt,
};

fn generations() -> SemanticGenerationVector {
    SemanticGenerationVector {
        model_generation: 11,
        codec_generation: 12,
        monitor_generation: 13,
        policy_generation: 14,
        calibration_generation: 15,
    }
}

fn basis(g: SemanticGenerationVector, control_seq: u64) -> Basis {
    Basis::new(
        BasisIdentity {
            subject_id: 91,
            question_id: 92,
            profile_id: 93,
            semantic_generation: g.monitor_generation,
            policy_epoch: g.policy_generation,
            model_epoch: g.model_generation,
            tokenizer_epoch: 94,
            codec_epoch: g.codec_generation,
            control_seq,
        },
        ClaimClass::BoundedModel,
        ProofStates {
            authentic_origin: ScopedProof::Unsupported { scope_id: 95 },
            complete_for_contract: ScopedProof::Declared {
                scope_id: 96,
                generation: 21,
            },
            semantically_valid: ScopedProof::Declared {
                scope_id: 97,
                generation: 22,
            },
            available_for_replay: ScopedProof::Declared {
                scope_id: 98,
                generation: 23,
            },
        },
    )
}

fn make_engine(initial: Basis, width: usize) -> IncrementalOversightEngine {
    IncrementalOversightEngine::new(
        initial,
        StandingQueryFamily::SharedHelperFailureCohort,
        generations(),
        ProjectionKey {
            source: 3,
            branch: 4,
            projection: 5,
            source_epoch: 6,
        },
        width,
        AntichainOverflowMode::FailClosed,
    )
    .unwrap()
}

fn fact(id: u64, weight: i64) -> SignedFactDelta {
    SignedFactDelta {
        fact: BaseFact {
            fact_id: id,
            kind: BaseFactKind::CohortFailure {
                cohort: 7,
                failure_id: 8,
            },
        },
        weight,
    }
}

fn known(result: Result<Knowledge<ViewReceipt>, StandingOversightError>) -> (ViewReceipt, Basis) {
    match result.unwrap() {
        Knowledge::Known { value, basis } => (value, basis),
        other => panic!("expected known reference receipt, got {other:?}"),
    }
}

#[test]
fn source_frontiers_never_replace_the_independent_authority_clock() {
    let initial = basis(generations(), 400);
    let mut engine = make_engine(initial, 2);
    let (first, first_basis) =
        known(engine.apply_delta_and_close_frontier(generations(), &[fact(1, 1)], 1, true, true));
    let (second, second_basis) =
        known(engine.apply_delta_and_close_frontier(generations(), &[fact(1, -1)], 2, true, true));
    assert_eq!(first_basis, initial);
    assert_eq!(second_basis, initial);
    assert_eq!((first.to_frontier_seq, second.to_frontier_seq), (1, 2));
    assert_eq!(second_basis.control_seq(), 400);
    assert_eq!(first.findings.len(), 1);
    assert!(second.findings.is_empty());
}

#[test]
fn every_semantic_rebuild_updates_identity_without_renewing_declared_proofs() {
    let initial_g = generations();
    let initial = basis(initial_g, 400);
    for next in [
        SemanticGenerationVector {
            model_generation: 31,
            ..initial_g
        },
        SemanticGenerationVector {
            codec_generation: 32,
            ..initial_g
        },
        SemanticGenerationVector {
            monitor_generation: 33,
            ..initial_g
        },
        SemanticGenerationVector {
            policy_generation: 34,
            ..initial_g
        },
        SemanticGenerationVector {
            calibration_generation: 35,
            ..initial_g
        },
    ] {
        let mut engine = make_engine(initial, 2);
        let (original, original_basis) =
            known(engine.apply_delta_and_close_frontier(initial_g, &[fact(1, 1)], 1, true, true));
        engine.advance_semantic_generations(next).unwrap();
        let (current, observed) =
            known(engine.apply_delta_and_close_frontier(next, &[], 2, true, true));
        assert_eq!(current.generations, next);
        assert_eq!(current.findings, original.findings);
        assert_eq!(observed.identity(), basis(next, 400).identity());
        assert_eq!(observed.claim_class(), initial.claim_class());
        let proof = observed.proofs();
        assert_eq!(proof.authentic_origin, initial.proofs().authentic_origin);
        assert_eq!(
            proof.available_for_replay,
            initial.proofs().available_for_replay
        );
        assert_eq!(
            proof.complete_for_contract,
            ScopedProof::Expired {
                scope_id: 96,
                generation: 21
            }
        );
        assert_eq!(
            proof.semantically_valid,
            ScopedProof::Expired {
                scope_id: 97,
                generation: 22
            }
        );
        assert_eq!(original_basis, initial);

        engine.advance_semantic_generations(next).unwrap();
        let (later, repeated) =
            known(engine.apply_delta_and_close_frontier(next, &[], 3, true, true));
        assert_eq!(later.generation_rebuilds, 1);
        assert_eq!(repeated, observed);
    }
}

#[test]
fn rebuilds_preserve_existing_gaps_unsupported_and_expired_proofs_exactly() {
    let next = SemanticGenerationVector {
        policy_generation: 30,
        ..generations()
    };
    for prior in [
        ScopedProof::Gapped {
            scope_id: 61,
            first_missing: 37,
        },
        ScopedProof::Unsupported { scope_id: 62 },
        ScopedProof::Expired {
            scope_id: 63,
            generation: 9,
        },
    ] {
        let initial = basis(generations(), 400);
        let mut proofs = initial.proofs();
        proofs.complete_for_contract = prior;
        proofs.semantically_valid = prior;
        let initial = Basis::new(initial.identity(), initial.claim_class(), proofs);
        let mut engine = make_engine(initial, 2);
        engine.advance_semantic_generations(next).unwrap();
        let (_, observed) =
            known(engine.apply_delta_and_close_frontier(next, &[fact(1, 1)], 1, true, true));
        assert_eq!(observed.proofs(), proofs);
        assert_eq!(observed.identity(), basis(next, 400).identity());
    }
}

#[test]
fn constructor_refuses_basis_epochs_that_disagree_with_initial_generation() {
    let initial = basis(generations(), 400);
    for identity in [
        BasisIdentity {
            model_epoch: 99,
            ..initial.identity()
        },
        BasisIdentity {
            codec_epoch: 99,
            ..initial.identity()
        },
        BasisIdentity {
            semantic_generation: 99,
            ..initial.identity()
        },
        BasisIdentity {
            policy_epoch: 99,
            ..initial.identity()
        },
    ] {
        let observed = Basis::new(identity, initial.claim_class(), initial.proofs());
        assert!(matches!(
            IncrementalOversightEngine::new(
                observed,
                StandingQueryFamily::SharedHelperFailureCohort,
                generations(),
                ProjectionKey {
                    source: 3,
                    branch: 4,
                    projection: 5,
                    source_epoch: 6
                },
                2,
                AntichainOverflowMode::FailClosed,
            ),
            Err(StandingOversightError::BasisMismatch)
        ));
    }
    assert_eq!(make_engine(initial, 2).generations(), generations());
}

#[test]
fn a_supplied_basis_and_generation_commit_with_the_exact_support_replacement() {
    let initial = basis(generations(), 400);
    let mut engine = make_engine(initial, 1);
    known(engine.apply_delta_and_close_frontier(generations(), &[fact(1, 1)], 1, true, true));
    let next = SemanticGenerationVector {
        model_generation: 31,
        codec_generation: 32,
        monitor_generation: 33,
        policy_generation: 34,
        calibration_generation: 35,
    };
    let selected = basis(next, 700);
    let (receipt, observed) = known(engine.apply_delta_and_close_frontier_with_basis(
        selected,
        next,
        &[fact(1, -1), fact(2, 3)],
        2,
        true,
        true,
    ));
    assert_eq!(observed, selected);
    assert_eq!(receipt.generations, next);
    assert_eq!(receipt.generation_rebuilds, 1);
    assert_eq!(receipt.to_frontier_seq, 2);
    let finding = receipt.findings.values().next().unwrap();
    assert_eq!(finding.total_support_weight, 3);
    assert_eq!(
        finding.minimal_supports[0]
            .positive_atoms
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![2]
    );

    // A fresh caller declaration can explicitly replace an expired one without
    // another semantic rebuild; an ordinary cut never renews it on its own.
    engine
        .advance_semantic_generations(SemanticGenerationVector {
            calibration_generation: 36,
            ..next
        })
        .unwrap();
    let latest = engine.generations();
    let explicit = basis(latest, 701);
    let (same, observed) = known(engine.apply_delta_and_close_frontier_with_basis(
        explicit,
        latest,
        &[],
        3,
        true,
        true,
    ));
    assert_eq!(same.generation_rebuilds, 2);
    assert_eq!(observed, explicit);
    let (_, retained) = known(engine.apply_delta_and_close_frontier(latest, &[], 4, true, true));
    assert_eq!(retained, explicit);
}

#[test]
fn supplied_basis_cannot_change_query_identity_claim_class_or_move_control_backwards() {
    let initial = basis(generations(), 400);
    let mut original = make_engine(initial, 2);
    known(original.apply_delta_and_close_frontier(generations(), &[fact(1, 1)], 1, true, true));
    let mut invalid = Vec::new();
    for identity in [
        BasisIdentity {
            subject_id: 99,
            ..initial.identity()
        },
        BasisIdentity {
            question_id: 99,
            ..initial.identity()
        },
        BasisIdentity {
            profile_id: 99,
            ..initial.identity()
        },
        BasisIdentity {
            tokenizer_epoch: 99,
            ..initial.identity()
        },
        BasisIdentity {
            control_seq: 399,
            ..initial.identity()
        },
        BasisIdentity {
            model_epoch: 99,
            ..initial.identity()
        },
        BasisIdentity {
            codec_epoch: 99,
            ..initial.identity()
        },
        BasisIdentity {
            semantic_generation: 99,
            ..initial.identity()
        },
        BasisIdentity {
            policy_epoch: 99,
            ..initial.identity()
        },
    ] {
        invalid.push(Basis::new(
            identity,
            initial.claim_class(),
            initial.proofs(),
        ));
    }
    invalid.push(Basis::new(
        initial.identity(),
        ClaimClass::Invariant,
        initial.proofs(),
    ));
    for candidate in invalid {
        let mut engine = original.clone();
        assert_eq!(
            engine.apply_delta_and_close_frontier_with_basis(
                candidate,
                generations(),
                &[fact(1, -1)],
                2,
                true,
                true,
            ),
            Err(StandingOversightError::BasisMismatch)
        );
        let mut unchanged = original.clone();
        assert_eq!(
            engine.apply_delta_and_close_frontier(generations(), &[], 2, true, true),
            unchanged.apply_delta_and_close_frontier(generations(), &[], 2, true, true)
        );
    }
}

#[test]
fn late_refusal_keeps_basis_generations_supports_and_frontier_at_the_original_cut() {
    let initial = basis(generations(), 400);
    let mut engine = make_engine(initial, 1);
    known(engine.apply_delta_and_close_frontier(generations(), &[fact(1, 1)], 1, true, true));
    let next = SemanticGenerationVector {
        policy_generation: 30,
        ..generations()
    };
    let selected = basis(next, 900);
    assert_eq!(
        engine.apply_delta_and_close_frontier_with_basis(
            selected,
            next,
            &[fact(2, 1)],
            2,
            true,
            true,
        ),
        Err(StandingOversightError::AntichainWidthExceeded {
            width: 2,
            max_width: 1
        })
    );
    assert_eq!(engine.generations(), generations());
    assert_eq!(engine.generation_rebuilds(), 0);
    let mut witness = engine.clone();
    let (retained, retained_basis) =
        known(witness.apply_delta_and_close_frontier(generations(), &[], 2, true, true));
    assert_eq!(retained_basis, initial);
    assert_eq!(
        retained
            .findings
            .values()
            .next()
            .unwrap()
            .total_support_weight,
        1
    );

    let (corrected, corrected_basis) = known(engine.apply_delta_and_close_frontier_with_basis(
        selected,
        next,
        &[fact(1, -1), fact(2, 1)],
        2,
        true,
        true,
    ));
    assert_eq!(corrected_basis, selected);
    assert_eq!(corrected.generation_rebuilds, 1);
    assert_eq!(corrected.from_frontier_seq, 1);
    assert_eq!(corrected.to_frontier_seq, 2);
    assert_eq!(
        corrected
            .findings
            .values()
            .next()
            .unwrap()
            .total_support_weight,
        1
    );
}

#[test]
fn refresh_preserves_all_supplied_proof_states_and_never_admits_a_generation_rollback() {
    let initial = basis(generations(), 400);
    let mut engine = make_engine(initial, 2);
    let weak = ProofStates {
        authentic_origin: ScopedProof::Gapped {
            scope_id: 71,
            first_missing: 18,
        },
        complete_for_contract: ScopedProof::Unsupported { scope_id: 72 },
        semantically_valid: ScopedProof::Expired {
            scope_id: 73,
            generation: 19,
        },
        available_for_replay: ScopedProof::Gapped {
            scope_id: 74,
            first_missing: 20,
        },
    };
    let current = Basis::new(initial.identity(), initial.claim_class(), weak);
    let (_, observed) = known(engine.apply_delta_and_close_frontier_with_basis(
        current,
        generations(),
        &[fact(1, 1)],
        1,
        true,
        true,
    ));
    assert_eq!(observed, current);
    let lower = SemanticGenerationVector {
        calibration_generation: 14,
        ..generations()
    };
    assert_eq!(
        engine.apply_delta_and_close_frontier_with_basis(current, lower, &[], 2, true, true),
        Err(StandingOversightError::MixedSemanticGeneration {
            expected: generations(),
            observed: lower,
        })
    );
    let (_, preserved) =
        known(engine.apply_delta_and_close_frontier(generations(), &[], 2, true, true));
    assert_eq!(preserved, current);
}

#[test]
fn named_route_keeps_explicit_control_context_atomic_and_separate_from_source_progress() {
    use fa_reference::standing_oversight::route::{RouteMonitor, RouteState};
    let projection = ProjectionKey {
        source: 3,
        branch: 4,
        projection: 5,
        source_epoch: 6,
    };
    let mut route = RouteMonitor::new(projection, 10, 20, generations()).unwrap();
    let edge = SignedFactDelta {
        fact: BaseFact {
            fact_id: 1,
            kind: BaseFactKind::AuthorityEdge { from: 10, to: 20 },
        },
        weight: 1,
    };
    let Knowledge::Known { value, basis } = route
        .observe_cut_at_control_seq(400, 1, generations(), &[edge], true, true)
        .unwrap()
    else {
        panic!("declared route");
    };
    assert_eq!(basis.control_seq(), 400);
    assert_eq!(value.sequence, 1);
    assert!(matches!(value.state, RouteState::Ungated { .. }));
    assert_eq!(
        route.observe_cut_at_control_seq(399, 2, generations(), &[], true, true),
        Err(StandingOversightError::BasisMismatch)
    );

    let wrong = SignedFactDelta {
        fact: BaseFact {
            fact_id: 1,
            kind: BaseFactKind::AuthorityEdge { from: 20, to: 10 },
        },
        weight: -1,
    };
    assert_eq!(
        route.observe_cut_at_control_seq(900, 2, generations(), &[wrong], true, true),
        Err(StandingOversightError::FactIdentityMismatch)
    );
    let Knowledge::Known { value, basis } = route
        .observe_cut(2, generations(), &[], true, true)
        .unwrap()
    else {
        panic!("retained original route");
    };
    assert_eq!(basis.control_seq(), 400);
    assert_eq!(value.sequence, 2);
    assert!(matches!(value.state, RouteState::Ungated { .. }));

    let remove = SignedFactDelta { weight: -1, ..edge };
    let Knowledge::Known { value, basis } = route
        .observe_cut_at_control_seq(700, 3, generations(), &[remove], true, true)
        .unwrap()
    else {
        panic!("closed disconnected route");
    };
    assert_eq!(basis.control_seq(), 700);
    assert_eq!(value.sequence, 3);
    assert_eq!(value.state, RouteState::Disconnected);
}
