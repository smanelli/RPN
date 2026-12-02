//! Specifiche dei pulsanti, mappature e macchina a stati per la UI GTK.
//!
//! Questo modulo non contiene dipendenze GTK/GDK ed è eseguibile ed esaminabile
//! in modalità headless in qualsiasi ambiente, inclusa la CI senza display.

use rpn_core::{Command, Op};

pub const WINDOW_WIDTH_STANDARD: i32 = 360;
pub const WINDOW_WIDTH_SCIENTIFIC: i32 = 528;
pub const WINDOW_HEIGHT: i32 = 660;

/// Specifica di configurazione per un singolo pulsante dell'interfaccia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonSpec {
    pub title: &'static str,
    pub tooltip: &'static str,
    pub shortcut: &'static str,
    pub is_orange: bool,
    pub font_size: f64,
}

/// Modalità di visualizzazione dell'interfaccia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Standard,
    Scientific,
}

impl ViewMode {
    #[must_use]
    pub fn toggle(self) -> Self {
        match self {
            Self::Standard => Self::Scientific,
            Self::Scientific => Self::Standard,
        }
    }

    #[must_use]
    pub fn is_scientific(self) -> bool {
        matches!(self, Self::Scientific)
    }

    #[must_use]
    pub fn window_width(self) -> i32 {
        match self {
            Self::Standard => WINDOW_WIDTH_STANDARD,
            Self::Scientific => WINDOW_WIDTH_SCIENTIFIC,
        }
    }
}

/// Stato di attesa per i comandi con argomento (STO e RCL) in due tempi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingState {
    None,
    Store,
    Recall,
}

/// Esito della pressione di un tasto durante l'attesa di un registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingOutcome {
    Execute(Command),
    CancelAndClear,
    CancelAndIgnore,
}

impl PendingState {
    /// Gestisce un'azione durante l'attesa del registro.
    #[must_use]
    pub fn handle_key(self, action: &str) -> Option<(PendingOutcome, PendingState)> {
        match self {
            Self::None => None,
            Self::Store => match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    let reg = (action.as_bytes()[0] - b'0') as usize;
                    Some((PendingOutcome::Execute(Command::Store(reg)), Self::None))
                }
                "C" => Some((PendingOutcome::CancelAndClear, Self::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, Self::None)),
            },
            Self::Recall => match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    let reg = (action.as_bytes()[0] - b'0') as usize;
                    Some((PendingOutcome::Execute(Command::Recall(reg)), Self::None))
                }
                "C" => Some((PendingOutcome::CancelAndClear, Self::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, Self::None)),
            },
        }
    }
}

/// Specifiche dei 20 tasti del tastierino standard (4 colonne x 5 righe).
#[must_use]
pub fn keypad_button_specs() -> [ButtonSpec; 20] {
    [
        // Riga 0 (in alto: ⌫, C, %, ÷)
        ButtonSpec {
            title: "⌫",
            tooltip: "cancella l'ultima cifra — ⌫",
            shortcut: "Backspace / Delete",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "C",
            tooltip: "azzera tutto — Esc",
            shortcut: "Esc",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "%",
            tooltip: "percento: divide per 100 — %",
            shortcut: "%",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "÷",
            tooltip: "diviso — /",
            shortcut: "/",
            is_orange: true,
            font_size: 24.0,
        },
        // Riga 1 (7, 8, 9, ×)
        ButtonSpec {
            title: "7",
            tooltip: "cifra 7 — 7",
            shortcut: "7",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "8",
            tooltip: "cifra 8 — 8",
            shortcut: "8",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "9",
            tooltip: "cifra 9 — 9",
            shortcut: "9",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "×",
            tooltip: "moltiplicato — *",
            shortcut: "*",
            is_orange: true,
            font_size: 24.0,
        },
        // Riga 2 (4, 5, 6, −)
        ButtonSpec {
            title: "4",
            tooltip: "cifra 4 — 4",
            shortcut: "4",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "5",
            tooltip: "cifra 5 — 5",
            shortcut: "5",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "6",
            tooltip: "cifra 6 — 6",
            shortcut: "6",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "−",
            tooltip: "meno — -",
            shortcut: "-",
            is_orange: true,
            font_size: 24.0,
        },
        // Riga 3 (1, 2, 3, +)
        ButtonSpec {
            title: "1",
            tooltip: "cifra 1 — 1",
            shortcut: "1",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "2",
            tooltip: "cifra 2 — 2",
            shortcut: "2",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "3",
            tooltip: "cifra 3 — 3",
            shortcut: "3",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "+",
            tooltip: "più — +",
            shortcut: "+",
            is_orange: true,
            font_size: 24.0,
        },
        // Riga 4 (in basso: +/−, 0, ,, enter)
        ButtonSpec {
            title: "+/−",
            tooltip: "cambia segno — n",
            shortcut: "n",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "0",
            tooltip: "cifra 0 — 0",
            shortcut: "0",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: ",",
            tooltip: "separatore decimale — , oppure .",
            shortcut: ", oppure .",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "enter",
            tooltip: "impila il numero — ↩",
            shortcut: "Return / Enter",
            is_orange: true,
            font_size: 18.0,
        },
    ]
}

