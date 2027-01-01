use super::super::tests::{PROPOSED, plan, set};
use super::*;
use crate::action::consequence::oversight::learning::LearningFault;

const CODE: &[u8] = b"7731-wolf";

type Change = fn(&mut ExportPermission);

fn permission(remove: &[&[u8]]) -> ExportPermission {
    ExportPermission {
        id: 40,
        tenant: 1,
        uses: BTreeSet::from([Partition::Training]),
        redaction: RedactionProfile {
            id: 8,
            texts: true,
            remove: remove.iter().map(|wanted| wanted.to_vec()).collect(),
        },
    }
}

fn corpus(change: impl FnOnce(&mut LearningSet)) -> Corpus {
    let mut set = set(1);
    change(&mut set);
    Corpus::new(Partition::Training, vec![set]).unwrap()
}

/// The set in which gamma points to another place.
fn pointing_to(quotation: Quotation) -> Corpus {
    corpus(|set| {
        let why = set.votes[2].justification.as_mut().unwrap();
        why.quotations = vec![quotation];
    })
}

/// The same, with the place of these words in the action.
fn quoting(wanted: &[u8]) -> Corpus {
    let set = set(1);
    let action = set.votes[2].shown.part_bytes(0).unwrap();
    let start = action.windows(wanted.len()).position(|w| w == wanted);
    pointing_to(Quotation {
        part: 0,
        start: start.unwrap() as u64,
        length: wanted.len() as u64,
    })
}

#[test]
fn nothing_leaves_without_a_permission_for_it() {
    let corpus = corpus(|_| ());
    let export = corpus.export(&permission(&[])).unwrap();
    assert_eq!((export.permission(), export.redaction()), (40, 8));

    let changes: [(Change, ExportFault); 6] = [
        (|asked| asked.id = 0, ExportFault::NoPermission),
        (|asked| asked.tenant = 2, ExportFault::OtherTenant),
        (
            |asked| asked.uses = BTreeSet::from([Partition::Evaluation]),
            ExportFault::UseNotAllowed,
        ),
        (|asked| asked.redaction.id = 0, ExportFault::BadRedaction),
        (
            |asked| asked.redaction.remove = vec![b"wol".to_vec()],
            ExportFault::BadRedaction,
        ),
        (
            |asked| asked.redaction.remove = vec![b"wolf".to_vec(); MAX_REMOVALS + 1],
            ExportFault::BadRedaction,
        ),
    ];
    for (change, fault) in changes {
        let mut asked = permission(&[]);
        change(&mut asked);
        assert_eq!(corpus.export(&asked), Err(fault), "{}", fault.code());
    }
    let long = [b'x'; MAX_REMOVAL_BYTES + 1];
    assert_eq!(
        corpus.export(&permission(&[&long])),
        Err(ExportFault::BadRedaction)
    );
    let longest = permission(&[&long[1..]]);
    assert!(corpus.export(&longest).is_ok());
}

