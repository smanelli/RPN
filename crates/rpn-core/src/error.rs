//! Tipi di errore per il motore RPN.
//!
//! Vedi DESIGN.md, §4 e decisioni D5, D6.

use crate::command::Command;
use crate::op::Op;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpnError {
    /// Lo stack non ha abbastanza operandi: `needed` richiesti, `found` presenti.
    StackUnderflow {
        op: Op,
        needed: usize,
        found: usize,
    },
    /// Lo stack non ha abbastanza operandi per un comando: `needed` richiesti, `found` presenti.
    CommandStackUnderflow {
        command: Command,
        needed: usize,
        found: usize,
    },
    DivisionByZero,
    /// Il token sembra un numero ma non lo è: `"1,5"`, `"3..2"`.
    BadNumber {
        token: String,
    },
    /// Il token non è né un numero né un'operazione: `"foo"`.
    UnknownToken {
        token: String,
    },
    /// Il registro specificato per sto/rcl non è valido (fuori scala o non numerico): `"sto 12"`, `"sto x"`, `"sto"`.
    BadRegister {
        token: String,
    },
    /// Il bit specificato per toggle_bit non è valido o fuori scala [0, 64): `"bit 64"`, `"bit x"`, `"bit"`.
    BadBit {
        token: String,
    },
    /// Il numero di decimali specificato non è valido o fuori scala [0..=9]: `"fix 10"`, `"fix -1"`, `"fix"`.
    BadDecimals {
        token: String,
    },
    BadDenominator {
        token: String,
    },
    /// L'operazione richiede operandi interi ed è stata invocata su un reale.
    NotInteger {
        op: Op,
    },
    /// Il comando di bit richiede operandi interi ed è stato invocato su un reale.
    NotIntegerBit,
    /// Valore o argomenti fuori dominio per l'operazione.
    DomainError,
    /// Unità di misura sconosciuta nel catalogo conversioni.
    UnknownUnit {
        token: String,
    },
    /// Conversione tra unità note ma non compatibili o non disponibile nel catalogo.
    UnknownConversion {
        from: String,
        to: String,
    },
    /// Costante fisica sconosciuta nel catalogo.
    UnknownConstant {
        token: String,
    },
    /// Indice di conversione non valido.
    BadConversionIndex(u16),
    /// Indice di costante fisica non valido.
    BadConstantIndex(u16),
}

impl std::fmt::Display for RpnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DomainError => {
                write!(f, "errore di dominio")
            }
            Self::StackUnderflow { op, needed, found } => {
                write!(
                    f,
                    "stack insufficiente per '{}': richiesti {}, presenti {}",
                    op.symbol(),
                    needed,
                    found
                )
            }
            Self::CommandStackUnderflow {
                command,
                needed,
                found,
            } => {
                write!(
                    f,
                    "stack insufficiente per '{command}': richiesti {needed}, presenti {found}"
                )
            }
            Self::DivisionByZero => {
                write!(f, "divisione per zero")
            }
            Self::BadNumber { token } => {
                write!(f, "numero non valido: '{token}'")
            }
            Self::UnknownToken { token } => {
                write!(f, "token sconosciuto: '{token}'")
            }
            Self::BadRegister { token } => {
                write!(f, "registro non valido: '{token}'")
            }
            Self::BadBit { token } => {
                write!(f, "bit fuori scala: '{token}'")
            }
            Self::BadDecimals { token } => {
                write!(f, "decimali non validi: '{token}'")
            }
            Self::BadDenominator { token } => {
                write!(f, "denominatore non valido: '{token}'")
            }
            Self::NotInteger { op } => {
                write!(f, "operazione riservata agli interi: '{}'", op.symbol())
            }
            Self::NotIntegerBit => {
                write!(f, "operazione riservata agli interi: 'bit'")
            }
            Self::UnknownUnit { token } => {
                write!(
                    f,
                    "unità sconosciuta: '{token}'. Usa 'conv' per l'elenco delle conversioni disponibili"
                )
            }
            Self::UnknownConversion { from, to } => {
                write!(
                    f,
                    "conversione non disponibile da '{from}' a '{to}'. Usa 'conv' per l'elenco delle conversioni disponibili"
                )
            }
            Self::UnknownConstant { token } => {
                write!(
                    f,
                    "costante sconosciuta: '{token}'. Usa 'const' per l'elenco delle costanti disponibili"
                )
            }
            Self::BadConversionIndex(idx) => {
                write!(f, "indice di conversione non valido: {idx}")
            }
            Self::BadConstantIndex(idx) => {
                write!(f, "indice di costante non valido: {idx}")
            }
        }
    }
}

impl std::error::Error for RpnError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display_italian() {
        let err1 = RpnError::StackUnderflow {
            op: Op::Add,
            needed: 2,
            found: 1,
        };
        assert_eq!(
            err1.to_string(),
            "stack insufficiente per '+': richiesti 2, presenti 1"
        );

        let err2 = RpnError::DivisionByZero;
        assert_eq!(err2.to_string(), "divisione per zero");

        let err3 = RpnError::BadNumber {
            token: "1,5".to_string(),
        };
        assert_eq!(err3.to_string(), "numero non valido: '1,5'");

        let err4 = RpnError::UnknownToken {
            token: "foo".to_string(),
        };
        assert_eq!(err4.to_string(), "token sconosciuto: 'foo'");

        let err5 = RpnError::CommandStackUnderflow {
            command: Command::Store(3),
            needed: 1,
            found: 0,
        };
        assert_eq!(
            err5.to_string(),
            "stack insufficiente per 'sto 3': richiesti 1, presenti 0"
        );

        let err6 = RpnError::BadRegister {
            token: "sto 12".to_string(),
        };
        assert_eq!(err6.to_string(), "registro non valido: 'sto 12'");

        let err7 = RpnError::NotInteger { op: Op::BitNot };
        assert_eq!(err7.to_string(), "operazione riservata agli interi: 'NOT'");

        let err8 = RpnError::BadBit {
            token: "bit 64".to_string(),
        };
        assert_eq!(err8.to_string(), "bit fuori scala: 'bit 64'");

        let err_dec = RpnError::BadDecimals {
            token: "fix 10".to_string(),
        };
        assert_eq!(err_dec.to_string(), "decimali non validi: 'fix 10'");

        let err9 = RpnError::NotIntegerBit;
        assert_eq!(err9.to_string(), "operazione riservata agli interi: 'bit'");

        let err10 = RpnError::DomainError;
        assert_eq!(err10.to_string(), "errore di dominio");
    }

    #[test]
    fn test_error_trait() {
        let err: Box<dyn std::error::Error> = Box::new(RpnError::DivisionByZero);
        assert_eq!(err.to_string(), "divisione per zero");
    }
}