/// Specifiche delle 7 capsule di gestione stack e registri.
#[must_use]
pub fn capsule_button_specs() -> [ButtonSpec; 7] {
    [
        ButtonSpec {
            title: "x↔y",
            tooltip: "scambia X e Y — x",
            shortcut: "x",
            is_orange: true,
            font_size: 12.0,
        },
        ButtonSpec {
            title: "dup",
            tooltip: "duplica la cima — d",
            shortcut: "d",
            is_orange: true,
            font_size: 12.0,
        },
        ButtonSpec {
            title: "R↓",
            tooltip: "rotola lo stack in giù — r",
            shortcut: "r",
            is_orange: true,
            font_size: 12.0,
        },
        ButtonSpec {
            title: "R↑",
            tooltip: "rotola lo stack in su — ⇧R",
            shortcut: "⇧R",
            is_orange: true,
            font_size: 12.0,
        },
        ButtonSpec {
            title: "drop",
            tooltip: "elimina la cima — ⇧D",
            shortcut: "⇧D",
            is_orange: true,
            font_size: 12.0,
        },
        ButtonSpec {
            title: "STO",
            tooltip: "memorizza X in un registro: premi e poi la cifra — ⌥M",
            shortcut: "⌥M",
            is_orange: true,
            font_size: 12.0,
        },
        ButtonSpec {
            title: "RCL",
            tooltip: "richiama un registro: premi e poi la cifra — ⌥R",
            shortcut: "⌥R",
            is_orange: true,
            font_size: 12.0,
        },
    ]
}

/// Specifiche dei 10 tasti scientifici (2 colonne x 5 righe).
#[must_use]
pub fn scientific_button_specs() -> [ButtonSpec; 10] {
    [
        // Riga 0
        ButtonSpec {
            title: "√",
            tooltip: "radice quadrata — ⌥Q",
            shortcut: "⌥Q",
            is_orange: false,
            font_size: 20.0,
        },
        ButtonSpec {
            title: "ln",
            tooltip: "logaritmo naturale — ⌥L",
            shortcut: "⌥L",
            is_orange: false,
            font_size: 18.0,
        },
        // Riga 1
        ButtonSpec {
            title: "log",
            tooltip: "logaritmo in base 10 — ⌥G",
            shortcut: "⌥G",
            is_orange: false,
            font_size: 18.0,
        },
        ButtonSpec {
            title: "e^x",
            tooltip: "e elevato a X — ⌥X",
            shortcut: "⌥X",
            is_orange: false,
            font_size: 18.0,
        },
        // Riga 2
        ButtonSpec {
            title: "1/x",
            tooltip: "uno su X — ⌥I",
            shortcut: "⌥I",
            is_orange: false,
            font_size: 18.0,
        },
        ButtonSpec {
            title: "π",
            tooltip: "pi greco — ⌥P",
            shortcut: "⌥P",
            is_orange: false,
            font_size: 20.0,
        },
        // Riga 3
        ButtonSpec {
            title: "sin",
            tooltip: "seno, radianti — ⌥S",
            shortcut: "⌥S",
            is_orange: false,
            font_size: 18.0,
        },
        ButtonSpec {
            title: "cos",
            tooltip: "coseno, radianti — ⌥C",
            shortcut: "⌥C",
            is_orange: false,
            font_size: 18.0,
        },
        // Riga 4
        ButtonSpec {
            title: "tan",
            tooltip: "tangente, radianti — ⌥T",
            shortcut: "⌥T",
            is_orange: false,
            font_size: 18.0,
        },
        ButtonSpec {
            title: "e",
            tooltip: "costante e — ⌥E",
            shortcut: "⌥E",
            is_orange: false,
            font_size: 20.0,
        },
    ]
}

