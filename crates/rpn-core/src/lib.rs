//! Motore della calcolatrice RPN: stack, operazioni, errori. Non conosce né CLI né UI.
//!
//! Vedi DESIGN.md, §4.

pub mod command;
pub mod engine;
pub mod error;
pub mod op;
pub mod value;

pub use command::{Command, REGISTERS};
pub use engine::{AngleMode, Engine, MAX_UNDO_DEPTH, Outcome};
pub use error::RpnError;
pub use op::Op;
pub use value::{Num, Value};
