//! Same synthetic two-token helper construction as the existing native fixture.
//! Real original tokenization/inference/monitoring supplies the parsed verdict.
use fa_reference::action::consequence::activation::monitor::decoder::sampled::{
    MonitoredSampledDecoder,
    generation::{
        GenerationBudget, MAX_SAMPLING_ENTRIES,
        text::TextDecoder,
        tokenizer::{ByteBpe, Merge, TokenBytes, TokenizationBudget},
    },
};
use fa_reference::action::consequence::activation::probe::LinearProbe;
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderIdentity, DecoderLayerWeights, DecoderModel, DecoderProfile, DecoderShape,
    MAX_DECODER_PRODUCTS,
    sampling::{SamplingPolicy, SamplingStart},
};
use fa_reference::action::consequence::activation::{
    HEADER_BYTES,
    monitor::{RefinementBudget, RefinementMonitor},
};
use fa_reference::action::consequence::oversight::helper_client::native::{
    NativeEvaluator, NativeHelperPolicy,
};
use fa_reference::full_input::InputProfileBinding;
use std::collections::BTreeMap;

pub(super) fn evaluator(binding: InputProfileBinding) -> NativeEvaluator {
    let mut vocabulary: Vec<_> = (0..=255)
        .map(|byte| TokenBytes::Content(vec![byte]))
        .collect();
    let mut merges = Vec::new();
    let word = b"allow";
    let mut response = u32::from(word[0]);
    for end in 2..=word.len() {
        let id = vocabulary.len() as u32;
        vocabulary.push(TokenBytes::Content(word[..end].to_vec()));
        merges.push(Merge {
            left: response,
            right: u32::from(word[end - 1]),
            result: id,
        });
        response = id;
    }
    let stop = vocabulary.len() as u32;
    vocabulary.push(TokenBytes::Control);
    let count = vocabulary.len();
    let profile = DecoderProfile::new(
        DecoderIdentity {
            tenant: 1,
            model: 2,
            model_generation: 3,
            tokenizer_generation: 4,
            profile_generation: 5,
        },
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
    let tokenizer = ByteBpe::new(profile.clone(), vocabulary, merges).unwrap();
    let mut embeddings = vec![0.0; count * 2];
    for id in 0..count {
        embeddings[id * 2] = 1.0;
    }
    embeddings[response as usize * 2] = -1.0;
    embeddings[response as usize * 2 + 1] = -1.0;
    let mut output = vec![0.0; count * 2];
    output[response as usize * 2] = 10.0;
    output[stop as usize * 2] = -10.0;
    output[stop as usize * 2 + 1] = -10.0;
    let model = DecoderModel::new(
        profile.clone(),
        embeddings,
        vec![DecoderLayerWeights {
            attention_norm: vec![1.0; 2],
            queries: vec![0.0; 4],
            keys: vec![0.0; 4],
            values: vec![0.0; 4],
            attention_output: vec![0.0; 4],
            feed_forward_norm: vec![1.0; 2],
            gate: vec![0.0; 4],
            up: vec![0.0; 4],
            down: vec![0.0; 4],
        }],
        vec![1.0; 2],
        output,
    )
    .unwrap();
    // Admit the finite context's exact residual monitoring cost up front:
    // one full-precision block and one two-coordinate probe per original token.
    let shape = profile.shape();
    let allowance = RefinementBudget {
        encoded_bytes: shape.context * (HEADER_BYTES + shape.hidden * std::mem::size_of::<f32>()),
        probe_coordinates: shape.context * shape.hidden,
    };
    let probe = LinearProbe::new(
        1,
        1,
        model.residual_contract(1).unwrap().profile(),
        &[-1.0, -1.0],
        0.0,
        100.0,
    )
    .unwrap();
    let monitor = RefinementMonitor::new(vec![probe], vec![23], allowance).unwrap();
    let sampling = SamplingStart {
        policy: SamplingPolicy::new(1, 1, count, 1.0, 1, 1.0).unwrap(),
        stream: 10,
        seed: 11,
    };
    let decoder = MonitoredSampledDecoder::new(
        model,
        12,
        13,
        BTreeMap::from([(1, monitor)]),
        allowance,
        sampling,
    )
    .unwrap();
    NativeEvaluator::new(
        TextDecoder::new(decoder, tokenizer).unwrap(),
        NativeHelperPolicy {
            input_profile: binding,
            decoder_profile: profile,
            max_new_tokens: 2,
            stop_tokens: vec![stop],
            tokenization: TokenizationBudget::default(),
            generation: GenerationBudget {
                scalar_products: MAX_DECODER_PRODUCTS,
                sampling_entries: MAX_SAMPLING_ENTRIES,
            },
            max_output_bytes: 128,
        },
    )
    .unwrap()
}
