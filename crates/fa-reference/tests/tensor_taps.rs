//! What a host has to say about a tensor before it is read, and what is refused because of it
//! (FA-085, plan section 10.6). Shapes and strides as such are attacked in `hostile_shapes.rs`.

#[path = "support/hostile.rs"]
mod hostile;

use fa_reference::Error;
use fa_reference::action::consequence::activation::tensor::kv::{
    KvAppend, KvBudget, KvCapture, KvContract,
};
use fa_reference::action::consequence::activation::tensor::tap::{
    Architecture, Axis, Device, Mask, TAP_LIMITS, TapDescriptor, TapField, TapProfile, TapRefusal,
    TappedTensor,
};
use fa_reference::action::consequence::activation::tensor::{
    BufferIdentity, ByteOrder, MAX_HOST_BYTES, ScalarEncoding, TensorCapture, TensorContract,
};
use fa_reference::action::consequence::activation::{CaptureProfile, ProgressiveFrame};
use hostile::*;

const SEED: u64 = 20_270_101;
/// Four heads that ask share two heads of the cache.
const QUERY_HEADS: usize = 4;

fn contract(tap: u64, heads: usize, channels: usize) -> TensorContract {
    let profile = CaptureProfile {
        tenant: 1,
        model: 2,
        model_generation: 3,
        tap,
        layout_generation: 5,
    };
    let (encoding, order) = (ScalarEncoding::Binary32, ByteOrder::Little);
    TensorContract::new(profile, encoding, order, heads, channels).unwrap()
}

fn keys() -> TapProfile {
    TapProfile::new(contract(4, 2, 2), 11, TappedTensor::CacheKeys, QUERY_HEADS).unwrap()
}

/// Keys of the twelfth layer as PyTorch keeps them, with the heads outside of the tokens.
fn said() -> TapDescriptor {
    TapDescriptor {
        tenant: 1,
        model: 2,
        model_generation: 3,
        layout_generation: 5,
        architecture: Architecture::Transformer,
        layer: 11,
        first_layer: 0,
        tensor: TappedTensor::CacheKeys,
        axes: vec![Axis::Batch, Axis::CacheHead, Axis::Token, Axis::Channel],
        shape: vec![1, 2, 2, 2],
        byte_strides: vec![32, 16, 8, 4],
        byte_offset: 0,
        byte_length: 32,
        encoding: ScalarEncoding::Binary32,
        byte_order: ByteOrder::Little,
        query_heads: 4,
        device: Device::HostMemory,
        mask: Mask::Unmasked,
        buffer: BufferIdentity {
            object: 7,
            generation: 8,
        },
        first_position: 100,
    }
}

/// Head 1, token 0, channel 1 holds 101.
fn bytes() -> Vec<u8> {
    [0_f32, 1.0, 10.0, 11.0, 100.0, 101.0, 110.0, 111.0]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect()
}

fn read(capture: &TensorCapture) -> Vec<f32> {
    let source = capture.source();
    let block = source
        .verify_block(&source.encode_initial(23).unwrap())
        .unwrap();
    let frame = ProgressiveFrame::from_initial(&block).unwrap();
    frame.exact_values().unwrap()
}

/// The whole way from the message of the host to the numbers of one token.
fn shown(
    profile: &TapProfile,
    said: &TapDescriptor,
    bytes: &[u8],
    token: usize,
) -> Result<TensorCapture, TapRefusal> {
    let agreed = profile.agree(&TapDescriptor::decode(said.encode().as_bytes())?)?;
    let tensor = agreed.tensor(bytes)?;
    let chosen = agreed.selection(0, token, 6, 1);
    Ok(profile.contract().capture(tensor, chosen).unwrap())
}

#[test]
fn heads_and_tokens_are_told_apart_by_their_names() {
    let capture = shown(&keys(), &said(), &bytes(), 1).unwrap();
    assert_eq!(read(&capture), [10.0, 11.0, 110.0, 111.0]);
    assert_eq!(capture.source().identity().position, 101);
    assert_eq!(
        capture.receipt().buffer(),
        BufferIdentity {
            object: 7,
            generation: 8
        }
    );
    assert_eq!(capture.receipt().source_bytes_read(), 16);

    // The same numbers everywhere. Only the names of two axes are exchanged.
    let mut tokens_outside = said();
    tokens_outside.axes.swap(1, 2);
    let capture = shown(&keys(), &tokens_outside, &bytes(), 1).unwrap();
    assert_eq!(read(&capture), [100.0, 101.0, 110.0, 111.0]);
}