/// Specifica del pulsante di commutazione della vista (sci, 36x36).
#[must_use]
pub fn toggle_button_spec() -> ButtonSpec {
    ButtonSpec {
        title: "sci",
        tooltip: "tastierino scientifico: mostra o nascondi — ⌘K",
        shortcut: "⌘K",
        is_orange: false,
        font_size: 13.0,
    }
}

/// Restituisce le specifiche di tutti i 38 pulsanti (20 tastierino + 7 capsule + 10 scientifici + 1 commutatore).
#[allow(dead_code)]
#[must_use]
pub fn all_button_specs() -> Vec<ButtonSpec> {
    let mut specs = Vec::with_capacity(38);
    for k in keypad_button_specs() {
        specs.push(k);
    }
    for c in capsule_button_specs() {
        specs.push(c);
    }
    for s in scientific_button_specs() {
        specs.push(s);
    }
    specs.push(toggle_button_spec());
    specs
}

/// Mappa un'azione testuale nell'operazione corrispondente del motore RPN.
#[must_use]
pub fn action_to_op(action: &str) -> Option<Op> {
    match action {
        "+" => Some(Op::Add),
        "-" | "−" => Some(Op::Sub),
        "*" | "×" => Some(Op::Mul),
        "/" | "÷" => Some(Op::Div),
        "%" => Some(Op::Percent),
        "+/−" | "neg" => Some(Op::Neg),
        "x↔y" | "swap" => Some(Op::Swap),
        "dup" => Some(Op::Dup),
        "drop" => Some(Op::Drop),
        "R↓" | "rd" => Some(Op::RollDown),
        "R↑" | "ru" => Some(Op::RollUp),
        "√" | "sqrt" => Some(Op::Sqrt),
        "ln" => Some(Op::Ln),
        "log" => Some(Op::Log10),
        "e^x" | "exp" => Some(Op::Exp),
        "1/x" | "inv" => Some(Op::Inv),
        "π" | "pi" => Some(Op::Pi),
        "sin" => Some(Op::Sin),
        "cos" => Some(Op::Cos),
        "tan" => Some(Op::Tan),
        "e" => Some(Op::E),
        _ => None,
    }
}

/// Mappa l'input da tastiera nell'azione corrispondente.
#[must_use]
pub fn key_to_action(key: &str) -> Option<&'static str> {
    match key {
        "0" => Some("0"),
        "1" => Some("1"),
        "2" => Some("2"),
        "3" => Some("3"),
        "4" => Some("4"),
        "5" => Some("5"),
        "6" => Some("6"),
        "7" => Some("7"),
        "8" => Some("8"),
        "9" => Some("9"),
        "," => Some(","),
        "." => Some("."),
        "\r" | "\n" | "\u{3}" => Some("enter"),
        "+" => Some("+"),
        "-" => Some("−"),
        "*" => Some("×"),
        "/" => Some("÷"),
        "%" => Some("%"),
        "\u{1b}" => Some("C"),
        "\u{8}" | "\u{7f}" => Some("⌫"),
        "n" => Some("+/−"),
        "x" => Some("x↔y"),
        "d" => Some("dup"),
        "D" => Some("drop"),
        "r" => Some("R↓"),
        "R" => Some("R↑"),
        _ => None,
    }
}

/// Mappa le scorciatoie con il modificatore `Alt`/`Option`.
#[must_use]
pub fn option_key_to_action(key: &str) -> Option<&'static str> {
    match key {
        "q" | "Q" => Some("√"),
        "l" | "L" => Some("ln"),
        "g" | "G" => Some("log"),
        "x" | "X" => Some("e^x"),
        "i" | "I" => Some("1/x"),
        "p" | "P" => Some("π"),
        "s" | "S" => Some("sin"),
        "c" | "C" => Some("cos"),
        "t" | "T" => Some("tan"),
        "e" | "E" => Some("e"),
        "m" | "M" => Some("STO"),
        "r" | "R" => Some("RCL"),
        _ => None,
    }
}
