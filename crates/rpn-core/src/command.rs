//! Comandi del motore RPN: operazioni senza parametri o comandi con argomento.
//!
//! Vedi DESIGN.md, §4, §6 e decisione D4.

use crate::engine::{Base, NumberMode};
use crate::error::RpnError;
use crate::op::Op;

/// Numero di registri di memoria disponibili nel motore (da 0 a 9).
pub const REGISTERS: usize = 10;

/// Un comando interpretato: un'operazione senza parametri, oppure un comando con argomento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Op(Op),
    Store(usize), // STO n — copia X nel registro n, lo stack NON cambia
    StoreOp { op: Op, register: usize }, // STO+, STO-, STO*, STO/ n — calcola registro = registro <op> X
    Recall(usize),                       // RCL n — impila il registro n
    ToggleBit(u8), // bit n — capovolge il bit n (0..63) della cima dello stack
    SetDeg,        // DEG — imposta la modalità d'angolo in gradi
    SetRad,        // RAD — imposta la modalità d'angolo in radianti
    SetGrad,       // GRAD — imposta la modalità d'angolo in gradi centesimali
    SetMode(NumberMode),
    SetBase(Base),
    SetNorm,
    SetFix(u8),
    SetSci(u8),
    SetEng(u8),
    SetFrac(u16),
}

impl Command {
    /// Quanti operandi consuma dallo stack.
    #[must_use]
    pub fn arity(self) -> usize {
        match self {
            Self::Op(op) => op.arity(),
            Self::Store(_) | Self::StoreOp { .. } | Self::ToggleBit(_) => 1,
            Self::Recall(_)
            | Self::SetDeg
            | Self::SetRad
            | Self::SetGrad
            | Self::SetMode(_)
            | Self::SetBase(_)
            | Self::SetNorm
            | Self::SetFix(_)
            | Self::SetSci(_)
            | Self::SetEng(_)
            | Self::SetFrac(_) => 0,
        }
    }
}

impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Op(Op::Conv(idx)) => {
                if let Some(c) = rpn_catalog::get_conversion(*idx) {
                    write!(f, "conv {} {}", c.symbol_from, c.symbol_to)
                } else {
                    write!(f, "conv {idx}")
                }
            }
            Self::Op(Op::Const(idx)) => {
                if let Some(c) = rpn_catalog::get_constant(*idx) {
                    write!(f, "const {}", c.symbol)
                } else {
                    write!(f, "const {idx}")
                }
            }
            Self::Op(op) => write!(f, "{}", op.symbol()),
            Self::Store(n) => write!(f, "sto {n}"),
            Self::StoreOp { op, register } => match op {
                Op::Add => write!(f, "sto+ {register}"),
                Op::Sub => write!(f, "sto- {register}"),
                Op::Mul => write!(f, "sto* {register}"),
                Op::Div => write!(f, "sto/ {register}"),
                _ => write!(f, "sto{} {register}", op.symbol()),
            },
            Self::Recall(n) => write!(f, "rcl {n}"),
            Self::ToggleBit(n) => write!(f, "bit {n}"),
            Self::SetDeg => write!(f, "deg"),
            Self::SetRad => write!(f, "rad"),
            Self::SetGrad => write!(f, "grad"),
            Self::SetMode(NumberMode::Integer) => write!(f, "int"),
            Self::SetMode(NumberMode::Real) => write!(f, "real"),
            Self::SetBase(Base::Bin) => write!(f, "bin"),
            Self::SetBase(Base::Oct) => write!(f, "oct"),
            Self::SetBase(Base::Dec) => write!(f, "dec"),
            Self::SetBase(Base::Hex) => write!(f, "hex"),
            Self::SetNorm => write!(f, "norm"),
            Self::SetFix(n) => write!(f, "fix {n}"),
            Self::SetSci(n) => write!(f, "sci {n}"),
            Self::SetEng(n) => write!(f, "eng {n}"),
            Self::SetFrac(n) => write!(f, "frac {n}"),
        }
    }
}