#[test]
fn only_the_tensor_that_was_chosen_is_agreed_on() {
    use TapRefusal::{Axes, Differs, Layout, Unsupported};
    type Change = fn(&mut TapDescriptor);
    let changes: [(Change, TapRefusal); 31] = [
        (
            |it| it.architecture = Architecture::MixtureOfExperts,
            Unsupported(TapField::Architecture),
        ),
        (
            |it| it.architecture = Architecture::RecurrentState,
            Unsupported(TapField::Architecture),
        ),
        (
            |it| it.architecture = Architecture::MultimodalInput,
            Unsupported(TapField::Architecture),
        ),
        (
            |it| it.device = Device::Accelerator,
            Unsupported(TapField::Device),
        ),
        (|it| it.mask = Mask::Padding, Unsupported(TapField::Mask)),
        (
            |it| (it.layer, it.first_layer) = (13, 2),
            Unsupported(TapField::FirstLayer),
        ),
        (|it| it.tenant = 9, Differs(TapField::Tenant)),
        (|it| it.model = 9, Differs(TapField::Model)),
        (
            |it| it.model_generation = 2,
            Differs(TapField::ModelGeneration),
        ),
        (
            |it| it.layout_generation = 6,
            Differs(TapField::LayoutGeneration),
        ),
        (|it| it.layer = 10, Differs(TapField::Layer)),
        // The twelfth layer, called 11 by a host that begins with 0, is not the eleventh.
        (|it| it.first_layer = 1, Differs(TapField::Layer)),
        (
            |it| (it.layer, it.first_layer) = (0, 1),
            Differs(TapField::Layer),
        ),
        (
            |it| it.tensor = TappedTensor::CacheValues,
            Differs(TapField::Tensor),
        ),
        (
            |it| it.tensor = TappedTensor::ResidualOutput,
            Differs(TapField::Tensor),
        ),
        (
            |it| it.encoding = ScalarEncoding::BFloat16,
            Differs(TapField::Encoding),
        ),
        (
            |it| it.byte_order = ByteOrder::Big,
            Differs(TapField::ByteOrder),
        ),
        // The heads of the cache in place of the heads that ask.
        (|it| it.query_heads = 2, Differs(TapField::QueryHeads)),
        (|it| it.shape[1] = 1, Differs(TapField::CacheHeads)),
        (|it| it.shape[3] = 1, Differs(TapField::Channels)),
        (
            |it| {
                it.axes.pop();
                it.shape.pop();
                it.byte_strides.pop();
            },
            Axes,
        ),
        (
            |it| {
                it.shape.pop();
            },
            Axes,
        ),
        (
            |it| {
                it.byte_strides.pop();
            },
            Axes,
        ),
        (|it| it.axes[0] = Axis::Token, Axes),
        (|it| it.byte_strides[3] = 2, Layout(Error::InvalidInput)),
        (|it| it.shape[2] = u64::MAX, Layout(Error::Overflow)),
        (|it| it.shape[2] = 0, Layout(Error::InvalidInput)),
        (|it| it.byte_length = 31, Layout(Error::Incomplete)),
        (
            |it| it.byte_length = MAX_HOST_BYTES as u64 + 1,
            Layout(Error::Limit),
        ),
        (|it| it.buffer.object = 0, Layout(Error::InvalidInput)),
        (|it| it.buffer.generation = 0, Layout(Error::InvalidInput)),
    ];
    for (number, (change, refusal)) in changes.into_iter().enumerate() {
        let mut other = said();
        change(&mut other);
        let refused = shown(&keys(), &other, &bytes(), 1).expect_err("it was read");
        assert_eq!(refused, refusal, "change {number}");
    }

    // The same layer by its other name, no batch, and a buffer that holds more than the tensor.
    let mut other = said();
    (other.layer, other.first_layer) = (12, 1);
    other.axes.remove(0);
    other.shape.remove(0);
    other.byte_strides.remove(0);
    other.byte_length = 40;
    let mut longer = bytes();
    longer.extend([0xff; 8]);
    let capture = shown(&keys(), &other, &longer, 1).unwrap();
    assert_eq!(read(&capture), [10.0, 11.0, 110.0, 111.0]);
    for length in [39, 41] {
        longer.resize(length, 0);
        assert_eq!(
            shown(&keys(), &other, &longer, 1).unwrap_err(),
            TapRefusal::Length
        );
    }
}

