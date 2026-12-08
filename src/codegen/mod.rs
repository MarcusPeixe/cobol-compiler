//! Code generation backends: MIPS assembly (MARS) and standalone C11.

pub mod c;
pub mod mips;

pub use mips::{
    Subprogram, collect_static_calls, find_subprogram, generate, generate_with_subprograms,
};
