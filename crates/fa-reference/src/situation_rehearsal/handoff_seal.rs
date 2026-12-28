//! What the seal of a handoff covers: all of it (`1ci1.3`).
//!
//! The next agent acts on the whole package, so a changed situation, note or rehearsal
//! must break the seal as surely as a changed address. The digest is the reference one.
//! It finds an accident or a careless edit, not a forger, who can compute it too.

use super::{
    Annotation, AnnotationClaimClass, AnnotationError, HandoffPackage, SituationItem,
    SituationReport,
};
use crate::address_resolver::Address;
use crate::event_journal::{ReferenceDigestHasher, SourceFrontierEntry};
use crate::explain_affordances::Affordance;
use crate::knowledge_surface::{SafetyRelevant, encode_knowledge_json, quote_json};

impl SafetyRelevant for SituationItem {
    fn safety_type_name() -> &'static str {
        "SituationItem"
    }

    fn canonical_payload_string(&self) -> String {
        let Self {
            address,
            section,
            summary,
            decision_relevance_voi,
            is_hard_floor,
        } = self;
        format!(
            r#"{{"address":{},"decision_relevance_voi":"{decision_relevance_voi}","is_hard_floor":{is_hard_floor},"section":{},"summary":{}}}"#,
            quote_json(&address.canonical_string()),
            quote_json(section.tag()),
            quote_json(summary),
        )
    }

    fn canonical_payload_json(&self) -> String {
        self.canonical_payload_string()
    }
}

/// Every text and every list comes after its length, so two different packages never
/// give the same bytes.
struct Sealed(Vec<u8>);

impl Sealed {
    fn number(&mut self, value: u64) {
        self.0.extend_from_slice(&value.to_be_bytes());
    }
    fn bytes(&mut self, value: &[u8]) {
        self.number(value.len() as u64);
        self.0.extend_from_slice(value);
    }
    fn address(&mut self, address: &Address) {
        self.bytes(address.canonical_string().as_bytes());
    }
    fn addresses(&mut self, addresses: &[Address]) {
        self.number(addresses.len() as u64);
        for address in addresses {
            self.address(address);
        }
    }

    fn situation(&mut self, situation: &SituationReport) -> Result<(), AnnotationError> {
        let SituationReport {
            tenant,
            domain_id,
            exact_at_control_seq,
            open_frontiers,
            pagination_cursor,
            items,
        } = situation;
        self.bytes(tenant.as_bytes());
        self.bytes(domain_id.as_bytes());
        self.number(*exact_at_control_seq);
        self.number(open_frontiers.len() as u64);
        for SourceFrontierEntry {
            source_id,
            frontier_seq,
        } in open_frontiers
        {
            self.number(*source_id);
            self.number(*frontier_seq);
        }
        self.addresses(pagination_cursor.as_slice());
        self.number(items.len() as u64);
        for item in items {
            let encoded = encode_knowledge_json(item).map_err(AnnotationError::NotSealable)?;
            self.bytes(encoded.as_bytes());
        }
        Ok(())
    }

    fn affordance(&mut self, affordance: &Affordance) {
        let Affordance {
            affordance_id,
            verb,
            target,
            authority_required,
            cost_estimate,
            expected_information_gain,
            would_change,
            unsatisfied_node_id,
            is_hard_floor,
            rehearsable,
        } = affordance;
        self.bytes(affordance_id.as_bytes());
        self.bytes(verb.as_bytes());
        self.address(target);
        self.bytes(authority_required.as_str().as_bytes());
        self.number(*cost_estimate);
        self.number(*expected_information_gain);
        self.addresses(would_change);
        self.bytes(unsatisfied_node_id.as_bytes());
        self.number(u64::from(*is_hard_floor));
        self.number(u64::from(*rehearsable));
    }