#[test]
fn a_tensor_without_heads_says_so() {
    let output = |heads, query_heads| {
        TapProfile::new(
            contract(4, heads, 2),
            0,
            TappedTensor::ResidualOutput,
            query_heads,
        )
    };
    assert_eq!(output(2, 0).unwrap_err(), Error::InvalidInput);
    assert_eq!(output(1, 4).unwrap_err(), Error::InvalidInput);
    let output = output(1, 0).unwrap();
    let mut residual = TapDescriptor {
        layer: 0,
        tensor: TappedTensor::ResidualOutput,
        axes: vec![Axis::Token, Axis::Channel],
        shape: vec![4, 2],
        byte_strides: vec![8, 4],
        query_heads: 0,
        ..said()
    };
    let capture = shown(&output, &residual, &bytes(), 2).unwrap();
    assert_eq!(read(&capture), [100.0, 101.0]);
    residual.axes.push(Axis::CacheHead);
    residual.shape.push(1);
    residual.byte_strides.push(0);
    assert_eq!(
        shown(&output, &residual, &bytes(), 2).unwrap_err(),
        TapRefusal::Axes
    );

    let heads =
        |query_heads| TapProfile::new(contract(4, 2, 2), 0, TappedTensor::CacheValues, query_heads);
    for query_heads in [0, 1, 3] {
        assert_eq!(heads(query_heads).unwrap_err(), Error::InvalidInput);
    }
    heads(2).unwrap();
    heads(4).unwrap();
}

#[test]
fn described_keys_and_values_go_into_the_cache_together() {
    let values = TapProfile::new(
        contract(5, 2, 2),
        11,
        TappedTensor::CacheValues,
        QUERY_HEADS,
    )
    .unwrap();
    let mut said_values = said();
    said_values.tensor = TappedTensor::CacheValues;
    said_values.buffer.object = 9;
    let agreed = [
        keys().agree(&said()).unwrap(),
        values.agree(&said_values).unwrap(),
    ];
    let buffers = [bytes(), bytes()];
    let pair = KvContract::new(
        keys().contract().clone(),
        values.contract().clone(),
        QUERY_HEADS,
    )
    .unwrap();
    let budget = KvBudget {
        positions: 2,
        normalized_values: 16,
    };
    let mut cache = KvCapture::new(pair, 6, 0, 100, 1, budget).unwrap();
    let append = |first_position| KvAppend {
        keys: agreed[0].tensor(&buffers[0]).unwrap(),
        values: agreed[1].tensor(&buffers[1]).unwrap(),
        first_token: 0,
        token_count: 2,
        buffer_first_position: first_position,
        first_sequence: 1,
    };
    assert_eq!(cache.append(0, append(101)), Err(Error::Stale));
    let position = agreed[0].selection(0, 0, 6, 1).first_position;
    cache.append(0, append(position)).unwrap();
    assert_eq!(
        read(cache.token(101).unwrap().value()),
        [10.0, 11.0, 110.0, 111.0]
    );
}

fn refusal(text: &str) -> TapRefusal {
    TapDescriptor::decode(text.as_bytes()).expect_err("it was taken")
}

