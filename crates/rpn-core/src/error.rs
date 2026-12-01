//! Tipi di errore per il motore RPN.
//!
//! Vedi DESIGN.md, §4 e decisioni D5, D6.

use crate::op::Op;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpnError {
    /// Lo stack non ha abbastanza operandi: `needed` richiesti, `found` presenti.
    StackUnderflow {
        op: Op,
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
}

impl std::fmt::Display for RpnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StackUnderflow { op, needed, found } => {
                write!(
                    f,
                    "stack insufficiente per '{}': richiesti {}, presenti {}",
                    op.symbol(),
                    needed,
                    found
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
    }

    #[test]
    fn test_error_trait() {
        let err: Box<dyn std::error::Error> = Box::new(RpnError::DivisionByZero);
        assert_eq!(err.to_string(), "divisione per zero");
    }
}
