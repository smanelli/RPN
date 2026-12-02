//! Specifiche dei pulsanti, mappature e macchina a stati per la UI GTK.
//!
//! Questo modulo non contiene dipendenze GTK/GDK ed è eseguibile ed esaminabile
//! in modalità headless in qualsiasi ambiente, inclusa la CI senza display.
//!
//! NOTA DI ARCHITETTURA: le tavole dei pulsanti, tooltip e scorciatoie sono copiate da
//! `crates/rpn-ui-macos/src/main.rs`. La duplicazione è intenzionale per evitare accoppiamento
//! tra crate UI (`rpn-ui-gtk` non dipende da `rpn-ui-macos`). La verità semantica resta `rpn-core`,
//! le tavole sono solo aspetti grafici della rispettiva interfaccia.

use rpn_core::{Command, Op};

pub const WINDOW_WIDTH_STANDARD: i32 = 360;
pub const WINDOW_WIDTH_SCIENTIFIC: i32 = 528;
pub const WINDOW_WIDTH_PROGRAMMER: i32 = 528;
pub const WINDOW_HEIGHT_STANDARD: i32 = 660;
pub const WINDOW_HEIGHT_SCIENTIFIC: i32 = 744;
pub const WINDOW_HEIGHT_PROGRAMMER: i32 = 840;
#[allow(dead_code)]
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

/// Modalità di visualizzazione dell'interfaccia ciclica: Base -> Scientifica -> Programmatore -> Base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode {
    #[default]
    Standard,
    Scientific,
    Programmer,
}

impl ViewMode {
    /// Commuta ciclicamente tra le tre viste: Base -> Scientifica -> Programmatore -> Base.
    #[must_use]
    pub fn cycle(self) -> Self {
        match self {
            Self::Standard => Self::Scientific,
            Self::Scientific => Self::Programmer,
            Self::Programmer => Self::Standard,
        }
    }

    /// Alias per cycle per compatibilità con il codice esistente.
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn toggle(self) -> Self {
        self.cycle()
    }

    #[must_use]
    pub fn is_scientific(self) -> bool {
        matches!(self, Self::Scientific)
    }

    #[must_use]
    pub fn is_programmer(self) -> bool {
        matches!(self, Self::Programmer)
    }

    #[must_use]
    pub fn window_width(self) -> i32 {
        match self {
            Self::Standard => WINDOW_WIDTH_STANDARD,
            Self::Scientific => WINDOW_WIDTH_SCIENTIFIC,
            Self::Programmer => WINDOW_WIDTH_PROGRAMMER,
        }
    }

