//! Code generation (C, Verilog, LLVM text, PLC ST, AVR/Arduino, WASM).

pub mod drop_flags;
mod avr;
mod avr_compile;
mod c;
pub use c::c_link_flags;
mod llvm_text;
mod monomorph;
pub use monomorph::{specialize_generic_fns, validate_generic_bounds};
mod plc_st;
mod verilog;
mod wasm;
mod wasm_compile;

#[cfg(test)]
mod tests;

pub use avr::emit_avr;
pub use avr_compile::{compile_ino_to_hex, mcu_to_fqbn};
pub use c::{emit_c, emit_c_bare, emit_c_with_source};
pub use llvm_text::emit_llvm;
pub use plc_st::emit_plc_st;
pub use verilog::emit_verilog;
pub use wasm::emit_wasm;
pub use wasm_compile::wat_to_wasm;
