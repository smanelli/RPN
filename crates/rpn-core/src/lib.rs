//! Motore della calcolatrice RPN: stack, operazioni, errori. Non conosce né CLI né UI.
//!
//! Vedi DESIGN.md, §4.

pub mod command;
pub mod engine;
pub mod entry;
pub mod error;
pub mod op;
pub mod value;

pub use command::{Command, REGISTERS};
pub use engine::{AngleMode, Base, Engine, MAX_UNDO_DEPTH, NumberMode, Outcome};
pub use entry::{ExponentEntry, NumberEntry};
pub use error::RpnError;
pub use op::Op;
pub use rpn_catalog;
pub use value::{
    DisplayFormat, DisplayStyle, Num, Value, char_for, format_register_value, format_value,
    format_value_styled, int_value_for_bits, parse_int_buffer, parse_register_value,
};