    #[must_use]
    pub fn window_height(self) -> i32 {
        match self {
            Self::Standard => WINDOW_HEIGHT_STANDARD,
            Self::Scientific => WINDOW_HEIGHT_SCIENTIFIC,
            Self::Programmer => WINDOW_HEIGHT_PROGRAMMER,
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
            tooltip: "per — *",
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

/// Specifiche delle 7 capsule di gestione stack e registri (40x28).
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

/// Specifiche dei 10 tasti scientifici della vista storica di partenza (2 colonne x 5 righe).
#[cfg_attr(not(test), allow(dead_code))]
#[must_use]
pub fn scientific_button_specs() -> [ButtonSpec; 10] {
    [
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

/// Definizioni dei 12 tasti scientifici del livello 1 (posizioni 0..11).
const SCI_LEVEL1_DEFS: [ButtonSpec; 12] = [
    // Col 0, Riga 0 (in alto)
    ButtonSpec {
        title: "x²",
        tooltip: "quadrato — ⌥U",
        shortcut: "⌥U",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 1
    ButtonSpec {
        title: "x³",
        tooltip: "cubo — ⌥3",
        shortcut: "⌥3",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 2
    ButtonSpec {
        title: "xʸ",
        tooltip: "x elevato a y — ⌥W",
        shortcut: "⌥W",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 3
    ButtonSpec {
        title: "10ˣ",
        tooltip: "10 elevato a x — ⌥D",
        shortcut: "⌥D",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 4
    ButtonSpec {
        title: "EE",
        tooltip: "notazione scientifica — ⌥N",
        shortcut: "⌥N",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 5 (in basso)
    ButtonSpec {
        title: "√",
        tooltip: "radice quadrata — ⌥Q",
        shortcut: "⌥Q",
        is_orange: false,
        font_size: 20.0,
    },
    // Col 1, Riga 0 (in alto)
    ButtonSpec {
        title: "∛",
        tooltip: "radice cubica — ⌥B",
        shortcut: "⌥B",
        is_orange: false,
        font_size: 20.0,
    },
    // Col 1, Riga 1
    ButtonSpec {
        title: "ln",
        tooltip: "logaritmo naturale — ⌥L",
        shortcut: "⌥L",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 1, Riga 2
    ButtonSpec {
        title: "log",
        tooltip: "logaritmo in base 10 — ⌥G",
        shortcut: "⌥G",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 1, Riga 3
    ButtonSpec {
        title: "sin",
        tooltip: "seno — ⌥S",
        shortcut: "⌥S",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 1, Riga 4
    ButtonSpec {
        title: "cos",
        tooltip: "coseno — ⌥C",
        shortcut: "⌥C",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 1, Riga 5 (in basso)
    ButtonSpec {
        title: "tan",
        tooltip: "tangente — ⌥T",
        shortcut: "⌥T",
        is_orange: false,
        font_size: 18.0,
    },
];

/// Definizioni dei 12 tasti scientifici del livello 2 (seconda funzione 2º).
const SCI_LEVEL2_DEFS: [ButtonSpec; 12] = [
    // Col 0, Riga 0 (in alto)
    ButtonSpec {
        title: "1/x",
        tooltip: "uno su X — ⌥I",
        shortcut: "⌥I",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 1
    ButtonSpec {
        title: "e^x",
        tooltip: "e elevato a X — ⌥X",
        shortcut: "⌥X",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 2
    ButtonSpec {
        title: "ʸ√x",
        tooltip: "radice y-esima di x — ⌥Y",
        shortcut: "⌥Y",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 0, Riga 3
    ButtonSpec {
        title: "π",
        tooltip: "pi greco — ⌥P",
        shortcut: "⌥P",
        is_orange: false,
        font_size: 20.0,
    },
    // Col 0, Riga 4
    ButtonSpec {
        title: "e",
        tooltip: "costante e — ⌥E",
        shortcut: "⌥E",
        is_orange: false,
        font_size: 20.0,
    },
    // Col 0, Riga 5 (in basso)
    ButtonSpec {
        title: "x!",
        tooltip: "fattoriale — ⌥F",
        shortcut: "⌥F",
        is_orange: false,
        font_size: 18.0,
    },
    // Col 1, Riga 0 (in alto)
    ButtonSpec {
        title: "sinh",
        tooltip: "seno iperbolico — ⌥H",
        shortcut: "⌥H",
        is_orange: false,
        font_size: 16.0,
    },
    // Col 1, Riga 1
    ButtonSpec {
        title: "cosh",
        tooltip: "coseno iperbolico — ⌥O",
        shortcut: "⌥O",
        is_orange: false,
        font_size: 16.0,
    },
    // Col 1, Riga 2
    ButtonSpec {
        title: "tanh",
        tooltip: "tangente iperbolica — ⌥Z",
        shortcut: "⌥Z",
        is_orange: false,
        font_size: 16.0,
    },
    // Col 1, Riga 3
    ButtonSpec {
        title: "sin⁻¹",
        tooltip: "arcoseno — ⌥J",
        shortcut: "⌥J",
        is_orange: false,
        font_size: 16.0,
    },
    // Col 1, Riga 4
    ButtonSpec {
        title: "cos⁻¹",
        tooltip: "arcocoseno — ⌥K",
        shortcut: "⌥K",
        is_orange: false,
        font_size: 16.0,
    },
    // Col 1, Riga 5 (in basso)
    ButtonSpec {
        title: "tan⁻¹",
        tooltip: "arcotangente — ⌥V",
        shortcut: "⌥V",
        is_orange: false,
        font_size: 16.0,
    },
];

/// Specifiche dei 12 tasti scientifici (2 colonne x 6 righe) in base al livello attivo (1 o 2).
#[must_use]
pub fn scientific_button_specs_level(is_second: bool) -> [ButtonSpec; 12] {
    if is_second {
        SCI_LEVEL2_DEFS
    } else {
        SCI_LEVEL1_DEFS
    }
}

/// Specifica del tasto per commutare la seconda funzione (2º, 76x28).
#[must_use]
pub fn second_button_spec(scientific: bool) -> ButtonSpec {
    let _ = scientific;
    ButtonSpec {
        title: "2º",
        tooltip: "seconda funzione: inverte i tasti scientifici — ⌥2",
        shortcut: "⌥2",
        is_orange: false,
        font_size: 13.0,
    }
}

/// Specifica del tasto commutatore gradi/radianti (nel display a sinistra, 44x24).
#[must_use]
pub fn angle_button_spec(deg: bool) -> ButtonSpec {
    let (title, tooltip) = if deg {
        ("Deg", "unità degli angoli: gradi — ⌥A")
    } else {
        ("Rad", "unità degli angoli: radianti — ⌥A")
    };
    ButtonSpec {
        title,
        tooltip,
        shortcut: "⌥A",
        is_orange: false,
        font_size: 11.0,
    }
}

/// Specifiche dei 6 tasti esadecimali A-F in colonna 1 (76x76).
#[must_use]
pub fn hex_button_specs() -> [ButtonSpec; 6] {
    [
        ButtonSpec {
            title: "A",
            tooltip: "cifra esadecimale A — A",
            shortcut: "A",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "B",
            tooltip: "cifra esadecimale B — B",
            shortcut: "B",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "C",
            tooltip: "cifra esadecimale C — C",
            shortcut: "C",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "D",
            tooltip: "cifra esadecimale D — D",
            shortcut: "D",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "E",
            tooltip: "cifra esadecimale E — E",
            shortcut: "E",
            is_orange: false,
            font_size: 24.0,
        },
        ButtonSpec {
            title: "F",
            tooltip: "cifra esadecimale F — F",
            shortcut: "F",
            is_orange: false,
            font_size: 24.0,
        },
    ]
}

/// Specifiche dei 9 tasti delle operazioni sui bit in colonna 0 (76x42).
#[must_use]
pub fn bit_op_button_specs() -> [ButtonSpec; 9] {
    [
        ButtonSpec {
            title: "NOT",
            tooltip: "negazione bit a bit — not",
            shortcut: "not",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "AND",
            tooltip: "AND bit a bit — and",
            shortcut: "and",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "OR",
            tooltip: "OR bit a bit — or",
            shortcut: "or",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "XOR",
            tooltip: "XOR bit a bit — xor",
            shortcut: "xor",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "<<",
            tooltip: "scorrimento a sinistra — <<",
            shortcut: "<<",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: ">>",
            tooltip: "scorrimento a destra — >>",
            shortcut: ">>",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "ROL",
            tooltip: "rotazione a sinistra — rol",
            shortcut: "rol",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "ROR",
            tooltip: "rotazione a destra — ror",
            shortcut: "ror",
            is_orange: false,
            font_size: 14.0,
        },
        ButtonSpec {
            title: "BSWAP",
            tooltip: "inversione dell'ordine dei byte — bswap",
            shortcut: "bswap",
            is_orange: false,
            font_size: 14.0,
        },
    ]
}

/// Specifiche dei 4 tasti di selezione della base numerica (HEX, DEC, OCT, BIN, 118x28).
#[must_use]
pub fn base_button_specs() -> [ButtonSpec; 4] {
    [
        ButtonSpec {
            title: "HEX",
            tooltip: "base esadecimale — hex",
            shortcut: "hex",
            is_orange: false,
            font_size: 13.0,
        },
        ButtonSpec {
            title: "DEC",
            tooltip: "base decimale — dec",
            shortcut: "dec",
            is_orange: false,
            font_size: 13.0,
        },
        ButtonSpec {
            title: "OCT",
            tooltip: "base ottale — oct",
            shortcut: "oct",
            is_orange: false,
            font_size: 13.0,
        },
        ButtonSpec {
            title: "BIN",
            tooltip: "base binaria — bin",
            shortcut: "bin",
            is_orange: false,
            font_size: 13.0,
        },
    ]
}

/// Tooltip per i 64 bit (MSB 63 a LSB 0).
pub const BIT_TOOLTIPS: [&str; 64] = [
    "bit 63 — clicca per capovolgere",
    "bit 62 — clicca per capovolgere",
    "bit 61 — clicca per capovolgere",
    "bit 60 — clicca per capovolgere",
    "bit 59 — clicca per capovolgere",
    "bit 58 — clicca per capovolgere",
    "bit 57 — clicca per capovolgere",
    "bit 56 — clicca per capovolgere",
    "bit 55 — clicca per capovolgere",
    "bit 54 — clicca per capovolgere",
    "bit 53 — clicca per capovolgere",
    "bit 52 — clicca per capovolgere",
    "bit 51 — clicca per capovolgere",
    "bit 50 — clicca per capovolgere",
    "bit 49 — clicca per capovolgere",
    "bit 48 — clicca per capovolgere",
    "bit 47 — clicca per capovolgere",
    "bit 46 — clicca per capovolgere",
    "bit 45 — clicca per capovolgere",
    "bit 44 — clicca per capovolgere",
    "bit 43 — clicca per capovolgere",
    "bit 42 — clicca per capovolgere",
    "bit 41 — clicca per capovolgere",
    "bit 40 — clicca per capovolgere",
    "bit 39 — clicca per capovolgere",
    "bit 38 — clicca per capovolgere",
    "bit 37 — clicca per capovolgere",
    "bit 36 — clicca per capovolgere",
    "bit 35 — clicca per capovolgere",
    "bit 34 — clicca per capovolgere",
    "bit 33 — clicca per capovolgere",
    "bit 32 — clicca per capovolgere",
    "bit 31 — clicca per capovolgere",
    "bit 30 — clicca per capovolgere",
    "bit 29 — clicca per capovolgere",
    "bit 28 — clicca per capovolgere",
    "bit 27 — clicca per capovolgere",
    "bit 26 — clicca per capovolgere",
    "bit 25 — clicca per capovolgere",
    "bit 24 — clicca per capovolgere",
    "bit 23 — clicca per capovolgere",
    "bit 22 — clicca per capovolgere",
    "bit 21 — clicca per capovolgere",
    "bit 20 — clicca per capovolgere",
    "bit 19 — clicca per capovolgere",
    "bit 18 — clicca per capovolgere",
    "bit 17 — clicca per capovolgere",
    "bit 16 — clicca per capovolgere",
    "bit 15 — clicca per capovolgere",
    "bit 14 — clicca per capovolgere",
    "bit 13 — clicca per capovolgere",
    "bit 12 — clicca per capovolgere",
    "bit 11 — clicca per capovolgere",
    "bit 10 — clicca per capovolgere",
    "bit 9 — clicca per capovolgere",
    "bit 8 — clicca per capovolgere",
    "bit 7 — clicca per capovolgere",
    "bit 6 — clicca per capovolgere",
    "bit 5 — clicca per capovolgere",
    "bit 4 — clicca per capovolgere",
    "bit 3 — clicca per capovolgere",
    "bit 2 — clicca per capovolgere",
    "bit 1 — clicca per capovolgere",
    "bit 0 — clicca per capovolgere",
];

/// Scorciatoie per i 64 bit (MSB 63 a LSB 0).
pub const BIT_SHORTCUTS: [&str; 64] = [
    "bit 63", "bit 62", "bit 61", "bit 60", "bit 59", "bit 58", "bit 57", "bit 56", "bit 55",
    "bit 54", "bit 53", "bit 52", "bit 51", "bit 50", "bit 49", "bit 48", "bit 47", "bit 46",
    "bit 45", "bit 44", "bit 43", "bit 42", "bit 41", "bit 40", "bit 39", "bit 38", "bit 37",
    "bit 36", "bit 35", "bit 34", "bit 33", "bit 32", "bit 31", "bit 30", "bit 29", "bit 28",
    "bit 27", "bit 26", "bit 25", "bit 24", "bit 23", "bit 22", "bit 21", "bit 20", "bit 19",
    "bit 18", "bit 17", "bit 16", "bit 15", "bit 14", "bit 13", "bit 12", "bit 11", "bit 10",
    "bit 9", "bit 8", "bit 7", "bit 6", "bit 5", "bit 4", "bit 3", "bit 2", "bit 1", "bit 0",
];

/// Specifiche dei 64 elementi della parola a 64 bit.
#[must_use]
pub fn bit_row_specs() -> [ButtonSpec; 64] {
    let mut specs = [ButtonSpec {
        title: "0",
        tooltip: "",
        shortcut: "",
        is_orange: false,
        font_size: 9.0,
    }; 64];

    for (idx, spec) in specs.iter_mut().enumerate() {
        *spec = ButtonSpec {
            title: "0",
            tooltip: BIT_TOOLTIPS[idx],
            shortcut: BIT_SHORTCUTS[idx],
            is_orange: false,
            font_size: 9.0,
        };
    }

    specs
}

/// Specifica del pulsante di commutazione della vista (36x36).
/// Il commutatore è ciclico (Base -> Scientifica -> Programmatore -> Base);
/// etichetta e tooltip indicano la vista di destinazione.
#[must_use]
pub fn toggle_button_spec(mode: ViewMode) -> ButtonSpec {
    let (title, tooltip) = match mode {
        ViewMode::Standard => ("sci", "passa alla vista scientifica — ⌘K"),
        ViewMode::Scientific => ("prog", "passa alla vista programmatore — ⌘K"),
        ViewMode::Programmer => ("base", "passa alla vista base — ⌘K"),
    };
    ButtonSpec {
        title,
        tooltip,
        shortcut: "⌘K",
        is_orange: false,
        font_size: 13.0,
    }
}

/// Specifica predefinita del commutatore (per retrocompatibilità).
#[cfg_attr(not(test), allow(dead_code))]
#[must_use]
pub fn toggle_button_spec_default() -> ButtonSpec {
    toggle_button_spec(ViewMode::Standard)
}

/// Restituisce i pulsanti visibili per ciascuna vista specifica.
#[cfg_attr(not(test), allow(dead_code))]
#[must_use]
pub fn buttons_for_view(mode: ViewMode) -> Vec<ButtonSpec> {
    match mode {
        ViewMode::Standard => {
            let mut v = Vec::with_capacity(28);
            v.extend(keypad_button_specs());
            v.extend(capsule_button_specs());
            v.push(toggle_button_spec(mode));
            v
        }
        ViewMode::Scientific => {
            let mut v = Vec::with_capacity(41);
            v.extend(keypad_button_specs());
            v.extend(capsule_button_specs());
            v.extend(scientific_button_specs_level(false));
            v.push(toggle_button_spec(mode));
            v.push(second_button_spec(false));
            v
        }
        ViewMode::Programmer => {
            let mut v = Vec::with_capacity(111);
            v.extend(keypad_button_specs());
            v.extend(hex_button_specs());
            v.extend(bit_op_button_specs());
            v.extend(capsule_button_specs());
            v.extend(base_button_specs());
            v.extend(bit_row_specs());
            v.push(toggle_button_spec(mode));
            v
        }
    }
}

/// Restituisce le specifiche dei 38 pulsanti storici della vista base (compatibilità con test baseline).
#[cfg_attr(not(test), allow(dead_code))]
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
    specs.push(toggle_button_spec_default());
    specs
}

/// Restituisce le specifiche di tutti i 124 pulsanti creati nell'applicazione.
#[allow(dead_code)]
#[must_use]
pub fn all_app_button_specs() -> Vec<ButtonSpec> {
    let mut specs = Vec::with_capacity(124);
    for k in keypad_button_specs() {
        specs.push(k);
    }
    for c in capsule_button_specs() {
        specs.push(c);
    }
    for s in scientific_button_specs_level(false) {
        specs.push(s);
    }
    specs.push(toggle_button_spec(ViewMode::Standard));
    specs.push(second_button_spec(false));
    for h in hex_button_specs() {
        specs.push(h);
    }
    for b in bit_op_button_specs() {
        specs.push(b);
    }
    for base in base_button_specs() {
        specs.push(base);
    }
    for bit in bit_row_specs() {
        specs.push(bit);
    }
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
        // Scientifici Livello 1
        "x²" | "sq" => Some(Op::Square),
        "x³" | "cube" => Some(Op::Cube),
        "xʸ" | "pow" => Some(Op::Pow),
        "10ˣ" | "exp10" => Some(Op::Exp10),
        "EE" | "ee" => Some(Op::Ee),
        "√" | "sqrt" => Some(Op::Sqrt),
        "∛" | "cbrt" => Some(Op::Cbrt),
        "ln" => Some(Op::Ln),
        "log" => Some(Op::Log10),
        "sin" => Some(Op::Sin),
        "cos" => Some(Op::Cos),
        "tan" => Some(Op::Tan),
        // Scientifici Livello 2
        "1/x" | "inv" => Some(Op::Inv),
        "e^x" | "exp" => Some(Op::Exp),
        "ʸ√x" | "yroot" => Some(Op::NthRoot),
        "π" | "pi" => Some(Op::Pi),
        "e" => Some(Op::E),
        "x!" | "fact" | "!" => Some(Op::Factorial),
        "sinh" => Some(Op::Sinh),
        "cosh" => Some(Op::Cosh),
        "tanh" => Some(Op::Tanh),
        "sin⁻¹" | "asin" => Some(Op::Asin),
        "cos⁻¹" | "acos" => Some(Op::Acos),
        "tan⁻¹" | "atan" => Some(Op::Atan),
        // Operazioni sui bit
        "NOT" | "not" | "~" => Some(Op::BitNot),
        "AND" | "and" | "&" => Some(Op::BitAnd),
        "OR" | "or" | "|" => Some(Op::BitOr),
        "XOR" | "xor" | "^" => Some(Op::BitXor),
        "<<" | "shl" => Some(Op::Shl),
        ">>" | "shr" => Some(Op::Shr),
        "ROL" | "rol" => Some(Op::RotateLeft),
        "ROR" | "ror" => Some(Op::RotateRight),
        "BSWAP" | "bswap" => Some(Op::ByteFlip),
        _ => None,
    }
}

/// Mappa le scorciatoie con il tasto Alt/Option (scientifico, registri, 2º e Deg/Rad).
#[must_use]
pub fn option_key_to_action(key: &str) -> Option<&'static str> {
    match key {
        // Funzioni scientifiche Livello 1
        "q" | "Q" => Some("√"),
        "l" | "L" => Some("ln"),
        "g" | "G" => Some("log"),
        "s" | "S" => Some("sin"),
        "c" | "C" => Some("cos"),
        "t" | "T" => Some("tan"),
        "u" | "U" => Some("x²"),
        "3" => Some("x³"),
        "w" | "W" => Some("xʸ"),
        "d" | "D" => Some("10ˣ"),
        "n" | "N" => Some("EE"),
        "b" | "B" => Some("∛"),
        // Funzioni scientifiche Livello 2
        "i" | "I" => Some("1/x"),
        "x" | "X" => Some("e^x"),
        "p" | "P" => Some("π"),
        "e" | "E" => Some("e"),
        "y" | "Y" => Some("ʸ√x"),
        "f" | "F" => Some("x!"),
        "h" | "H" => Some("sinh"),
        "o" | "O" => Some("cosh"),
        "z" | "Z" => Some("tanh"),
        "j" | "J" => Some("sin⁻¹"),
        "k" | "K" => Some("cos⁻¹"),
        "v" | "V" => Some("tan⁻¹"),
        // Comandi registri di memoria
        "m" | "M" => Some("STO"),
        "r" | "R" => Some("RCL"),
        // Tasto seconda funzione (2º)
        "2" => Some("2º"),
        // Commutatore angolare gradi/radianti
        "a" | "A" => Some("deg_rad_toggle"),
        _ => None,
    }
}

/// Mappa l'input da tastiera fisica nell'azione corrispondente.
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
        "&" => Some("AND"),
        "|" => Some("OR"),
        "^" => Some("XOR"),
        "~" => Some("NOT"),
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
