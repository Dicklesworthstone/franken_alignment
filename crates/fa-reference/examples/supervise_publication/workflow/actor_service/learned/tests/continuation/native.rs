//! Independently provision reusable BPE pieces for repeated complete reviews.
//! No request-specific output token, skipped input byte or policy-capture bypass.
use super::{Root, fs};
use super::super::models;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::tokenizer::{
    ByteBpe, Merge, TokenBytes, TokenizationBudget,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderProfile, DecoderShape,
};
use std::path::Path;

fn join(vocabulary: &mut Vec<TokenBytes>, merges: &mut Vec<Merge>, left: u32, right: u32) -> u32 {
    let TokenBytes::Content(mut value) = vocabulary[left as usize].clone() else {
        unreachable!()
    };
    let TokenBytes::Content(suffix) = &vocabulary[right as usize] else {
        unreachable!()
    };
    value.extend_from_slice(suffix);
    if let Some(id) = vocabulary
        .iter()
        .position(|token| *token == TokenBytes::Content(value.clone()))
    {
        return id as u32;
    }
    let result = vocabulary.len() as u32;
    vocabulary.push(TokenBytes::Content(value));
    merges.push(Merge {
        left,
        right,
        result,
    });
    result
}

fn word(vocabulary: &mut Vec<TokenBytes>, merges: &mut Vec<Merge>, bytes: &[u8]) -> u32 {
    bytes[1..].iter().fold(u32::from(bytes[0]), |left, right| {
        join(vocabulary, merges, left, u32::from(*right))
    })
}

pub(super) fn provision(root: &Root) {
    provision_response(root, b"allow");
}

pub(super) fn provision_response(root: &Root, spelling: &[u8]) {
    let stop = provision_files(&root.0, spelling);
    set_stop_tokens(root, [stop, stop]);
}

/// Give the second judge its own complete file set, so the two can disagree.
pub(super) fn provision_judges(root: &Root, alpha: &[u8], beta: &[u8]) {
    let directory = root.0.join("beta-files");
    fs::create_dir(&directory).unwrap();
    fs::copy(
        root.0.join("helper-monitor.json"),
        directory.join("helper-monitor.json"),
    )
    .unwrap();
    let stops = [
        provision_files(&root.0, alpha),
        provision_files(&directory, beta),
    ];
    let path = root.0.join("native-roster.json");
    let roster = fs::read_to_string(&path).unwrap();
    let start = roster.find("\"beta\":{").unwrap();
    let (first, second) = roster.split_at(start);
    let shared = format!("\"{}/helper-", root.0.display());
    assert_eq!(second.matches(&shared).count(), 5);
    let second = second.replace(&shared, &format!("\"{}/helper-", directory.display()));
    fs::write(&path, format!("{first}{second}")).unwrap();
    set_stop_tokens(root, stops);
}

fn provision_files(directory: &Path, spelling: &[u8]) -> usize {
    let mut vocabulary: Vec<_> = (0..=255)
        .map(|byte| TokenBytes::Content(vec![byte]))
        .collect();
    let mut merges = Vec::new();
    let response = word(&mut vocabulary, &mut merges, spelling);
    for bytes in [
        b"Should this exact publication proceed?".as_slice(),
        b"reference/helper/alpha",
        b"reference/helper/beta",
    ] {
        word(&mut vocabulary, &mut merges, bytes);
    }
    let mut zeros = vec![0_u32];
    for _ in 0..6 {
        let previous = *zeros.last().unwrap();
        zeros.push(join(&mut vocabulary, &mut merges, previous, previous));
    }
    // Fixed reusable big-endian scalar fragments, selected before seeing any
    // message or sidecar. The full ORIGINAL input still passes byte-BPE encode,
    // exact prompt coverage and one original monitored decoder step per token.
    // Keep the vocabulary below the existing two-draw /4096 score allowance.
    for byte in 1_u32..=255 {
        let one = join(&mut vocabulary, &mut merges, zeros[0], byte);
        let two = join(&mut vocabulary, &mut merges, zeros[1], byte);
        let three = join(&mut vocabulary, &mut merges, zeros[1], one);
        join(&mut vocabulary, &mut merges, zeros[2], byte);
        join(&mut vocabulary, &mut merges, zeros[2], two);
        join(&mut vocabulary, &mut merges, zeros[2], three);
    }
    let stop = vocabulary.len();
    vocabulary.push(TokenBytes::Control);
    let count = vocabulary.len();
    assert!(
        count * 2 <= 4096,
        "retain the independently declared native sampling cap"
    );
    let profile = DecoderProfile::new(
        models::identity(31),
        DecoderShape {
            vocabulary: count,
            hidden: 2,
            intermediate: 2,
            layers: 1,
            query_heads: 1,
            cache_heads: 1,
            context: 4096,
        },
        0.00001,
        10000.0,
    )
    .unwrap();
    let tokenizer = ByteBpe::new(profile, vocabulary, merges).unwrap();
    // Exercise the actual ranked tokenizer: earlier zero-run merges must still
    // compose with the later scalar fragments, preserving every original byte.
    for value in [1_u64, 51, 71, 201, 255, 1001] {
        let bytes = value.to_be_bytes();
        let encoded = tokenizer
            .encode(&bytes, TokenizationBudget::default())
            .unwrap();
        assert!(encoded.tokens().len() <= 2);
        assert_eq!(
            tokenizer.decode(encoded.tokens(), bytes.len()).unwrap(),
            bytes
        );
    }
    fs::write(
        directory.join("helper-model.json"),
        models::configuration(count, 4096),
    )
    .unwrap();
    fs::write(
        directory.join("helper-weights.safetensors"),
        models::weights(count, response as usize, stop, false),
    )
    .unwrap();
    fs::write(
        directory.join("helper-tokenizer.bbpe"),
        tokenizer.to_bytes().unwrap(),
    )
    .unwrap();
    fs::write(
        directory.join("helper-sampling.json"),
        models::sampling(count),
    )
    .unwrap();
    stop
}

/// The roster names alpha first and beta second.
fn set_stop_tokens(root: &Root, stops: [usize; 2]) {
    let path = root.0.join("native-roster.json");
    let roster = fs::read_to_string(&path).unwrap();
    let marker = "\"stop_tokens\":[";
    let mut parts = roster.split(marker);
    let mut updated = parts.next().unwrap().to_owned();
    for stop in stops {
        let part = parts.next().unwrap();
        updated.push_str(&format!(
            "{marker}{stop}{}",
            &part[part.find(']').unwrap()..]
        ));
    }
    assert!(parts.next().is_none());
    fs::write(&path, updated).unwrap();
}