/// Quanti token consuma il comando trovato in testa alla riga.
///
/// Ritorna `Ok(None)` se il token non è un comando (allora è un numero o un errore),
/// `Err(RpnError::BadRegister { .. })` se è `sto`/`rcl` senza un registro valido,
/// `Err(RpnError::BadBit { .. })` se è `bit` senza un indice di bit valido in [0, 64).
pub fn parse(tokens: &[&str]) -> Result<Option<(Command, usize)>, RpnError> {
    if tokens.is_empty() {
        return Ok(None);
    }

    let head = tokens[0];

    if head.eq_ignore_ascii_case("sto") {
        if tokens.len() < 2 {
            return Err(RpnError::BadRegister {
                token: head.to_string(),
            });
        }
        let reg = parse_register(tokens[1]).ok_or_else(|| RpnError::BadRegister {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::Store(reg), 2)));
    }

    let store_op = if head.eq_ignore_ascii_case("sto+") {
        Some(Op::Add)
    } else if head.eq_ignore_ascii_case("sto-") || head.eq_ignore_ascii_case("sto\u{2212}") {
        Some(Op::Sub)
    } else if head.eq_ignore_ascii_case("sto*") || head.eq_ignore_ascii_case("sto\u{00d7}") {
        Some(Op::Mul)
    } else if head.eq_ignore_ascii_case("sto/") || head.eq_ignore_ascii_case("sto\u{00f7}") {
        Some(Op::Div)
    } else {
        None
    };

    if let Some(op) = store_op {
        if tokens.len() < 2 {
            return Err(RpnError::BadRegister {
                token: head.to_string(),
            });
        }
        let reg = parse_register(tokens[1]).ok_or_else(|| RpnError::BadRegister {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::StoreOp { op, register: reg }, 2)));
    }

    if head.eq_ignore_ascii_case("rcl") {
        if tokens.len() < 2 {
            return Err(RpnError::BadRegister {
                token: head.to_string(),
            });
        }
        let reg = parse_register(tokens[1]).ok_or_else(|| RpnError::BadRegister {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::Recall(reg), 2)));
    }

    if head.eq_ignore_ascii_case("bit") {
        if tokens.len() < 2 {
            return Err(RpnError::BadBit {
                token: head.to_string(),
            });
        }
        let bit = parse_bit(tokens[1]).ok_or_else(|| RpnError::BadBit {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::ToggleBit(bit), 2)));
    }

    if head.eq_ignore_ascii_case("deg") {
        return Ok(Some((Command::SetDeg, 1)));
    }

    if head.eq_ignore_ascii_case("rad") {
        return Ok(Some((Command::SetRad, 1)));
    }

    if head.eq_ignore_ascii_case("grad") || head.eq_ignore_ascii_case("grd") {
        return Ok(Some((Command::SetGrad, 1)));
    }

    if head.eq_ignore_ascii_case("int") {
        return Ok(Some((Command::SetMode(NumberMode::Integer), 1)));
    }

    if head.eq_ignore_ascii_case("real") {
        return Ok(Some((Command::SetMode(NumberMode::Real), 1)));
    }

    if head.eq_ignore_ascii_case("bin") {
        return Ok(Some((Command::SetBase(Base::Bin), 1)));
    }

    if head.eq_ignore_ascii_case("oct") {
        return Ok(Some((Command::SetBase(Base::Oct), 1)));
    }

    if head.eq_ignore_ascii_case("dec") {
        return Ok(Some((Command::SetBase(Base::Dec), 1)));
    }

    if head.eq_ignore_ascii_case("hex") {
        return Ok(Some((Command::SetBase(Base::Hex), 1)));
    }

    if head.eq_ignore_ascii_case("norm") {
        return Ok(Some((Command::SetNorm, 1)));
    }

    if head.eq_ignore_ascii_case("fix") {
        if tokens.len() < 2 {
            return Err(RpnError::BadDecimals {
                token: head.to_string(),
            });
        }
        let dec = parse_decimals(tokens[1]).ok_or_else(|| RpnError::BadDecimals {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::SetFix(dec), 2)));
    }

    if head.eq_ignore_ascii_case("sci") {
        if tokens.len() < 2 {
            return Err(RpnError::BadDecimals {
                token: head.to_string(),
            });
        }
        let dec = parse_decimals(tokens[1]).ok_or_else(|| RpnError::BadDecimals {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::SetSci(dec), 2)));
    }

    if head.eq_ignore_ascii_case("eng") {
        if tokens.len() < 2 {
            return Err(RpnError::BadDecimals {
                token: head.to_string(),
            });
        }
        let dec = parse_decimals(tokens[1]).ok_or_else(|| RpnError::BadDecimals {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::SetEng(dec), 2)));
    }

    if head.eq_ignore_ascii_case("frac") {
        if tokens.len() < 2 {
            return Err(RpnError::BadDenominator {
                token: head.to_string(),
            });
        }
        let den = parse_denominator(tokens[1]).ok_or_else(|| RpnError::BadDenominator {
            token: format!("{head} {}", tokens[1]),
        })?;
        return Ok(Some((Command::SetFrac(den), 2)));
    }

    // Comandi di conversione: prefisso `conv <da> <a>`
    if head.eq_ignore_ascii_case("conv") {
        if tokens.len() < 3 {
            return Err(RpnError::UnknownToken {
                token:
                    "conv richiede <da> <a>. Usa 'conv' per l'elenco delle conversioni disponibili"
                        .to_string(),
            });
        }
        let idx = match rpn_catalog::find_conversion(tokens[1], tokens[2]) {
            Ok(i) => i,
            Err(rpn_catalog::ConversionLookupError::UnknownFromUnit(u)) => {
                return Err(RpnError::UnknownUnit { token: u });
            }
            Err(rpn_catalog::ConversionLookupError::UnknownToUnit(u)) => {
                return Err(RpnError::UnknownUnit { token: u });
            }
            Err(rpn_catalog::ConversionLookupError::NoConversion { from, to }) => {
                return Err(RpnError::UnknownConversion { from, to });
            }
        };
        return Ok(Some((Command::Op(Op::Conv(idx)), 3)));
    }

    // Nessuna forma postfissa `<da> <a> conv`: guardava `tokens[2]` senza sapere dove si trova la
    // scansione, quindi qualunque espressione con due token prima di `conv` (es. `2 1 conv m ft`)
    // veniva letta come conversione da `2` a `1`. La forma è `conv <da> <a>`, come `fix 2`.

    // Costanti fisiche: prefisso `const <simbolo>`
    if head.eq_ignore_ascii_case("const") {
        if tokens.len() < 2 {
            return Err(RpnError::UnknownToken {
                token:
                    "const richiede <simbolo>. Usa 'const' per l'elenco delle costanti disponibili"
                        .to_string(),
            });
        }
        let sym = tokens[1];
        let idx = rpn_catalog::find_constant(sym).ok_or_else(|| RpnError::UnknownConstant {
            token: sym.to_string(),
        })?;
        return Ok(Some((Command::Op(Op::Const(idx)), 2)));
    }

    // Nessuna forma postfissa `<simbolo> const`, per lo stesso motivo del `conv`: guardava
    // `tokens[1]` senza sapere dove si trova la scansione, quindi `7 const c` (costante dopo un
    // numero) veniva letto come «costante '7'». La forma è `const <simbolo>`.

    if let Some(op) = Op::from_token(head) {
        return Ok(Some((Command::Op(op), 1)));
    }

    Ok(None)
}

