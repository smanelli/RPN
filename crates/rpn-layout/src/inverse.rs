//! Tavola delle 12 coppie inverse della pagina scientifica.

use rpn_core::Op;

use crate::action::Action;

/// Coppia di funzioni inverse associate a uno slot scientifico (1ª e 2ª funzione).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InversePair {
    /// Indice progressivo dello slot (0..11).
    pub slot: usize,
    /// Etichetta della funzione diretta (livello 1, riposo).
    pub direct_label: &'static str,
    /// Azione della funzione diretta.
    pub direct_action: Action,
    /// Etichetta della funzione inversa (livello 2, seconda funzione armata).
    pub inverse_label: &'static str,
    /// Azione della funzione inversa.
    pub inverse_action: Action,
}

impl InversePair {
    /// Operazione associata alla funzione diretta.
    #[must_use]
    pub const fn direct_op(&self) -> Option<Op> {
        self.direct_action.op()
    }

    /// Operazione associata alla funzione inversa.
    #[must_use]
    pub const fn inverse_op(&self) -> Option<Op> {
        self.inverse_action.op()
    }

    /// Coppia delle due operazioni `(diretta, inversa)`, se entrambe corrispondono a un'operazione del motore.
    #[must_use]
    pub const fn ops(&self) -> Option<(Op, Op)> {
        match (self.direct_action.op(), self.inverse_action.op()) {
            (Some(d), Some(i)) => Some((d, i)),
            _ => None,
        }
    }
}

/// Le 12 coppie inverse decise per la pagina scientifica, verificate per azione.
pub const INVERSE_PAIRS: [InversePair; 12] = [
    InversePair {
        slot: 0,
        direct_label: "x²",
        direct_action: Action::Op(Op::Square),
        inverse_label: "√x",
        inverse_action: Action::Op(Op::Sqrt),
    },
    InversePair {
        slot: 1,
        direct_label: "x³",
        direct_action: Action::Op(Op::Cube),
        inverse_label: "∛x",
        inverse_action: Action::Op(Op::Cbrt),
    },
    InversePair {
        slot: 2,
        direct_label: "xʸ",
        direct_action: Action::Op(Op::Pow),
        inverse_label: "ʸ√x",
        inverse_action: Action::Op(Op::NthRoot),
    },
    InversePair {
        slot: 3,
        direct_label: "10ˣ",
        direct_action: Action::Op(Op::Exp10),
        inverse_label: "log",
        inverse_action: Action::Op(Op::Log10),
    },
    InversePair {
        slot: 4,
        direct_label: "eˣ",
        direct_action: Action::Op(Op::Exp),
        inverse_label: "ln",
        inverse_action: Action::Op(Op::Ln),
    },
    InversePair {
        slot: 5,
        direct_label: "sin",
        direct_action: Action::Op(Op::Sin),
        inverse_label: "sin⁻¹",
        inverse_action: Action::Op(Op::Asin),
    },
    InversePair {
        slot: 6,
        direct_label: "cos",
        direct_action: Action::Op(Op::Cos),
        inverse_label: "cos⁻¹",
        inverse_action: Action::Op(Op::Acos),
    },
    InversePair {
        slot: 7,
        direct_label: "tan",
        direct_action: Action::Op(Op::Tan),
        inverse_label: "tan⁻¹",
        inverse_action: Action::Op(Op::Atan),
    },
    InversePair {
        slot: 8,
        direct_label: "sinh",
        direct_action: Action::Op(Op::Sinh),
        inverse_label: "sinh⁻¹",
        inverse_action: Action::Op(Op::Asinh),
    },
    InversePair {
        slot: 9,
        direct_label: "cosh",
        direct_action: Action::Op(Op::Cosh),
        inverse_label: "cosh⁻¹",
        inverse_action: Action::Op(Op::Acosh),
    },
    InversePair {
        slot: 10,
        direct_label: "tanh",
        direct_action: Action::Op(Op::Tanh),
        inverse_label: "tanh⁻¹",
        inverse_action: Action::Op(Op::Atanh),
    },
    InversePair {
        slot: 11,
        direct_label: "1/x",
        direct_action: Action::Op(Op::Inv),
        inverse_label: "x!",
        inverse_action: Action::Op(Op::Factorial),
    },
];
