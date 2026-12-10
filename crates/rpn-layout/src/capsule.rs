//! Definizione delle capsule della riga di gestione dello stack e registri.

use rpn_core::Op;

use crate::action::Action;

/// Specifica di una capsula per la gestione dello stack e dei registri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapsuleDef {
    /// Identificativo simbolico della capsula.
    pub id: &'static str,
    /// Etichetta visualizzata sulla superficie del tasto.
    pub label: &'static str,
    /// Azione eseguita alla pressione della capsula.
    pub action: Action,
    /// Tooltip esplicativo con descrizione e scorciatoia.
    pub tooltip: &'static str,
    /// Scorciatoia da tastiera associata.
    pub shortcut: &'static str,
}

/// Elenco delle 5 capsule standard dell'interfaccia RPN (x⇄y, LSTx, drop, STO, RCL).
pub const CAPSULES: [CapsuleDef; 5] = [
    CapsuleDef {
        id: "swap",
        label: "x⇄y",
        action: Action::Op(Op::Swap),
        tooltip: "scambia X e Y — y",
        shortcut: "y",
    },
    CapsuleDef {
        id: "lastx",
        label: "LSTx",
        action: Action::Op(Op::LastX),
        tooltip: "richiama l'ultimo X — L",
        shortcut: "L",
    },
    CapsuleDef {
        id: "drop",
        label: "drop",
        action: Action::Op(Op::Drop),
        tooltip: "elimina la cima — ⇧D",
        shortcut: "⇧D",
    },
    CapsuleDef {
        id: "sto",
        label: "STO",
        action: Action::Store,
        tooltip: "memorizza X in un registro (premi cifra, oppure operazione +, −, ×, ÷ e cifra) — ⌥M",
        shortcut: "⌥M",
    },
    CapsuleDef {
        id: "rcl",
        label: "RCL",
        action: Action::Recall,
        tooltip: "richiama un registro: premi e poi la cifra — ⌥R",
        shortcut: "⌥R",
    },
];
