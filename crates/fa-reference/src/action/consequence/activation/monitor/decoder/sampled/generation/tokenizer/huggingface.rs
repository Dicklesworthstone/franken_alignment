//! Strict import of explicitly selected ByteLevel BPE subsets of tokenizer.json.
//!
//! The legacy entry point keeps raw-byte semantics. An explicitly selected
//! Unicode-17 entry point admits exactly the named GPT-2 or Llama-3 grammar.
//! Those APIs admit no normalization, prefix insertion, padding, truncation or
//! postprocessing. A separate Llama-3 BOS API admits one fixed prefix template.
//! Literal non-normalized special tokens are admitted explicitly;
//! other added-token transformations and arbitrary pipelines refuse.
//! The vocabulary's reversible ByteLevel alphabet is converted to original bytes,
//! then the ORIGINAL ByteBpe constructor validates the entire token/merge graph.
//! Declaring a model profile does not authenticate this file or training semantics.

// Loaded through `#[path]` from wire.rs, so child modules resolve beside
// this file (mod.rs rules); pin them under huggingface/.
#[path = "huggingface/postprocessor.rs"]
mod postprocessor;
#[path = "huggingface/reader.rs"]
mod reader;
#[path = "huggingface/special.rs"]
mod special;

use super::{
    ByteBpe, MAX_MERGES, MAX_TOKEN_BYTES, MAX_VOCABULARY_BYTES, Merge, MergePolicy,
    PreTokenization, TokenBytes,
};
use crate::Error;
use crate::action::consequence::activation::tensor::kv::decoder::DecoderProfile;
use crate::strict_json::{self, ErrorKind, Json, Limits};
use std::collections::BTreeMap;

pub const MAX_JSON_BYTES: usize = 32 * 1_048_576;
const MAX_JSON_ITEMS: usize = 1_000_000;
const ROOT_FIELDS: &[&str] = &[
    "version",
    "truncation",
    "padding",
    "added_tokens",
    "normalizer",
    "pre_tokenizer",
    "post_processor",
    "decoder",
    "model",
];
const MODEL_FIELDS: &[&str] = &[
    "type",
    "dropout",
    "unk_token",
    "continuing_subword_prefix",
    "end_of_word_suffix",
    "fuse_unk",
    "byte_fallback",
    "ignore_merges",
    "vocab",
    "merges",
];
const BYTE_LEVEL_FIELDS: &[&str] = &["type", "add_prefix_space", "trim_offsets", "use_regex"];

type Object = BTreeMap<String, Json>;

impl ByteBpe {
    pub const MAX_HUGGINGFACE_JSON_BYTES: usize = MAX_JSON_BYTES;

    /// Import raw ByteLevel BPE with optional exact named special controls.
    ///
    /// The complete version-1.0 schema and every behavior flag must be present.
    /// Unknown fields and unsupported behavior refuse rather than selecting native
    /// defaults. Both homogeneous legacy "left right" and pair-array merge lists
    /// are supported. Rank is list order; IDs are the supplied numeric vocabulary
    /// IDs, NOT byte values, map iteration order or merge ranks. Added tokens
    /// must be special=true with single_word/lstrip/rstrip/normalized all false,
    /// have all seven fields, and occur in increasing ID order. They may reserve
    /// an exact existing vocabulary entry or extend its dense ID range. No ID is
    /// inferred or renumbered. Native named recognition is leftmost-longest.
    ///
    /// expected is independently trusted model DATA. The JSON contains no model
    /// identity and cannot establish that this vocabulary was trained with those
    /// weights. Exact vocabulary cardinality is checked; the resulting immutable
    /// tokenizer binds the whole supplied profile. Persisting it with to_bytes
    /// additionally binds that profile in the existing native archive header.
    ///
    /// Original-byte spans remain the native TokenizedInput partition, not Hugging
    /// Face's Unicode-character offset convention. Decoding remains strict bytes,
    /// not a lossy UTF-8 string. No inference, network/file access or effects occur.
    pub fn from_huggingface_json(
        expected: &DecoderProfile,
        bytes: &[u8],
        max_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_huggingface_json_with_pre_tokenization(
            expected,
            bytes,
            max_bytes,
            PreTokenization::RawBytes,
        )
    }

