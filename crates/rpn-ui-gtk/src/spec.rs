//! Specifiche dei pulsanti, geometrie e macchina a stati per la UI GTK.
//!
//! Questo modulo adotta le definizioni canoniche di `rpn-layout` ed è eseguibile
//! ed esaminabile in modalità headless in qualsiasi ambiente, inclusa la CI senza display.

pub use rpn_layout::*;

use rpn_core::{Command, Engine, Op, Value};

// Costanti geometriche convertite in i32 per uso nativo con GTK4
pub const WINDOW_WIDTH_STANDARD_I32: i32 = WINDOW_WIDTH_STANDARD as i32;
pub const WINDOW_WIDTH_SCIENTIFIC_I32: i32 = WINDOW_WIDTH_SCIENTIFIC as i32;
pub const WINDOW_WIDTH_PROGRAMMER_I32: i32 = WINDOW_WIDTH_PROGRAMMER as i32;
pub const WINDOW_HEIGHT_STANDARD_I32: i32 = WINDOW_HEIGHT_STANDARD as i32;
pub const WINDOW_HEIGHT_SCIENTIFIC_I32: i32 = WINDOW_HEIGHT_SCIENTIFIC as i32;
pub const WINDOW_HEIGHT_PROGRAMMER_I32: i32 = WINDOW_HEIGHT_PROGRAMMER as i32;
#[allow(dead_code)]
pub const WINDOW_HEIGHT_I32: i32 = WINDOW_HEIGHT as i32;

/// Prefissi identificativi delle 4 righe del display dall'alto in basso (T:, Z:, Y:, X:).
pub const DISPLAY_ROW_PREFIXES: [&str; 4] = ["T:", "Z:", "Y:", "X:"];

/// Stato di attesa per i comandi con argomento (STO, STO+op e RCL) in due tempi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingState {
    None,
    Store,
    StoreOp(Op),
    Recall,
}

/// Esito della pressione di un tasto durante l'attesa di un registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingOutcome {
    Execute(Command),
    CancelAndClear,
    CancelAndIgnore,
    Continue,
}

impl PendingState {
    /// Gestisce un'azione durante l'attesa del registro.
    #[must_use]
    pub fn handle_key(self, action: &str) -> Option<(PendingOutcome, PendingState)> {
        match self {
            PendingState::None => None,
            PendingState::Store => match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    let reg = (action.as_bytes()[0] - b'0') as usize;
                    Some((
                        PendingOutcome::Execute(Command::Store(reg)),
                        PendingState::None,
                    ))
                }
                "+" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Add))),
                "-" | "−" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Sub))),
                "*" | "×" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Mul))),
                "/" | "÷" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Div))),
                "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
            },
            PendingState::StoreOp(op) => match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    let reg = (action.as_bytes()[0] - b'0') as usize;
                    Some((
                        PendingOutcome::Execute(Command::StoreOp { op, register: reg }),
                        PendingState::None,
                    ))
                }
                "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
            },
            PendingState::Recall => match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    let reg = (action.as_bytes()[0] - b'0') as usize;
                    Some((
                        PendingOutcome::Execute(Command::Recall(reg)),
                        PendingState::None,
                    ))
                }
                "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
            },
        }
    }
}

/// Calcola il testo delle 4 righe del display (X, Y, Z, T) a partire dallo stato dell'engine, del buffer e del pending state.
#[must_use]
pub fn compute_display_rows(
    engine: &Engine,
    buffer: &str,
    pending: PendingState,
) -> (String, String, String, String) {
    let stack = engine.stack();
    let len = stack.len();

    match pending {
        PendingState::Store => {
            let x = "STO _".to_string();
            let y = if len >= 1 {
                engine.format_value(&stack[len - 1])
            } else {
                String::new()
            };
            let z = if len >= 2 {
                engine.format_value(&stack[len - 2])
            } else {
                String::new()
            };
            let t = if len >= 3 {
                engine.format_value(&stack[len - 3])
            } else {
                String::new()
            };
            (x, y, z, t)
        }
        PendingState::StoreOp(op) => {
            let sym = match op {
                Op::Add => "+",
                Op::Sub => "−",
                Op::Mul => "×",
                Op::Div => "÷",
                _ => "",
            };
            let x = format!("STO {sym} _");
            let y = if len >= 1 {
                engine.format_value(&stack[len - 1])
            } else {
                String::new()
            };
            let z = if len >= 2 {
                engine.format_value(&stack[len - 2])
            } else {
                String::new()
            };
            let t = if len >= 3 {
                engine.format_value(&stack[len - 3])
            } else {
                String::new()
            };
            (x, y, z, t)
        }
        PendingState::Recall => {
            let x = "RCL _".to_string();
            let y = if len >= 1 {
                engine.format_value(&stack[len - 1])
            } else {
                String::new()
            };
            let z = if len >= 2 {
                engine.format_value(&stack[len - 2])
            } else {
                String::new()
            };
            let t = if len >= 3 {
                engine.format_value(&stack[len - 3])
            } else {
                String::new()
            };
            (x, y, z, t)
        }
        PendingState::None => {
            if !buffer.is_empty() {
                let x = buffer.to_string();
                let (y, z, t) = if engine.lift_enabled() {
                    let y = if len >= 1 {
                        engine.format_value(&stack[len - 1])
                    } else {
                        String::new()
                    };
                    let z = if len >= 2 {
                        engine.format_value(&stack[len - 2])
                    } else {
                        String::new()
                    };
                    let t = if len >= 3 {
                        engine.format_value(&stack[len - 3])
                    } else {
                        String::new()
                    };
                    (y, z, t)
                } else {
                    let y = if len >= 2 {
                        engine.format_value(&stack[len - 2])
                    } else {
                        String::new()
                    };
                    let z = if len >= 3 {
                        engine.format_value(&stack[len - 3])
                    } else {
                        String::new()
                    };
                    let t = if len >= 4 {
                        engine.format_value(&stack[len - 4])
                    } else {
                        String::new()
                    };
                    (y, z, t)
                };
                (x, y, z, t)
            } else {
                let x = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    engine.format_value(&Value::Real(0.0))
                };
                let y = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let z = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                let t = if len >= 4 {
                    engine.format_value(&stack[len - 4])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
        }
    }
}