    fn annotation(&mut self, annotation: &Annotation) {
        let Annotation {
            annotation_address,
            principal_id,
            signature_digest,
            claim_class,
            supporting_addresses,
            text,
        } = annotation;
        self.address(annotation_address);
        self.bytes(principal_id.as_bytes());
        self.bytes(signature_digest);
        self.number(match claim_class {
            AnnotationClaimClass::Hypothesis => 1,
            AnnotationClaimClass::ObservationNote => 2,
        });
        self.addresses(supporting_addresses);
        self.bytes(text.as_bytes());
    }
}

impl HandoffPackage {
    /// The digest of everything in the package but the seal itself. A field added to
    /// any of its parts doesn't compile here until it is covered too.
    pub(super) fn computed_seal(&self) -> Result<[u8; 32], AnnotationError> {
        let Self {
            handoff_address,
            situation,
            open_affordances,
            annotations,
            rehearsal_addresses,
            exact_at_control_seq,
            seal_digest: _,
        } = self;
        let mut sealed = Sealed(Vec::new());
        sealed.bytes(b"fa-handoff-seal-v2");
        sealed.address(handoff_address);
        sealed.number(*exact_at_control_seq);
        sealed.situation(situation)?;
        sealed.number(open_affordances.len() as u64);
        for affordance in open_affordances {
            sealed.affordance(affordance);
        }
        sealed.number(annotations.len() as u64);
        for annotation in annotations {
            sealed.annotation(annotation);
        }
        sealed.addresses(rehearsal_addresses);
        let mut hasher = ReferenceDigestHasher::new();
        hasher.update(&sealed.0);
        Ok(hasher.finalize())
    }

