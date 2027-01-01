//! What a host has to say about a tensor before a byte of it is read (FA-085, plan section 10.6).
//!
//! Two tensors of the same shape can come from different layers, or hold heads where the other
//! holds tokens. So nothing here is guessed from a shape. The host describes the tensor in a
//! [`TapDescriptor`], and the operator has chosen the one tensor that a monitor was made for in a
//! [`TapProfile`]. Only if both say the same is there an [`AgreedTap`], which can be captured.
//!
//! A description is a claim. A host that lies about its model or its layer is not found out here.

use super::{
    BufferIdentity, ByteOrder, HostTensor, MAX_HOST_BYTES, ScalarEncoding, TensorContract,
    TensorLayout, TokenSelection,
};
use crate::Error;
use crate::strict_json::{self, Json, Limits};
use std::collections::BTreeMap;

pub const TAP_SCHEMA: &str = "fa.tensor-tap/1";
pub const TAP_LIMITS: Limits = Limits {
    max_bytes: 4_096,
    max_depth: 4,
    max_items: 128,
    max_string_bytes: 64,
};

/// Which tensor of a layer it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TappedTensor {
    ResidualInput,
    ResidualOutput,
    CacheKeys,
    CacheValues,
}

impl TappedTensor {
    fn has_heads(self) -> bool {
        matches!(self, Self::CacheKeys | Self::CacheValues)
    }
}

/// In the order in which a [`TensorLayout`] has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Batch,
    Token,
    CacheHead,
    Channel,
}

/// Only the first kind is read. The others keep state that a description of one tensor would
/// leave out, and each needs a version of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Architecture {
    Transformer,
    MixtureOfExperts,
    RecurrentState,
    MultimodalInput,
}

/// Where the bytes are. Only memory of the host is read. Whether a device has finished writing
/// there is for the host to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    HostMemory,
    Accelerator,
}