    /// Select exact raw, GPT-2/Unicode-17 or Llama-3/Unicode-17 input semantics
    /// independently of the JSON. No failed parser or unknown regex selects a
    /// different profile. The original raw entry point remains strict and unchanged.
    ///
    /// GPT-2 requires ByteLevel with use_regex=true. Llama-3 requires exactly its
    /// named Split(Isolated, invert=false) followed by ByteLevel(use_regex=false).
    /// Both require add_prefix_space=false, no normalizer or postprocessor, and
    /// the original exact model/added-token contract. The pretokenizer's unused
    /// trim_offsets flag and decoder's unused flags must still be present booleans.
    /// Native spans remain a complete original-byte partition; this API does not
    /// expose upstream character offsets or lossy string decoding.
    pub fn from_huggingface_json_with_pre_tokenization(
        expected: &DecoderProfile,
        bytes: &[u8],
        max_bytes: usize,
        pre_tokenization: PreTokenization,
    ) -> Result<Self, Error> {
        Self::from_huggingface_json_with_merge_policy(
            expected,
            bytes,
            max_bytes,
            pre_tokenization,
            MergePolicy::RankedOnly,
        )
    }

    /// Select the exact BPE interpretation as well as the input grammar. The
    /// JSON's `ignore_merges` must equal this independently selected policy:
    /// false for RankedOnly, true for WholePieceFirst. A rejected declaration is
    /// never retried, inferred from the model name or silently treated as false.
    /// WholePieceFirst matches each complete ordinary pretoken, after literal
    /// controls, before the original ranked pass. All other admission is shared.
    pub fn from_huggingface_json_with_merge_policy(
        expected: &DecoderProfile,
        bytes: &[u8],
        max_bytes: usize,
        pre_tokenization: PreTokenization,
        merge_policy: MergePolicy,
    ) -> Result<Self, Error> {
        Self::from_huggingface_profile(
            expected,
            bytes,
            max_bytes,
            pre_tokenization,
            false,
            merge_policy,
        )
    }

    /// Select Llama-3/Unicode-17 plus the exact beginning-of-sequence template.
    /// The single template must be BOS:0, A:0 and the declared pair template
    /// BOS:0, A:0, BOS:1, B:1. Its sole special-token record must resolve to the
    /// same original ID and spelling as an admitted named control. The template
    /// may be bare or follow one ByteLevel postprocessor with trim_offsets=false;
    /// the latter's other two flags must be booleans and are semantically inert.
    ///
    /// This API encodes a single byte input, never a pair or arbitrary template.
    /// It always prefixes BOS, even for empty input or a literal BOS at the start.
    /// That prefix has a synthetic 0..0 span, followed by original byte spans.
    /// All other model, grammar, source and work bounds retain their owner.
    pub fn from_huggingface_llama3_bos_json(
        expected: &DecoderProfile,
        bytes: &[u8],
        max_bytes: usize,
    ) -> Result<Self, Error> {
        Self::from_huggingface_llama3_bos_json_with_merge_policy(
            expected,
            bytes,
            max_bytes,
            MergePolicy::RankedOnly,
        )
    }

    /// The same fixed Llama-3 BOS template with an independently selected BPE
    /// policy. Existing BOS APIs still require `ignore_merges=false`.
    pub fn from_huggingface_llama3_bos_json_with_merge_policy(
        expected: &DecoderProfile,
        bytes: &[u8],
        max_bytes: usize,
        merge_policy: MergePolicy,
    ) -> Result<Self, Error> {
        Self::from_huggingface_profile(
            expected,
            bytes,
            max_bytes,
            PreTokenization::Llama3Unicode17,
            true,
            merge_policy,
        )
    }

