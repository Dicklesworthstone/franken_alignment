"""Writes tiny models for the tests, in the form that reviewer.py reads."""
import re
import struct

import numpy as np

import reviewer


def packed(numbers):
    """The form Q8_0: blocks of 32 numbers from -127 to 127, each block with its own scale."""
    blocks = np.zeros(numbers.size // 32, reviewer.BLOCK)
    rows = numbers.reshape(-1, 32).astype("<f4")
    blocks["scale"] = np.abs(rows).max(1) / 127
    blocks["numbers"] = np.round(rows / blocks["scale"].astype("<f4")[:, None]).clip(-127, 127)
    return blocks.tobytes()


def write(path, model, words):
    """A GGUF file, written from the description of the format and not with the code that reads it."""
    config = model.config
    text = lambda value: struct.pack("<Q", len(value.encode())) + value.encode()
    entry = lambda name, kind, data: text(name) + struct.pack("<I", kind) + data
    about = [entry("general.architecture", 8, text("qwen2"))]
    for name, value in (("block_count", config.num_hidden_layers), ("embedding_length", config.hidden_size),
                        ("feed_forward_length", config.intermediate_size), ("attention.head_count", config.num_attention_heads),
                        ("attention.head_count_kv", config.num_key_value_heads)):
        about.append(entry("qwen2." + name, 4, struct.pack("<I", value)))
    about.append(entry("qwen2.rope.freq_base", 6, struct.pack("<f", 1e6)))
    about.append(entry("qwen2.attention.layer_norm_rms_epsilon", 6, struct.pack("<f", config.rms_norm_eps)))
    about.append(entry("tokenizer.ggml.tokens", 9, struct.pack("<IQ", 8, len(words)) + b"".join(map(text, words))))
    names = {"model.embed_tokens": "token_embd", "model.norm": "output_norm", "lm_head": "output",
             "self_attn.q_proj": "attn_q", "self_attn.k_proj": "attn_k", "self_attn.v_proj": "attn_v",
             "self_attn.o_proj": "attn_output", "mlp.gate_proj": "ffn_gate", "mlp.up_proj": "ffn_up",
             "mlp.down_proj": "ffn_down", "input_layernorm": "attn_norm", "post_attention_layernorm": "ffn_norm"}
    heads, body = [], b""
    for name, tensor in model.state_dict().items():
        place, _, last = name.rpartition(".")
        layer = re.fullmatch(r"model\.layers\.(\d+)\.(.+)", place)
        name = f"blk.{layer[1]}.{names[layer[2]]}.{last}" if layer else f"{names[place]}.{last}"
        numbers, kind = tensor.numpy(), 8 if tensor.dim() == 2 else 0
        data = packed(numbers) if kind else numbers.astype("<f4").tobytes()
        sizes = numbers.shape[::-1]
        heads.append(text(name) + struct.pack(f"<I{len(sizes)}QIQ", len(sizes), *sizes, kind, len(body)))
        body += data + bytes(-len(data) % 32)
    head = b"GGUF" + struct.pack("<IQQ", 3, len(heads), len(about)) + b"".join(about + heads)
    path.write_bytes(head + bytes(-len(head) % 32) + body)