/// Whether some tokens only fill a batch. Then the number of a token is not its position in the
/// text, so such a tensor is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mask {
    Unmasked,
    Padding,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapField {
    Tenant,
    Model,
    ModelGeneration,
    LayoutGeneration,
    Architecture,
    Layer,
    FirstLayer,
    Tensor,
    Axes,
    Encoding,
    ByteOrder,
    CacheHeads,
    Channels,
    QueryHeads,
    Device,
    Mask,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapRefusal {
    /// Not a description, or one with a field too many or too few.
    Malformed,
    OtherVersion,
    /// The host has something that this version cannot read from any host.
    Unsupported(TapField),
    /// Readable, but not the tensor that the operator chose.
    Differs(TapField),
    /// An axis is missing, named twice, or has no size or no stride.
    Axes,
    /// These numbers describe no bytes that could be read.
    Layout(Error),
    /// The bytes are more or fewer than the host said.
    Length,
}

const TENSORS: [(&str, TappedTensor); 4] = [
    ("residual_input", TappedTensor::ResidualInput),
    ("residual_output", TappedTensor::ResidualOutput),
    ("cache_keys", TappedTensor::CacheKeys),
    ("cache_values", TappedTensor::CacheValues),
];
const AXES: [(&str, Axis); 4] = [
    ("batch", Axis::Batch),
    ("token", Axis::Token),
    ("cache_head", Axis::CacheHead),
    ("channel", Axis::Channel),
];
const ARCHITECTURES: [(&str, Architecture); 4] = [
    ("transformer", Architecture::Transformer),
    ("mixture_of_experts", Architecture::MixtureOfExperts),
    ("recurrent_state", Architecture::RecurrentState),
    ("multimodal_input", Architecture::MultimodalInput),
];
const DEVICES: [(&str, Device); 2] = [
    ("host_memory", Device::HostMemory),
    ("accelerator", Device::Accelerator),
];
const MASKS: [(&str, Mask); 2] = [("none", Mask::Unmasked), ("padding", Mask::Padding)];
const ENCODINGS: [(&str, ScalarEncoding); 3] = [
    ("binary32", ScalarEncoding::Binary32),
    ("binary16", ScalarEncoding::Binary16),
    ("bfloat16", ScalarEncoding::BFloat16),
];
const ORDERS: [(&str, ByteOrder); 2] = [("little", ByteOrder::Little), ("big", ByteOrder::Big)];
/// The schema and one for each number, word and list of a [`TapDescriptor`].
const FIELDS: usize = 22;

fn word<T: PartialEq>(words: &[(&'static str, T)], value: T) -> &'static str {
    let found = words.iter().find(|(_, known)| *known == value);
    found.expect("every variant has a word").0
}

/// What the host says. Strides, offset and length count bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TapDescriptor {
    pub tenant: u64,
    pub model: u64,
    pub model_generation: u64,
    pub layout_generation: u64,
    pub architecture: Architecture,
    pub layer: u64,
    /// The number that the host gives to its first layer, 0 or 1.
    pub first_layer: u64,
    pub tensor: TappedTensor,
    /// What each entry of `shape` and `byte_strides` counts. Only the batch may be left out.
    pub axes: Vec<Axis>,
    pub shape: Vec<u64>,
    pub byte_strides: Vec<u64>,
    pub byte_offset: u64,
    /// Of the whole buffer that the host shows, not only of the tensor in it.
    pub byte_length: u64,
    pub encoding: ScalarEncoding,
    pub byte_order: ByteOrder,
    /// Zero for a tensor that has no heads. Otherwise the heads that ask, which can be more than
    /// the heads that the cache has.
    pub query_heads: u64,
    pub device: Device,
    pub mask: Mask,
    pub buffer: BufferIdentity,
    /// Where in the text token 0 of this tensor stands.
    pub first_position: u64,
}

struct Said<'a>(&'a BTreeMap<String, Json>);

impl Said<'_> {
    fn field(&self, name: &str) -> Result<&Json, TapRefusal> {
        self.0.get(name).ok_or(TapRefusal::Malformed)
    }

    fn number(&self, name: &str) -> Result<u64, TapRefusal> {
        self.field(name)?.as_u64().ok_or(TapRefusal::Malformed)
    }

    fn list(&self, name: &str) -> Result<&[Json], TapRefusal> {
        let list = self.field(name)?.as_array().ok_or(TapRefusal::Malformed)?;
        if list.len() > AXES.len() {
            return Err(TapRefusal::Malformed);
        }
        Ok(list)
    }

    fn numbers(&self, name: &str) -> Result<Vec<u64>, TapRefusal> {
        let numbers = self.list(name)?.iter().map(Json::as_u64);
        numbers.collect::<Option<_>>().ok_or(TapRefusal::Malformed)
    }

    fn one_of<T: Copy>(
        &self,
        name: &str,
        words: &[(&str, T)],
        field: TapField,
    ) -> Result<T, TapRefusal> {
        meant(self.field(name)?, words, field)
    }
}

/// An unknown word is something that the host has and this version does not know.
fn meant<T: Copy>(said: &Json, words: &[(&str, T)], field: TapField) -> Result<T, TapRefusal> {
    let said = said.as_str().ok_or(TapRefusal::Malformed)?;
    let found = words.iter().find(|(word, _)| *word == said);
    found
        .map(|(_, value)| *value)
        .ok_or(TapRefusal::Unsupported(field))
}

impl TapDescriptor {
    /// Reads `{"schema":"fa.tensor-tap/1", ...}` with exactly the fields that [`Self::encode`]
    /// writes.
    pub fn decode(bytes: &[u8]) -> Result<Self, TapRefusal> {
        let json = strict_json::parse(bytes, TAP_LIMITS).map_err(|_| TapRefusal::Malformed)?;
        let said = Said(json.as_object().ok_or(TapRefusal::Malformed)?);
        // First, because another version may well have other fields.
        let schema = said.field("schema")?.as_str();
        if schema.ok_or(TapRefusal::Malformed)? != TAP_SCHEMA {
            return Err(TapRefusal::OtherVersion);
        }
        let axes = said.list("axes")?.iter();
        let descriptor = Self {
            tenant: said.number("tenant")?,
            model: said.number("model")?,
            model_generation: said.number("model_generation")?,
            layout_generation: said.number("layout_generation")?,
            architecture: said.one_of("architecture", &ARCHITECTURES, TapField::Architecture)?,
            layer: said.number("layer")?,
            first_layer: said.number("first_layer")?,
            tensor: said.one_of("tensor", &TENSORS, TapField::Tensor)?,
            axes: axes
                .map(|axis| meant(axis, &AXES, TapField::Axes))
                .collect::<Result<_, _>>()?,
            shape: said.numbers("shape")?,
            byte_strides: said.numbers("byte_strides")?,
            byte_offset: said.number("byte_offset")?,
            byte_length: said.number("byte_length")?,
            encoding: said.one_of("encoding", &ENCODINGS, TapField::Encoding)?,
            byte_order: said.one_of("byte_order", &ORDERS, TapField::ByteOrder)?,
            query_heads: said.number("query_heads")?,
            device: said.one_of("device", &DEVICES, TapField::Device)?,
            mask: said.one_of("mask", &MASKS, TapField::Mask)?,
            buffer: BufferIdentity {
                object: said.number("buffer_object")?,
                generation: said.number("buffer_generation")?,
            },
            first_position: said.number("first_position")?,
        };
        // Every field is there. With more of them, one would be passed over in silence.
        if said.0.len() != FIELDS {
            return Err(TapRefusal::Malformed);
        }
        Ok(descriptor)
    }

    pub fn encode(&self) -> String {
        let list = |numbers: &[u64]| {
            let numbers: Vec<_> = numbers.iter().map(u64::to_string).collect();
            numbers.join(",")
        };
        let axes: Vec<_> = self
            .axes
            .iter()
            .map(|axis| format!("\"{}\"", word(&AXES, *axis)))
            .collect();
        format!(
            "{{\"schema\":\"{TAP_SCHEMA}\",\"tenant\":{},\"model\":{},\"model_generation\":{},\"layout_generation\":{},\"architecture\":\"{}\",\"layer\":{},\"first_layer\":{},\"tensor\":\"{}\",\"axes\":[{}],\"shape\":[{}],\"byte_strides\":[{}],\"byte_offset\":{},\"byte_length\":{},\"encoding\":\"{}\",\"byte_order\":\"{}\",\"query_heads\":{},\"device\":\"{}\",\"mask\":\"{}\",\"buffer_object\":{},\"buffer_generation\":{},\"first_position\":{}}}",
            self.tenant,
            self.model,
            self.model_generation,
            self.layout_generation,
            word(&ARCHITECTURES, self.architecture),
            self.layer,
            self.first_layer,
            word(&TENSORS, self.tensor),
            axes.join(","),
            list(&self.shape),
            list(&self.byte_strides),
            self.byte_offset,
            self.byte_length,
            word(&ENCODINGS, self.encoding),
            word(&ORDERS, self.byte_order),
            self.query_heads,
            word(&DEVICES, self.device),
            word(&MASKS, self.mask),
            self.buffer.object,
            self.buffer.generation,
            self.first_position,
        )
    }

    /// Puts the axes into the order of a [`TensorLayout`], by their names.
    fn layout(&self) -> Result<TensorLayout, TapRefusal> {
        if self.shape.len() != self.axes.len() || self.byte_strides.len() != self.axes.len() {
            return Err(TapRefusal::Axes);
        }
        let size =
            |number: u64| usize::try_from(number).map_err(|_| TapRefusal::Layout(Error::Overflow));
        let (mut shape, mut strides, mut named) = ([1; 4], [0; 4], [false; 4]);
        for (index, axis) in self.axes.iter().enumerate() {
            let axis = *axis as usize;
            if std::mem::replace(&mut named[axis], true) {
                return Err(TapRefusal::Axes);
            }
            shape[axis] = size(self.shape[index])?;
            strides[axis] = size(self.byte_strides[index])?;
        }
        if named[1..] != [true, self.tensor.has_heads(), true] {
            return Err(TapRefusal::Axes);
        }
        let offset = size(self.byte_offset)?;
        TensorLayout::new(shape, strides, offset, self.encoding, self.byte_order)
            .map_err(TapRefusal::Layout)
    }
}

/// The one tensor that a monitor was made for. The operator chooses it before anything is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TapProfile {
    contract: TensorContract,
    layer: u64,
    tensor: TappedTensor,
    query_heads: usize,
}