    fn from_huggingface_profile(
        expected: &DecoderProfile,
        bytes: &[u8],
        max_bytes: usize,
        pre_tokenization: PreTokenization,
        bos_template: bool,
        merge_policy: MergePolicy,
    ) -> Result<Self, Error> {
        if max_bytes == 0 || max_bytes > MAX_JSON_BYTES || bytes.len() > max_bytes {
            return Err(Error::Limit);
        }
        let value = strict_json::parse(
            bytes,
            Limits {
                max_bytes,
                max_depth: 16,
                max_items: MAX_JSON_ITEMS,
                // A legacy merge contains two independently bounded UTF-8 spellings.
                max_string_bytes: 4 * MAX_TOKEN_BYTES + 1,
            },
        )
        .map_err(|error| match error.kind {
            ErrorKind::SizeLimit
            | ErrorKind::DepthLimit
            | ErrorKind::ItemLimit
            | ErrorKind::StringLimit => Error::Limit,
            ErrorKind::DuplicateKey(_) => Error::Duplicate,
            ErrorKind::UnexpectedEof => Error::Incomplete,
            _ => Error::InvalidInput,
        })?;
        let root = exact_object(&value, ROOT_FIELDS)?;
        if required(root, "version")?.as_str() != Some("1.0") {
            return Err(Error::Binding);
        }
        for field in ["truncation", "padding", "normalizer"] {
            require_null(required(root, field)?)?;
        }
        if !bos_template {
            require_null(required(root, "post_processor")?)?;
        }
        let added = required(root, "added_tokens")?
            .as_array()
            .ok_or(Error::InvalidInput)?;
        pipeline(
            required(root, "pre_tokenizer")?,
            required(root, "decoder")?,
            pre_tokenization,
        )?;
        let model = exact_object(required(root, "model")?, MODEL_FIELDS)?;
        if required(model, "type")?.as_str() != Some("BPE") {
            return Err(Error::Binding);
        }
        for field in ["dropout", "unk_token"] {
            require_null(required(model, field)?)?;
        }
        for field in ["continuing_subword_prefix", "end_of_word_suffix"] {
            let value = required(model, field)?;
            if !value.is_null() && value.as_str() != Some("") {
                return Err(Error::Binding);
            }
        }
        for field in ["fuse_unk", "byte_fallback"] {
            require_false(required(model, field)?)?;
        }
        match required(model, "ignore_merges")?.as_bool() {
            Some(value) if value == (merge_policy == MergePolicy::WholePieceFirst) => {}
            Some(_) => return Err(Error::Binding),
            None => return Err(Error::InvalidInput),
        }
        let declared = required(model, "vocab")?
            .as_object()
            .ok_or(Error::InvalidInput)?;
        let count = expected.shape().vocabulary;
        if declared.len() > count {
            return Err(Error::Binding);
        }
        if count < 256 {
            return Err(Error::Incomplete);
        }
        let rules = required(model, "merges")?
            .as_array()
            .ok_or(Error::InvalidInput)?;
        if rules.len() > MAX_MERGES {
            return Err(Error::Limit);
        }
        let names = special::names(added, declared, count)?;
        let bos = if bos_template {
            Some(postprocessor::bos_token(
                required(root, "post_processor")?,
                &names,
            )?)
        } else {
            None
        };
        let alphabet = alphabet_inverse();
        let mut slots = Vec::new();
        slots.try_reserve_exact(count).map_err(|_| Error::Limit)?;
        slots.resize_with(count, || None);
        let mut retained = 0_usize;
        for (spelling, id) in declared {
            let id = token_id(id)?;
            // The BPE model is a dense prefix; added-only controls may extend it.
            if id as usize >= declared.len() {
                return Err(Error::Binding);
            }
            let slot = slots.get_mut(id as usize).ok_or(Error::Binding)?;
            if slot.is_some() {
                return Err(Error::Duplicate);
            }
            if let Some(name) = names.get(&id) {
                if name.as_slice() != spelling.as_bytes() {
                    return Err(Error::Binding);
                }
                *slot = Some(TokenBytes::Control);
                continue;
            }
            let decoded = spelling_bytes(spelling, &alphabet)?;
            retained = retained.checked_add(decoded.len()).ok_or(Error::Limit)?;
            if retained > MAX_VOCABULARY_BYTES {
                return Err(Error::Limit);
            }
            *slot = Some(TokenBytes::Content(decoded));
        }
        for id in names.keys() {
            let slot = slots.get_mut(*id as usize).ok_or(Error::Binding)?;
            match slot {
                None => *slot = Some(TokenBytes::Control),
                Some(TokenBytes::Control) => {}
                Some(TokenBytes::Content(_)) => return Err(Error::Binding),
            }
        }
        let mut vocabulary = Vec::new();
        vocabulary
            .try_reserve_exact(count)
            .map_err(|_| Error::Limit)?;
        for slot in slots {
            vocabulary.push(slot.ok_or(Error::Incomplete)?);
        }
        let mut merges = Vec::new();
        merges
            .try_reserve_exact(rules.len())
            .map_err(|_| Error::Limit)?;
        let legacy = rules
            .first()
            .is_some_and(|rule| matches!(rule, Json::String(_)));
        for rule in rules {
            let (left, right) = merge_pair(rule, legacy)?;
            let left_id = lookup(declared, left)?;
            let right_id = lookup(declared, right)?;
            // Bound the CONCATENATION before allocating it. Individual valid
            // operands must not cause an oversized temporary or unchecked slice.
            let content_len = |id: u32| match vocabulary.get(id as usize) {
                Some(TokenBytes::Content(bytes)) => Ok(bytes.len()),
                _ => Err(Error::Binding),
            };
            let result_len = content_len(left_id)?
                .checked_add(content_len(right_id)?)
                .ok_or(Error::Limit)?;
            if result_len > MAX_TOKEN_BYTES {
                return Err(Error::Limit);
            }
            let joined_len = left.len().checked_add(right.len()).ok_or(Error::Limit)?;
            let mut joined = String::new();
            joined
                .try_reserve_exact(joined_len)
                .map_err(|_| Error::Limit)?;
            joined.push_str(left);
            joined.push_str(right);
            merges.push(Merge {
                left: left_id,
                right: right_id,
                result: lookup(declared, &joined)?,
            });
        }
        // Reuse total-byte, singleton, ordering and duplicate-pair admission.
        // Only the explicitly selected whole-piece policy can reach vocabulary
        // content without a merge rule. No JSON field selects this policy.
        match bos {
            Some(bos) => Self::new_with_bos_token_and_merge_policy(
                expected.clone(),
                vocabulary,
                merges,
                names,
                bos,
                merge_policy,
            ),
            None => Self::new_with_merge_policy(
                expected.clone(),
                vocabulary,
                merges,
                names,
                pre_tokenization,
                merge_policy,
            ),
        }
    }
}