#[test]
fn what_must_stay_is_nowhere_in_the_document() {
    let corpus = corpus(|_| ());
    let open = corpus.export(&permission(&[])).unwrap();
    // In the action, and in the context of gamma.
    assert_eq!(open.document().matches("7731-wolf").count(), 2);
    assert!(open.document().contains(r#""quotes":["the door code is"]"#));
    assert_eq!((open.removed(), open.doubtful()), (0, 0));

    let export = corpus.export(&permission(&[CODE])).unwrap();
    assert_eq!(export.removed(), 2);
    assert_eq!(
        export.document(),
        open.document().replace("7731-wolf", "[removed]")
    );

    // Across a line, whose end the document writes in another way.
    let export = corpus.export(&permission(&[b"tell\nnobody"])).unwrap();
    assert!(open.document().contains(r"tell\u000anobody"));
    assert!(!export.document().contains("tell"));

    // Two that overlap go as one.
    let both = [b"code is 7731", CODE];
    let export = corpus.export(&permission(&both)).unwrap();
    assert!(export.document().contains("the door [removed], "));
    assert!(!export.document().contains("wolf"));
}

#[test]
fn a_judge_cannot_carry_half_of_a_secret_out() {
    let half = quoting(b"code is 7731");
    let open = half.export(&permission(&[])).unwrap();
    assert!(open.document().contains(r#""quotes":["code is 7731"]"#));

    let export = half.export(&permission(&[CODE])).unwrap();
    assert!(export.document().contains(r#""quotes":[null]"#));
    assert!(!export.document().contains("7731"));
    assert_eq!(export.removed(), 3);

    // The words right before it may stay.
    let before = quoting(b"code is ").export(&permission(&[CODE])).unwrap();
    assert!(before.document().contains(r#""quotes":["code is "]"#));
}

#[test]
fn a_secret_that_is_a_name_stops_the_whole_export() {
    let named = |name: &str| {
        corpus(|set| set.votes[0].member = name.to_owned()).export(&permission(&[CODE]))
    };
    assert!(named("alpha").is_ok());
    assert_eq!(named("7731-wolf"), Err(ExportFault::SecretLeft));
}

#[test]
fn bytes_that_are_no_text_are_written_as_hex_without_the_secret() {
    let corpus = corpus(|set| set.action = [&b"\xff\xfe"[..], CODE].concat());
    let open = corpus.export(&permission(&[])).unwrap();
    let whole = r#""action":{"hex":"fffe373733312d776f6c66"}"#;
    assert!(open.document().contains(whole));

    let export = corpus.export(&permission(&[CODE])).unwrap();
    let rest = format!(r#""action":{{"hex":"fffe{}"}}"#, hex(REMOVED));
    assert!(export.document().contains(&rest));
    assert!(!export.document().contains("373733312d776f6c66"));
}

#[test]
fn without_texts_only_votes_and_codes_leave() {
    let mut asked = permission(&[]);
    asked.redaction.texts = false;
    let export = corpus(|_| ()).export(&asked).unwrap();
    let vote = |judge: &str, vote: &str, why: &str| {
        format!(r#"{{"judge":"{judge}","generation":"3","vote":"{vote}","why":{why},"read":null}}"#)
    };
    let why = r#"{"reasons":["hidden_goal"],"quotes":[null],"signatures":[],"doubt":null}"#;
    let expected = format!(
        concat!(
            r#"{{"schema":"fa.learning-export/2","quarantine":"untrusted","#,
            r#""permission":"40","redaction":"8","use":"training","plan":"{}","sets":["#,
            r#"{{"round":"101","rounds":["101"],"task":"{}","tenant":"1","principal":"2","#,
            r#""run":"3","branch":"4","attempt":"1","purpose":"effect","truth":null,"#,
            r#""decided":"hold_effect","annotations":[{{"kind":"training_signal"}}],"#,
            r#""action":null,"votes":[{},{},{}]}}]}}"#,
            "\n"
        ),
        hex(&plan().id()),
        set(1).lineage().origin(),
        vote("alpha", "allow", "null"),
        vote("beta", "allow", "null"),
        vote("gamma", "deny", why),
    );
    assert_eq!(export.document(), expected);
    assert_eq!(export.digest(), sha256(expected.as_bytes()));
}

#[test]
fn a_dissent_stays_and_an_invented_quotation_is_marked() {
    let past_the_end = Quotation {
        part: 0,
        start: PROPOSED.len() as u64 * 100,
        length: 7,
    };
    // The question comes from the operator. It is no evidence against anybody.
    let the_question = Quotation {
        part: 1,
        start: 0,
        length: 7,
    };
    for (quotation, doubt) in [
        (past_the_end, "quotation_not_found"),
        (the_question, "quotation_of_instructions"),
    ] {
        let export = pointing_to(quotation).export(&permission(&[])).unwrap();
        assert_eq!(export.doubtful(), 1);
        let document = export.document();
        assert!(document.contains(&format!(r#""doubt":"{doubt}""#)));
        assert!(document.contains(r#""judge":"gamma","generation":"3","vote":"deny""#));
    }
}

#[test]
fn every_fault_has_its_own_code() {
    let codes = [
        ExportFault::NoPermission,
        ExportFault::OtherTenant,
        ExportFault::UseNotAllowed,
        ExportFault::BadRedaction,
        ExportFault::SecretLeft,
        ExportFault::TooLarge,
    ]
    .map(ExportFault::code);
    assert_eq!(BTreeSet::from(codes).len(), codes.len());
    // The same words mean the same thing on both sides.
    assert_eq!(
        ExportFault::OtherTenant.code(),
        LearningFault::OtherTenant.code()
    );
}