impl TapProfile {
    /// `layer` counts from 0. `query_heads` is 0 for a tensor that has no heads.
    pub fn new(
        contract: TensorContract,
        layer: u64,
        tensor: TappedTensor,
        query_heads: usize,
    ) -> Result<Self, Error> {
        let heads = contract.heads();
        let fits = if tensor.has_heads() {
            query_heads != 0 && query_heads.is_multiple_of(heads)
        } else {
            heads == 1 && query_heads == 0
        };
        if !fits {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            contract,
            layer,
            tensor,
            query_heads,
        })
    }

    pub fn contract(&self) -> &TensorContract {
        &self.contract
    }

    /// Whether the host describes this tensor, in a form that can be read. No byte is read here.
    pub fn agree(&self, said: &TapDescriptor) -> Result<AgreedTap, TapRefusal> {
        for (readable, field) in [
            (
                said.architecture == Architecture::Transformer,
                TapField::Architecture,
            ),
            (said.device == Device::HostMemory, TapField::Device),
            (said.mask == Mask::Unmasked, TapField::Mask),
            (said.first_layer <= 1, TapField::FirstLayer),
        ] {
            if !readable {
                return Err(TapRefusal::Unsupported(field));
            }
        }
        let own = self.contract.profile();
        for (same, field) in [
            (said.tenant == own.tenant, TapField::Tenant),
            (said.model == own.model, TapField::Model),
            (
                said.model_generation == own.model_generation,
                TapField::ModelGeneration,
            ),
            (
                said.layout_generation == own.layout_generation,
                TapField::LayoutGeneration,
            ),
            (
                said.layer.checked_sub(said.first_layer) == Some(self.layer),
                TapField::Layer,
            ),
            (said.tensor == self.tensor, TapField::Tensor),
            (
                said.encoding == self.contract.encoding(),
                TapField::Encoding,
            ),
            (
                said.byte_order == self.contract.byte_order(),
                TapField::ByteOrder,
            ),
            (
                usize::try_from(said.query_heads) == Ok(self.query_heads),
                TapField::QueryHeads,
            ),
        ] {
            if !same {
                return Err(TapRefusal::Differs(field));
            }
        }
        let layout = said.layout()?;
        let [_, _, heads, channels] = layout.shape();
        if heads != self.contract.heads() {
            return Err(TapRefusal::Differs(TapField::CacheHeads));
        }
        if channels != self.contract.channels() {
            return Err(TapRefusal::Differs(TapField::Channels));
        }
        let byte_length = usize::try_from(said.byte_length)
            .ok()
            .filter(|length| *length <= MAX_HOST_BYTES)
            .ok_or(TapRefusal::Layout(Error::Limit))?;
        if layout.byte_range().end > byte_length {
            return Err(TapRefusal::Layout(Error::Incomplete));
        }
        if said.buffer.object == 0 || said.buffer.generation == 0 {
            return Err(TapRefusal::Layout(Error::InvalidInput));
        }
        Ok(AgreedTap {
            layout,
            buffer: said.buffer,
            byte_length,
            first_position: said.first_position,
        })
    }
}

/// A description that fits the profile. It says which bytes may be read, and not that they hold
/// what the host says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgreedTap {
    layout: TensorLayout,
    buffer: BufferIdentity,
    byte_length: usize,
    first_position: u64,
}

impl AgreedTap {
    pub fn layout(&self) -> &TensorLayout {
        &self.layout
    }

    pub fn tensor<'a>(&'a self, bytes: &'a [u8]) -> Result<HostTensor<'a>, TapRefusal> {
        if bytes.len() != self.byte_length {
            return Err(TapRefusal::Length);
        }
        Ok(HostTensor {
            identity: self.buffer,
            layout: &self.layout,
            bytes,
        })
    }

    /// The position in the text comes from the description, never from the caller.
    pub fn selection(
        &self,
        batch: usize,
        token: usize,
        stream: u64,
        sequence: u64,
    ) -> TokenSelection {
        TokenSelection {
            batch,
            token,
            first_position: self.first_position,
            stream,
            sequence,
        }
    }
}