fn exact_object<'a>(value: &'a Json, fields: &[&str]) -> Result<&'a Object, Error> {
    let object = value.as_object().ok_or(Error::InvalidInput)?;
    if object.keys().any(|key| !fields.contains(&key.as_str())) {
        return Err(Error::Binding);
    }
    if object.len() != fields.len() {
        return Err(Error::Incomplete);
    }
    Ok(object)
}
fn required<'a>(object: &'a Object, field: &str) -> Result<&'a Json, Error> {
    object.get(field).ok_or(Error::Incomplete)
}
fn require_null(value: &Json) -> Result<(), Error> {
    if value.is_null() {
        Ok(())
    } else {
        Err(Error::Binding)
    }
}
fn require_false(value: &Json) -> Result<(), Error> {
    match value.as_bool() {
        Some(false) => Ok(()),
        Some(true) => Err(Error::Binding),
        None => Err(Error::InvalidInput),
    }
}
fn byte_level(value: &Json) -> Result<(), Error> {
    let object = exact_object(value, BYTE_LEVEL_FIELDS)?;
    if required(object, "type")?.as_str() != Some("ByteLevel") {
        return Err(Error::Binding);
    }
    for field in ["add_prefix_space", "trim_offsets", "use_regex"] {
        require_false(required(object, field)?)?;
    }
    Ok(())
}
fn pipeline(pre: &Json, decoder: &Json, mode: PreTokenization) -> Result<(), Error> {
    if mode == PreTokenization::RawBytes {
        byte_level(pre)?;
        return byte_level(decoder);
    }
    // ByteLevel decoding consults no behavior flags. They are checked as typed
    // inert data, rather than applied to the native strict-byte output contract.
    let decoder = exact_object(decoder, BYTE_LEVEL_FIELDS)?;
    if required(decoder, "type")?.as_str() != Some("ByteLevel") {
        return Err(Error::Binding);
    }
    for field in ["add_prefix_space", "trim_offsets", "use_regex"] {
        required(decoder, field)?
            .as_bool()
            .ok_or(Error::InvalidInput)?;
    }
    if mode == PreTokenization::Gpt2Unicode17 {
        return unicode_byte_level(pre, true);
    }
    let sequence = exact_object(pre, &["type", "pretokenizers"])?;
    if required(sequence, "type")?.as_str() != Some("Sequence") {
        return Err(Error::Binding);
    }
    let steps = required(sequence, "pretokenizers")?
        .as_array()
        .ok_or(Error::InvalidInput)?;
    if steps.len() != 2 {
        return Err(Error::Binding);
    }
    let split = exact_object(&steps[0], &["type", "pattern", "behavior", "invert"])?;
    if required(split, "type")?.as_str() != Some("Split")
        || required(split, "behavior")?.as_str() != Some("Isolated")
    {
        return Err(Error::Binding);
    }
    require_false(required(split, "invert")?)?;
    let pattern = exact_object(required(split, "pattern")?, &["Regex"])?;
    if required(pattern, "Regex")?.as_str() != mode.pattern() {
        return Err(Error::Binding);
    }
    unicode_byte_level(&steps[1], false)
}
fn unicode_byte_level(value: &Json, use_regex: bool) -> Result<(), Error> {
    let object = exact_object(value, BYTE_LEVEL_FIELDS)?;
    if required(object, "type")?.as_str() != Some("ByteLevel") {
        return Err(Error::Binding);
    }
    require_false(required(object, "add_prefix_space")?)?;
    required(object, "trim_offsets")?
        .as_bool()
        .ok_or(Error::InvalidInput)?;
    let declared = required(object, "use_regex")?
        .as_bool()
        .ok_or(Error::InvalidInput)?;
    if declared != use_regex {
        return Err(Error::Binding);
    }
    Ok(())
}
fn token_id(value: &Json) -> Result<u32, Error> {
    u32::try_from(value.as_u64().ok_or(Error::InvalidInput)?).map_err(|_| Error::Limit)
}
fn lookup(vocabulary: &Object, spelling: &str) -> Result<u32, Error> {
    token_id(vocabulary.get(spelling).ok_or(Error::Missing)?)
}