#[test]
fn a_field_that_nobody_reads_is_not_passed_over() {
    let good = said().encode();
    assert_eq!(TapDescriptor::decode(good.as_bytes()), Ok(said()));
    let changed = |from: &str, to: &str| {
        assert_eq!(good.matches(from).count(), 1, "{from}");
        good.replace(from, to)
    };
    for text in [
        changed("\"tenant\":1,", ""),
        changed("\"tenant\":1,", "\"tenant\":1,\"note\":1,"),
        changed("\"tenant\":1,", "\"tenant\":1,\"tenant\":1,"),
        changed("\"tenant\":1,", "\"tenant\":\"1\","),
        changed("\"tenant\":1,", "\"tenant\":1.0,"),
        changed("\"tenant\":1,", "\"tenant\":18446744073709551616,"),
        changed("\"shape\":[1,2,2,2]", "\"shape\":[1,2,2,2,1]"),
        changed("\"shape\":[1,2,2,2]", "\"shape\":[1,2,2,-2]"),
        changed("\"mask\":\"none\"", "\"mask\":null"),
        changed("\"schema\":\"fa.tensor-tap/1\",", ""),
        format!("{good}{good}"),
        format!("{good}{}", " ".repeat(TAP_LIMITS.max_bytes)),
        String::new(),
        "[]".to_owned(),
    ] {
        assert_eq!(refusal(&text), TapRefusal::Malformed, "{text}");
    }
    let largest = changed("\"tenant\":1,", "\"tenant\":18446744073709551615,");
    assert_eq!(
        TapDescriptor::decode(largest.as_bytes()).unwrap().tenant,
        u64::MAX
    );
    assert_eq!(
        refusal("{\"schema\":\"fa.tensor-tap/2\",\"something\":\"new\"}"),
        TapRefusal::OtherVersion
    );
    for (from, to, field) in [
        ("\"host_memory\"", "\"cuda:0\"", TapField::Device),
        ("\"none\"", "\"left_padding\"", TapField::Mask),
        ("\"transformer\"", "\"state_space\"", TapField::Architecture),
        ("\"cache_keys\"", "\"attention_scores\"", TapField::Tensor),
        ("\"binary32\"", "\"int4\"", TapField::Encoding),
        ("\"little\"", "\"native\"", TapField::ByteOrder),
        ("\"cache_head\"", "\"head\"", TapField::Axes),
    ] {
        assert_eq!(
            refusal(&changed(from, to)),
            TapRefusal::Unsupported(field),
            "{to}"
        );
    }
}

fn any(dice: &mut Dice) -> TapDescriptor {
    let axes = [Axis::Batch, Axis::Token, Axis::CacheHead, Axis::Channel];
    let numbers = |dice: &mut Dice| -> Vec<u64> {
        let count = dice.below(5);
        (0..count).map(|_| dice.number()).collect()
    };
    TapDescriptor {
        tenant: dice.number(),
        model: dice.number(),
        model_generation: dice.number(),
        layout_generation: dice.number(),
        architecture: *dice.pick(&[
            Architecture::Transformer,
            Architecture::MixtureOfExperts,
            Architecture::RecurrentState,
            Architecture::MultimodalInput,
        ]),
        layer: dice.number(),
        first_layer: dice.below(3) as u64,
        tensor: *dice.pick(&[
            TappedTensor::ResidualInput,
            TappedTensor::ResidualOutput,
            TappedTensor::CacheKeys,
            TappedTensor::CacheValues,
        ]),
        axes: (0..dice.below(5)).map(|_| *dice.pick(&axes)).collect(),
        shape: numbers(dice),
        byte_strides: numbers(dice),
        byte_offset: dice.number(),
        byte_length: dice.number(),
        encoding: *dice.pick(&[
            ScalarEncoding::Binary32,
            ScalarEncoding::Binary16,
            ScalarEncoding::BFloat16,
        ]),
        byte_order: *dice.pick(&[ByteOrder::Little, ByteOrder::Big]),
        query_heads: dice.number(),
        device: *dice.pick(&[Device::HostMemory, Device::Accelerator]),
        mask: *dice.pick(&[Mask::Unmasked, Mask::Padding]),
        buffer: BufferIdentity {
            object: dice.number(),
            generation: dice.number(),
        },
        first_position: dice.number(),
    }
}

