//! The parts of `fa-reference` that need nothing but `std`, from the crate's own files, unchanged.
//! The crate as a whole is a Linux library: it names an unstable socket feature at its root.
#![forbid(unsafe_code)]
#![allow(dead_code)]

include!("../reference/logical_core.rs");

#[path = "../reference"]
mod reference {
    // `product_frontier` looks for these beside itself, as they are in the crate.
    use super::{Error, Frontier};

    pub mod perimeter;
    pub mod product_frontier;
    pub mod reducer;
    pub mod round;
    pub mod strict_json;
    pub mod witness;
}
pub use reference::{perimeter, product_frontier, reducer, round, strict_json, witness};

#[path = "../reference/action"]
pub mod action {
    pub mod consequence {
        /// The decoder, its saves, and the monitor that reads it.
        pub mod activation;
    }
}