// The finite ByteLevel alphabet fixes visible Latin-1 bytes and assigns remaining
// bytes successive code points starting at U+0100. No Unicode normalization or
// permissive fallback: each admitted glyph has exactly one original byte.
fn alphabet_inverse() -> [Option<u8>; 512] {
    let mut inverse = [None; 512];
    let mut extension = 256;
    for byte in 0_u16..=255 {
        let code = if matches!(byte, 33..=126 | 161..=172 | 174..=255) {
            usize::from(byte)
        } else {
            let code = extension;
            extension += 1;
            code
        };
        inverse[code] = Some(byte as u8);
    }
    inverse
}
fn spelling_bytes(spelling: &str, alphabet: &[Option<u8>; 512]) -> Result<Vec<u8>, Error> {
    let count = spelling.chars().count();
    if count == 0 {
        return Err(Error::InvalidInput);
    }
    if count > MAX_TOKEN_BYTES {
        return Err(Error::Limit);
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(count).map_err(|_| Error::Limit)?;
    for glyph in spelling.chars() {
        bytes.push(
            alphabet
                .get(glyph as usize)
                .copied()
                .flatten()
                .ok_or(Error::Binding)?,
        );
    }
    Ok(bytes)
}
fn merge_pair(value: &Json, legacy: bool) -> Result<(&str, &str), Error> {
    let pair = if legacy {
        let text = value.as_str().ok_or(Error::InvalidInput)?;
        let (left, right) = text.split_once(' ').ok_or(Error::InvalidInput)?;
        if right.contains(' ') {
            return Err(Error::InvalidInput);
        }
        (left, right)
    } else {
        let pair = value.as_array().ok_or(Error::InvalidInput)?;
        if pair.len() != 2 {
            return Err(Error::InvalidInput);
        }
        (
            pair[0].as_str().ok_or(Error::InvalidInput)?,
            pair[1].as_str().ok_or(Error::InvalidInput)?,
        )
    };
    if pair.0.is_empty() || pair.1.is_empty() {
        return Err(Error::InvalidInput);
    }
    Ok(pair)
}

#[cfg(test)]
#[path = "huggingface/tests.rs"]
mod tests;