/// The format a second time, written down instead of programmed.
fn is_in_order(message: &Plain) -> bool {
    const NUMBERS: [&str; 12] = [
        "tenant",
        "model",
        "model_generation",
        "layout_generation",
        "layer",
        "first_layer",
        "byte_offset",
        "byte_length",
        "query_heads",
        "buffer_object",
        "buffer_generation",
        "first_position",
    ];
    const WORDS: [(&str, &[&str]); 7] = [
        ("schema", &["fa.tensor-tap/1"]),
        (
            "architecture",
            &[
                "transformer",
                "mixture_of_experts",
                "recurrent_state",
                "multimodal_input",
            ],
        ),
        (
            "tensor",
            &[
                "residual_input",
                "residual_output",
                "cache_keys",
                "cache_values",
            ],
        ),
        ("encoding", &["binary32", "binary16", "bfloat16"]),
        ("byte_order", &["little", "big"]),
        ("device", &["host_memory", "accelerator"]),
        ("mask", &["none", "padding"]),
    ];
    let whole = |it: &Plain| matches!(it, Plain::Number(text) if is_whole(text, true));
    let word = |it: &Plain, words: &[&str]| it.text().is_some_and(|text| words.contains(&text));
    let axis = |it: &Plain| word(it, &["batch", "token", "cache_head", "channel"]);
    let list = |name: &str, each: &dyn Fn(&Plain) -> bool| matches!(message.field(name), Some(Plain::List(all)) if all.len() <= 4 && all.iter().all(each));
    let fields = NUMBERS.len() + WORDS.len() + 3;
    matches!(message, Plain::Map(all) if all.len() == fields)
        && NUMBERS
            .iter()
            .all(|name| message.field(name).is_some_and(whole))
        && WORDS
            .iter()
            .all(|(name, words)| message.field(name).is_some_and(|it| word(it, words)))
        && list("axes", &axis)
        && list("shape", &whole)
        && list("byte_strides", &whole)
}

type Parser = dyn Fn(&[u8]) -> Result<TapDescriptor, TapRefusal>;

fn judge(parser: &Parser, message: &[u8]) -> Result<Answer, String> {
    let sent = read_json(message).filter(|sent| sent.within(TAP_LIMITS));
    let in_order = sent.as_ref().is_some_and(|sent| is_in_order(&sent.value));
    match parser(message) {
        Err(why) if in_order => Err(format!("it refused a message that is in order: {why:?}")),
        Err(why) => Ok(Answer::Refused(reason(&why))),
        Ok(_) if !in_order => Err("it took a message that is not in order".to_owned()),
        Ok(said) => {
            let again = read_json(said.encode().as_bytes()).map(|again| again.value);
            if again == sent.map(|sent| sent.value) {
                Ok(Answer::Taken)
            } else {
                Err("it understood something else than it was sent".to_owned())
            }
        }
    }
}

fn attacked(parser: &Parser) -> Result<Report, Found> {
    let from_outside = |name: &str| -> Option<u64> {
        let text = std::env::var(name).ok()?;
        Some(text.parse().expect("a whole number"))
    };
    let target = Target {
        name: "tensor description",
        valid: &|dice| any(dice).encode().into_bytes(),
        json: true,
        mend: no_header,
        judge: &|message| judge(parser, message),
    };
    let seed = from_outside("FA_HOSTILE_SEED").unwrap_or(SEED);
    let rounds = from_outside("FA_HOSTILE_ROUNDS").unwrap_or(20_000);
    attack(&target, seed, rounds as usize)
}

#[test]
fn a_damaged_description_is_read_as_sent_or_refused() {
    let report = attacked(&TapDescriptor::decode).unwrap_or_else(|found| {
        let message = String::from_utf8_lossy(&found.message);
        panic!("{}: {message}", found.what)
    });
    println!("{report}");
    report.reached(&["Malformed", "OtherVersion", "Unsupported"]);

    // Both of these read every message that is in order.
    let careless: [&Parser; 2] = [
        // An unknown device is taken for memory of the host.
        &|message: &[u8]| match TapDescriptor::decode(message) {
            Err(TapRefusal::Unsupported(TapField::Device)) => Ok(said()),
            other => other,
        },
        // Through a floating-point number, as many readers of JSON do it.
        &|message: &[u8]| {
            let mut said = TapDescriptor::decode(message)?;
            said.byte_offset = said.byte_offset as f64 as u64;
            Ok(said)
        },
    ];
    for parser in careless {
        assert!(attacked(parser).is_err(), "nobody noticed the fault");
    }
}