    /// Whether the package is still the one that was sealed. For the agent that takes
    /// over, before it relies on any of it.
    pub fn seal_holds(&self) -> bool {
        self.computed_seal()
            .is_ok_and(|seal| seal == self.seal_digest)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{default_report_basis, fa_handoff};
    use super::*;
    use crate::address_resolver::{AddressResolver, Noun};
    use crate::observation_algebra::{Knowledge, UnknownReason};
    use crate::situation_rehearsal::SituationSectionKind;
    use crate::typestate_cx::PurposeTag;

    fn at(kind: Noun, id: &str) -> Address {
        Address::new("org", kind, id, Some(1)).unwrap()
    }

    fn package() -> HandoffPackage {
        let situation = SituationReport {
            tenant: "org".into(),
            domain_id: "night".into(),
            exact_at_control_seq: 9,
            open_frontiers: vec![SourceFrontierEntry {
                source_id: 1,
                frontier_seq: 8,
            }],
            pagination_cursor: Some(at(Noun::Attempt, "a-2")),
            items: vec![
                Knowledge::Known {
                    value: SituationItem {
                        address: at(Noun::Attempt, "a-1"),
                        section: SituationSectionKind::HeldEffects,
                        summary: "held: a second key is missing".into(),
                        decision_relevance_voi: 4,
                        is_hard_floor: true,
                    },
                    basis: default_report_basis(9),
                },
                Knowledge::unknown(UnknownReason::Unavailable),
            ],
        };
        let affordance = Affordance {
            affordance_id: "get-1".into(),
            verb: "get",
            target: at(Noun::Evidence, "e-1"),
            authority_required: PurposeTag::Judge,
            cost_estimate: 3,
            expected_information_gain: 5,
            would_change: vec![at(Noun::Attempt, "a-1")],
            unsatisfied_node_id: "n-1".into(),
            is_hard_floor: false,
            rehearsable: true,
        };
        let note = Annotation::new(
            at(Noun::Annotation, "n-1"),
            "agent-1",
            [7; 32],
            AnnotationClaimClass::Hypothesis,
            vec![at(Noun::Evidence, "e-1"), at(Noun::Evidence, "e-2")],
            "the second helper never answered",
        )
        .unwrap();
        fa_handoff(
            "h-1",
            1,
            situation,
            vec![affordance],
            vec![note],
            vec![at(Noun::Attempt, "r-1")],
            9,
            &mut AddressResolver::new(),
        )
        .unwrap()
    }

    fn known(package: &mut HandoffPackage) -> &mut SituationItem {
        match &mut package.situation.items[0] {
            Knowledge::Known { value, .. } => value,
            other => panic!("expected the held item, got {other:?}"),
        }
    }

    #[test]
    fn the_seal_holds_for_the_sealed_package_and_breaks_with_any_part_of_it() {
        let sealed = package();
        assert!(sealed.seal_holds());
        assert_eq!(sealed, package(), "sealing the same twice gives the same");

        type Change = (&'static str, fn(&mut HandoffPackage));
        let changes: [Change; 27] = [
            ("handoff", |p| p.handoff_address = at(Noun::Handoff, "h-2")),
            ("exactness of the package", |p| p.exact_at_control_seq = 8),
            ("seal", |p| p.seal_digest[31] ^= 1),
            ("tenant", |p| p.situation.tenant.push('x')),
            ("domain", |p| p.situation.domain_id.push('x')),
            ("exactness", |p| p.situation.exact_at_control_seq = 8),
            ("frontier", |p| {
                p.situation.open_frontiers[0].frontier_seq = 9;
            }),
            ("no frontier", |p| p.situation.open_frontiers.clear()),
            ("cursor", |p| p.situation.pagination_cursor = None),
            ("held item gone", |p| drop(p.situation.items.remove(0))),
            ("unknown item gone", |p| drop(p.situation.items.pop())),
            ("why it is unknown", |p| {
                p.situation.items[1] = Knowledge::unknown(UnknownReason::LowerLayerUnverified);
            }),
            ("item order", |p| p.situation.items.swap(0, 1)),
            ("summary", |p| known(p).summary = "released".into()),
            ("section", |p| {
                known(p).section = SituationSectionKind::UnknownEffects;
            }),
            ("floor", |p| known(p).is_hard_floor = false),
            ("relevance", |p| known(p).decision_relevance_voi = 5),
            ("affordance", |p| p.open_affordances.clear()),
            ("verb", |p| p.open_affordances[0].verb = "resolve"),
            ("authority", |p| {
                p.open_affordances[0].authority_required = PurposeTag::Permit;
            }),
            ("cost", |p| p.open_affordances[0].cost_estimate = 4),
            ("note", |p| p.annotations.clear()),
            ("text of a note", |p| p.annotations[0].text.push('?')),
            ("class of a note", |p| {
                p.annotations[0].claim_class = AnnotationClaimClass::ObservationNote;
            }),
            ("support of a note", |p| {
                drop(p.annotations[0].supporting_addresses.pop());
            }),
            ("rehearsal", |p| p.rehearsal_addresses.clear()),
            // The same letters, cut in another place.
            ("border between fields", |p| {
                p.annotations[0].principal_id = "agent-".into();
                p.annotations[0].text.insert(0, '1');
            }),
        ];
        for (name, change) in changes {
            let mut other = sealed.clone();
            change(&mut other);
            assert_ne!(other, sealed, "{name}: the test changed nothing");
            assert!(!other.seal_holds(), "{name}");
        }
    }

    #[test]
    fn what_cannot_be_encoded_in_full_is_not_sealed_and_not_announced() {
        let mut situation = package().situation;
        if let Knowledge::Known { value, .. } = &mut situation.items[0] {
            value.summary = "x".repeat(2 * 1024 * 1024);
        }
        let mut resolver = AddressResolver::new();
        let refused = fa_handoff(
            "h-1",
            1,
            situation.clone(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            9,
            &mut resolver,
        );
        assert!(matches!(refused, Err(AnnotationError::NotSealable(_))));

        // An identifier that no address can hold is refused too, without a panic.
        situation.items.clear();
        let refused = fa_handoff(
            "",
            1,
            situation,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            9,
            &mut resolver,
        );
        assert!(matches!(refused, Err(AnnotationError::Address(_))));

        let caller = crate::address_resolver::CallerScope::full_tenant_access("org");
        assert!(!matches!(
            resolver.fa_get(&caller, &at(Noun::Handoff, "latest")),
            Knowledge::Known { .. }
        ));
    }
}