fn parse_register(arg: &str) -> Option<usize> {
    match arg {
        "0" => Some(0),
        "1" => Some(1),
        "2" => Some(2),
        "3" => Some(3),
        "4" => Some(4),
        "5" => Some(5),
        "6" => Some(6),
        "7" => Some(7),
        "8" => Some(8),
        "9" => Some(9),
        _ => None,
    }
}

fn parse_bit(arg: &str) -> Option<u8> {
    let val = arg.parse::<u8>().ok()?;
    if val < 64 { Some(val) } else { None }
}

fn parse_decimals(arg: &str) -> Option<u8> {
    let val = arg.parse::<u8>().ok()?;
    if val <= 9 { Some(val) } else { None }
}

fn parse_denominator(arg: &str) -> Option<u16> {
    let val = arg.parse::<u16>().ok()?;
    if [10, 100, 1000, 10000].contains(&val) {
        Some(val)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_op() {
        assert_eq!(parse(&["+"]), Ok(Some((Command::Op(Op::Add), 1))));
        assert_eq!(parse(&["dup", "2"]), Ok(Some((Command::Op(Op::Dup), 1))));
    }

    #[test]
    fn test_parse_store_and_recall() {
        assert_eq!(parse(&["sto", "0"]), Ok(Some((Command::Store(0), 2))));
        assert_eq!(parse(&["STO", "9"]), Ok(Some((Command::Store(9), 2))));
        assert_eq!(parse(&["rcl", "3"]), Ok(Some((Command::Recall(3), 2))));
        assert_eq!(parse(&["RcL", "7"]), Ok(Some((Command::Recall(7), 2))));

        // Aritmetica sui registri (Fase 8r)
        assert_eq!(
            parse(&["sto+", "1"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Add,
                    register: 1
                },
                2
            )))
        );
        assert_eq!(
            parse(&["STO-", "2"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Sub,
                    register: 2
                },
                2
            )))
        );
        assert_eq!(
            parse(&["sto−", "2"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Sub,
                    register: 2
                },
                2
            )))
        );
        assert_eq!(
            parse(&["sto*", "3"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Mul,
                    register: 3
                },
                2
            )))
        );
        assert_eq!(
            parse(&["STO×", "3"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Mul,
                    register: 3
                },
                2
            )))
        );
        assert_eq!(
            parse(&["sto/", "4"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Div,
                    register: 4
                },
                2
            )))
        );
        assert_eq!(
            parse(&["STO÷", "4"]),
            Ok(Some((
                Command::StoreOp {
                    op: Op::Div,
                    register: 4
                },
                2
            )))
        );
    }

    #[test]
    fn test_parse_toggle_bit() {
        assert_eq!(parse(&["bit", "0"]), Ok(Some((Command::ToggleBit(0), 2))));
        assert_eq!(parse(&["BIT", "63"]), Ok(Some((Command::ToggleBit(63), 2))));
        assert_eq!(parse(&["Bit", "42"]), Ok(Some((Command::ToggleBit(42), 2))));
    }

    #[test]
    fn test_parse_bad_bit() {
        assert_eq!(
            parse(&["bit"]),
            Err(RpnError::BadBit {
                token: "bit".to_string(),
            })
        );
        assert_eq!(
            parse(&["BIT"]),
            Err(RpnError::BadBit {
                token: "BIT".to_string(),
            })
        );
        assert_eq!(
            parse(&["bit", "64"]),
            Err(RpnError::BadBit {
                token: "bit 64".to_string(),
            })
        );
        assert_eq!(
            parse(&["bit", "x"]),
            Err(RpnError::BadBit {
                token: "bit x".to_string(),
            })
        );
        assert_eq!(
            parse(&["bit", "-1"]),
            Err(RpnError::BadBit {
                token: "bit -1".to_string(),
            })
        );
        assert_eq!(
            parse(&["bit", "255"]),
            Err(RpnError::BadBit {
                token: "bit 255".to_string(),
            })
        );
    }

    #[test]
    fn test_parse_deg_and_rad() {
        assert_eq!(parse(&["deg"]), Ok(Some((Command::SetDeg, 1))));
        assert_eq!(parse(&["DEG"]), Ok(Some((Command::SetDeg, 1))));
        assert_eq!(parse(&["Deg", "90"]), Ok(Some((Command::SetDeg, 1))));
        assert_eq!(parse(&["rad"]), Ok(Some((Command::SetRad, 1))));
        assert_eq!(parse(&["RAD"]), Ok(Some((Command::SetRad, 1))));
        assert_eq!(parse(&["Rad", "pi"]), Ok(Some((Command::SetRad, 1))));
        assert_eq!(parse(&["grad"]), Ok(Some((Command::SetGrad, 1))));
        assert_eq!(parse(&["GRAD"]), Ok(Some((Command::SetGrad, 1))));
        assert_eq!(parse(&["grd"]), Ok(Some((Command::SetGrad, 1))));
        assert_eq!(parse(&["Grad", "100"]), Ok(Some((Command::SetGrad, 1))));
    }

    #[test]
    fn test_parse_mode_and_base() {
        assert_eq!(
            parse(&["int"]),
            Ok(Some((Command::SetMode(NumberMode::Integer), 1)))
        );
        assert_eq!(
            parse(&["INT"]),
            Ok(Some((Command::SetMode(NumberMode::Integer), 1)))
        );
        assert_eq!(
            parse(&["real"]),
            Ok(Some((Command::SetMode(NumberMode::Real), 1)))
        );
        assert_eq!(parse(&["bin"]), Ok(Some((Command::SetBase(Base::Bin), 1))));
        assert_eq!(parse(&["BIN"]), Ok(Some((Command::SetBase(Base::Bin), 1))));
        assert_eq!(parse(&["oct"]), Ok(Some((Command::SetBase(Base::Oct), 1))));
        assert_eq!(parse(&["dec"]), Ok(Some((Command::SetBase(Base::Dec), 1))));
        assert_eq!(parse(&["hex"]), Ok(Some((Command::SetBase(Base::Hex), 1))));
        assert_eq!(parse(&["HEX"]), Ok(Some((Command::SetBase(Base::Hex), 1))));
    }

    #[test]
    fn test_parse_bad_register() {
        assert_eq!(
            parse(&["sto"]),
            Err(RpnError::BadRegister {
                token: "sto".to_string(),
            })
        );
        assert_eq!(
            parse(&["rcl"]),
            Err(RpnError::BadRegister {
                token: "rcl".to_string(),
            })
        );
        assert_eq!(
            parse(&["sto", "12"]),
            Err(RpnError::BadRegister {
                token: "sto 12".to_string(),
            })
        );
        assert_eq!(
            parse(&["sto", "x"]),
            Err(RpnError::BadRegister {
                token: "sto x".to_string(),
            })
        );
        assert_eq!(
            parse(&["rcl", "-1"]),
            Err(RpnError::BadRegister {
                token: "rcl -1".to_string(),
            })
        );
        assert_eq!(
            parse(&["STO", "10"]),
            Err(RpnError::BadRegister {
                token: "STO 10".to_string(),
            })
        );

        // Bad register per store ops
        assert_eq!(
            parse(&["sto+"]),
            Err(RpnError::BadRegister {
                token: "sto+".to_string(),
            })
        );
        assert_eq!(
            parse(&["sto+", "10"]),
            Err(RpnError::BadRegister {
                token: "sto+ 10".to_string(),
            })
        );
        assert_eq!(
            parse(&["sto-", "x"]),
            Err(RpnError::BadRegister {
                token: "sto- x".to_string(),
            })
        );
        assert_eq!(
            parse(&["sto*", "-1"]),
            Err(RpnError::BadRegister {
                token: "sto* -1".to_string(),
            })
        );
    }

    #[test]
    fn test_parse_non_command() {
        assert_eq!(parse(&["10"]), Ok(None));
        assert_eq!(parse(&["-0.5"]), Ok(None));
        assert_eq!(parse(&["foo"]), Ok(None));
        assert_eq!(parse(&[]), Ok(None));
    }

    /// La forma è `conv <da> <a>`; non esiste un postfisso `<da> <a> conv`.
    ///
    /// Con la scansione a metà riga, un ramo che guardava `tokens[2] == "conv"` leggeva
    /// `2 1 conv m ft` come la conversione da `2` a `1` (misurato: «unità sconosciuta: '2'»).
    #[test]
    fn test_conv_only_prefix_form() {
        // In testa alla riga non c'è nessun comando: sono due numeri.
        assert_eq!(parse(&["2", "1", "conv", "m", "ft"]), Ok(None));
        // Il prefisso resta: `conv m ft` è una conversione a tre token.
        assert!(matches!(parse(&["conv", "m", "ft"]), Ok(Some((_, 3)))));
        // Idem per le costanti: `7 const c` non è «costante 7».
        assert_eq!(parse(&["7", "const", "c"]), Ok(None));
        assert!(matches!(parse(&["const", "c"]), Ok(Some((_, 2)))));
    }

    #[test]
    fn test_command_arity_and_display() {
        assert_eq!(Command::Op(Op::Add).arity(), 2);
        assert_eq!(Command::Store(3).arity(), 1);
        assert_eq!(
            Command::StoreOp {
                op: Op::Add,
                register: 3
            }
            .arity(),
            1
        );
        assert_eq!(Command::Recall(3).arity(), 0);
        assert_eq!(Command::ToggleBit(7).arity(), 1);
        assert_eq!(Command::SetDeg.arity(), 0);
        assert_eq!(Command::SetRad.arity(), 0);
        assert_eq!(Command::SetGrad.arity(), 0);
        assert_eq!(Command::SetMode(NumberMode::Integer).arity(), 0);
        assert_eq!(Command::SetMode(NumberMode::Real).arity(), 0);
        assert_eq!(Command::SetBase(Base::Bin).arity(), 0);
        assert_eq!(Command::SetBase(Base::Oct).arity(), 0);
        assert_eq!(Command::SetBase(Base::Dec).arity(), 0);
        assert_eq!(Command::SetBase(Base::Hex).arity(), 0);

        assert_eq!(Command::Op(Op::Add).to_string(), "+");
        assert_eq!(Command::Store(3).to_string(), "sto 3");
        assert_eq!(
            Command::StoreOp {
                op: Op::Add,
                register: 3
            }
            .to_string(),
            "sto+ 3"
        );
        assert_eq!(
            Command::StoreOp {
                op: Op::Sub,
                register: 2
            }
            .to_string(),
            "sto- 2"
        );
        assert_eq!(
            Command::StoreOp {
                op: Op::Mul,
                register: 5
            }
            .to_string(),
            "sto* 5"
        );
        assert_eq!(
            Command::StoreOp {
                op: Op::Div,
                register: 7
            }
            .to_string(),
            "sto/ 7"
        );
        assert_eq!(Command::Recall(3).to_string(), "rcl 3");
        assert_eq!(Command::ToggleBit(7).to_string(), "bit 7");
        assert_eq!(Command::SetDeg.to_string(), "deg");
        assert_eq!(Command::SetRad.to_string(), "rad");
        assert_eq!(Command::SetGrad.to_string(), "grad");
        assert_eq!(Command::SetMode(NumberMode::Integer).to_string(), "int");
        assert_eq!(Command::SetMode(NumberMode::Real).to_string(), "real");
        assert_eq!(Command::SetBase(Base::Bin).to_string(), "bin");
        assert_eq!(Command::SetBase(Base::Oct).to_string(), "oct");
        assert_eq!(Command::SetBase(Base::Dec).to_string(), "dec");
        assert_eq!(Command::SetBase(Base::Hex).to_string(), "hex");
        assert_eq!(Command::SetNorm.arity(), 0);
        assert_eq!(Command::SetFix(2).arity(), 0);
        assert_eq!(Command::SetSci(3).arity(), 0);
        assert_eq!(Command::SetEng(6).arity(), 0);
        assert_eq!(Command::SetNorm.to_string(), "norm");
        assert_eq!(Command::SetFix(2).to_string(), "fix 2");
        assert_eq!(Command::SetSci(3).to_string(), "sci 3");
        assert_eq!(Command::SetEng(6).to_string(), "eng 6");
    }

    #[test]
    fn test_parse_display_format_commands() {
        assert_eq!(parse(&["norm"]), Ok(Some((Command::SetNorm, 1))));
        assert_eq!(parse(&["NORM"]), Ok(Some((Command::SetNorm, 1))));

        assert_eq!(parse(&["fix", "2"]), Ok(Some((Command::SetFix(2), 2))));
        assert_eq!(parse(&["FIX", "0"]), Ok(Some((Command::SetFix(0), 2))));
        assert_eq!(parse(&["fix", "9"]), Ok(Some((Command::SetFix(9), 2))));

        assert_eq!(parse(&["sci", "3"]), Ok(Some((Command::SetSci(3), 2))));
        assert_eq!(parse(&["eng", "6"]), Ok(Some((Command::SetEng(6), 2))));

        // Errori: senza argomento
        assert_eq!(
            parse(&["fix"]),
            Err(RpnError::BadDecimals {
                token: "fix".to_string()
            })
        );
        assert_eq!(
            parse(&["sci"]),
            Err(RpnError::BadDecimals {
                token: "sci".to_string()
            })
        );
        assert_eq!(
            parse(&["eng"]),
            Err(RpnError::BadDecimals {
                token: "eng".to_string()
            })
        );

        // Errori: fuori scala o non numerici
        assert_eq!(
            parse(&["fix", "10"]),
            Err(RpnError::BadDecimals {
                token: "fix 10".to_string()
            })
        );
        assert_eq!(
            parse(&["sci", "-1"]),
            Err(RpnError::BadDecimals {
                token: "sci -1".to_string()
            })
        );
        assert_eq!(
            parse(&["eng", "abc"]),
            Err(RpnError::BadDecimals {
                token: "eng abc".to_string()
            })
        );
    }
}
