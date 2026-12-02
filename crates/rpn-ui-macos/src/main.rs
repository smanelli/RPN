//! Sonda UI nativa per macOS della calcolatrice RPN (`objc2-app-kit`).
//!
//! Mostra una singola finestra con widget AppKit di sistema (display multi-riga,
//! riga di capsule per lo stack e tastierino con supporto scientifico e registri)
//! collegati direttamente al motore `rpn_core::Engine`.
//!
//! Vedi `DESIGN.md`, §9 e decisioni D3, D9, D10, D12, D15, D16, D17.

#[cfg(not(target_os = "macos"))]
use rpn_core as _;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("rpn-app: solo macOS");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    macos::main();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
        NSAutoresizingMaskOptions, NSBackingStoreType, NSBezelStyle, NSBox, NSBoxType, NSButton,
        NSColor, NSEvent, NSEventModifierFlags, NSFont, NSFontWeightRegular, NSMenu, NSMenuItem,
        NSPasteboard, NSPasteboardTypeString, NSResponder, NSTextAlignment, NSTextField, NSView,
        NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{
        MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
    };
    use rpn_core::{AngleMode, Command, Engine, Op};

    pub const WINDOW_WIDTH_STANDARD: f64 = 360.0;
    pub const WINDOW_WIDTH_SCIENTIFIC: f64 = 528.0;
    pub const WINDOW_HEIGHT: f64 = 744.0;

    pub const KEYPAD_COLS_STANDARD: [f64; 4] = [16.0, 100.0, 184.0, 268.0];
    pub const KEYPAD_COLS_SCIENTIFIC: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];

    pub const CAPSULE_WIDTH: f64 = 40.0;
    pub const CAPSULE_HEIGHT: f64 = 28.0;
    pub const CAPSULE_FONT_SIZE: f64 = 12.0;

    pub const TOGGLE_SIZE: f64 = 36.0;
    pub const TOGGLE_Y: f64 = 704.0;

    pub const SECOND_BUTTON_WIDTH: f64 = 76.0;
    pub const SECOND_BUTTON_HEIGHT: f64 = 28.0;
    pub const SECOND_BUTTON_Y: f64 = 524.0;

    pub const ANGLE_BUTTON_WIDTH: f64 = 44.0;
    pub const ANGLE_BUTTON_HEIGHT: f64 = 24.0;
    pub const ANGLE_BUTTON_X: f64 = 20.0;
    pub const ANGLE_BUTTON_Y: f64 = 568.0;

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
        pub fn window_width(self) -> f64 {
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
                PendingState::None => None,
                PendingState::Store => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::Store(reg)),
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

    /// Specifica di configurazione per un singolo pulsante dell'interfaccia.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ButtonSpec {
        pub title: &'static str,
        pub tooltip: &'static str,
        pub shortcut: &'static str,
        pub is_orange: bool,
        pub font_size: f64,
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    struct KeyDef {
        title: &'static str,
        tooltip: &'static str,
        shortcut: &'static str,
        is_orange: bool,
        font_size: f64,
    }

    struct SciKeyDef {
        title: &'static str,
        tooltip: &'static str,
        shortcut: &'static str,
        font_size: f64,
    }

    const SCI_LEVEL1_DEFS: [SciKeyDef; 12] = [
        // Pos 1 (Col 0, Row 5, y = 436)
        SciKeyDef {
            title: "x²",
            tooltip: "quadrato — ⌥U",
            shortcut: "⌥U",
            font_size: 18.0,
        },
        // Pos 2 (Col 0, Row 4, y = 352)
        SciKeyDef {
            title: "x³",
            tooltip: "cubo — ⌥3",
            shortcut: "⌥3",
            font_size: 18.0,
        },
        // Pos 3 (Col 0, Row 3, y = 268)
        SciKeyDef {
            title: "xʸ",
            tooltip: "x elevato a y — ⌥W",
            shortcut: "⌥W",
            font_size: 18.0,
        },
        // Pos 4 (Col 0, Row 2, y = 184)
        SciKeyDef {
            title: "10ˣ",
            tooltip: "10 elevato a x — ⌥D",
            shortcut: "⌥D",
            font_size: 18.0,
        },
        // Pos 5 (Col 0, Row 1, y = 100)
        SciKeyDef {
            title: "EE",
            tooltip: "notazione scientifica — ⌥N",
            shortcut: "⌥N",
            font_size: 18.0,
        },
        // Pos 6 (Col 0, Row 0, y = 16)
        SciKeyDef {
            title: "√",
            tooltip: "radice quadrata — ⌥Q",
            shortcut: "⌥Q",
            font_size: 20.0,
        },
        // Pos 7 (Col 1, Row 5, y = 436)
        SciKeyDef {
            title: "∛",
            tooltip: "radice cubica — ⌥B",
            shortcut: "⌥B",
            font_size: 20.0,
        },
        // Pos 8 (Col 1, Row 4, y = 352)
        SciKeyDef {
            title: "ln",
            tooltip: "logaritmo naturale — ⌥L",
            shortcut: "⌥L",
            font_size: 18.0,
        },
        // Pos 9 (Col 1, Row 3, y = 268)
        SciKeyDef {
            title: "log",
            tooltip: "logaritmo in base 10 — ⌥G",
            shortcut: "⌥G",
            font_size: 18.0,
        },
        // Pos 10 (Col 1, Row 2, y = 184)
        SciKeyDef {
            title: "sin",
            tooltip: "seno — ⌥S",
            shortcut: "⌥S",
            font_size: 18.0,
        },
        // Pos 11 (Col 1, Row 1, y = 100)
        SciKeyDef {
            title: "cos",
            tooltip: "coseno — ⌥C",
            shortcut: "⌥C",
            font_size: 18.0,
        },
        // Pos 12 (Col 1, Row 0, y = 16)
        SciKeyDef {
            title: "tan",
            tooltip: "tangente — ⌥T",
            shortcut: "⌥T",
            font_size: 18.0,
        },
    ];

    const SCI_LEVEL2_DEFS: [SciKeyDef; 12] = [
        // Pos 1 (Col 0, Row 5, y = 436)
        SciKeyDef {
            title: "1/x",
            tooltip: "uno su X — ⌥I",
            shortcut: "⌥I",
            font_size: 18.0,
        },
        // Pos 2 (Col 0, Row 4, y = 352)
        SciKeyDef {
            title: "e^x",
            tooltip: "e elevato a X — ⌥X",
            shortcut: "⌥X",
            font_size: 18.0,
        },
        // Pos 3 (Col 0, Row 3, y = 268)
        SciKeyDef {
            title: "ʸ√x",
            tooltip: "radice y-esima di x — ⌥Y",
            shortcut: "⌥Y",
            font_size: 18.0,
        },
        // Pos 4 (Col 0, Row 2, y = 184)
        SciKeyDef {
            title: "π",
            tooltip: "pi greco — ⌥P",
            shortcut: "⌥P",
            font_size: 20.0,
        },
        // Pos 5 (Col 0, Row 1, y = 100)
        SciKeyDef {
            title: "e",
            tooltip: "costante e — ⌥E",
            shortcut: "⌥E",
            font_size: 20.0,
        },
        // Pos 6 (Col 0, Row 0, y = 16)
        SciKeyDef {
            title: "x!",
            tooltip: "fattoriale — ⌥F",
            shortcut: "⌥F",
            font_size: 18.0,
        },
        // Pos 7 (Col 1, Row 5, y = 436)
        SciKeyDef {
            title: "sinh",
            tooltip: "seno iperbolico — ⌥H",
            shortcut: "⌥H",
            font_size: 16.0,
        },
        // Pos 8 (Col 1, Row 4, y = 352)
        SciKeyDef {
            title: "cosh",
            tooltip: "coseno iperbolico — ⌥O",
            shortcut: "⌥O",
            font_size: 16.0,
        },
        // Pos 9 (Col 1, Row 3, y = 268)
        SciKeyDef {
            title: "tanh",
            tooltip: "tangente iperbolica — ⌥Z",
            shortcut: "⌥Z",
            font_size: 16.0,
        },
        // Pos 10 (Col 1, Row 2, y = 184)
        SciKeyDef {
            title: "sin⁻¹",
            tooltip: "arcoseno — ⌥J",
            shortcut: "⌥J",
            font_size: 16.0,
        },
        // Pos 11 (Col 1, Row 1, y = 100)
        SciKeyDef {
            title: "cos⁻¹",
            tooltip: "arcocoseno — ⌥K",
            shortcut: "⌥K",
            font_size: 16.0,
        },
        // Pos 12 (Col 1, Row 0, y = 16)
        SciKeyDef {
            title: "tan⁻¹",
            tooltip: "arcotangente — ⌥V",
            shortcut: "⌥V",
            font_size: 16.0,
        },
    ];

    const SCI_POSITIONS: [(f64, f64); 12] = [
        (16.0, 436.0),  // Pos 1: Col 0, Row 5
        (16.0, 352.0),  // Pos 2: Col 0, Row 4
        (16.0, 268.0),  // Pos 3: Col 0, Row 3
        (16.0, 184.0),  // Pos 4: Col 0, Row 2
        (16.0, 100.0),  // Pos 5: Col 0, Row 1
        (16.0, 16.0),   // Pos 6: Col 0, Row 0
        (100.0, 436.0), // Pos 7: Col 1, Row 5
        (100.0, 352.0), // Pos 8: Col 1, Row 4
        (100.0, 268.0), // Pos 9: Col 1, Row 3
        (100.0, 184.0), // Pos 10: Col 1, Row 2
        (100.0, 100.0), // Pos 11: Col 1, Row 1
        (100.0, 16.0),  // Pos 12: Col 1, Row 0
    ];

    /// Specifiche dei 12 tasti scientifici (2 colonne x 6 righe) in base al livello attivo (1 o 2).
    #[must_use]
    pub fn scientific_button_specs_level(is_second: bool) -> [ButtonSpec; 12] {
        let defs = if is_second {
            &SCI_LEVEL2_DEFS
        } else {
            &SCI_LEVEL1_DEFS
        };

        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 0.0,
            x: 0.0,
            y: 0.0,
            width: 76.0,
            height: 76.0,
        }; 12];

        for i in 0..12 {
            let (x, y) = SCI_POSITIONS[i];
            specs[i] = ButtonSpec {
                title: defs[i].title,
                tooltip: defs[i].tooltip,
                shortcut: defs[i].shortcut,
                is_orange: false,
                font_size: defs[i].font_size,
                x,
                y,
                width: 76.0,
                height: 76.0,
            };
        }

        specs
    }

    /// Specifiche dei 12 tasti scientifici al livello base (livello 1).
    #[must_use]
    pub fn scientific_button_specs() -> [ButtonSpec; 12] {
        scientific_button_specs_level(false)
    }

    /// Specifica del tasto per commutare la seconda funzione (2º, y = 524 sopra la colonna scientifica).
    #[must_use]
    pub fn second_button_spec(scientific: bool) -> ButtonSpec {
        let _ = scientific;
        ButtonSpec {
            title: "2º",
            tooltip: "seconda funzione: inverte i tasti scientifici — ⌥2",
            shortcut: "⌥2",
            is_orange: false,
            font_size: 13.0,
            x: 16.0,
            y: SECOND_BUTTON_Y,
            width: SECOND_BUTTON_WIDTH,
            height: SECOND_BUTTON_HEIGHT,
        }
    }

    /// Specifica del tasto commutatore gradi/radianti (nel display a sinistra, y = 568).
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
            x: ANGLE_BUTTON_X,
            y: ANGLE_BUTTON_Y,
            width: ANGLE_BUTTON_WIDTH,
            height: ANGLE_BUTTON_HEIGHT,
        }
    }

    /// Specifiche dei 20 tasti del tastierino standard (4 colonne x 5 righe).
    #[must_use]
    pub fn keypad_button_specs(scientific: bool) -> [ButtonSpec; 20] {
        const KEYPAD_DEFS: [[KeyDef; 4]; 5] = [
            // Riga 0 (y = 16)
            [
                KeyDef {
                    title: "+/−",
                    tooltip: "cambia segno — n",
                    shortcut: "n",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "0",
                    tooltip: "cifra 0 — 0",
                    shortcut: "0",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: ",",
                    tooltip: "separatore decimale — , oppure .",
                    shortcut: ", oppure .",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "enter",
                    tooltip: "impila il numero — ↩",
                    shortcut: "Return / Enter",
                    is_orange: true,
                    font_size: 18.0,
                },
            ],
            // Riga 1 (y = 100)
            [
                KeyDef {
                    title: "1",
                    tooltip: "cifra 1 — 1",
                    shortcut: "1",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "2",
                    tooltip: "cifra 2 — 2",
                    shortcut: "2",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "3",
                    tooltip: "cifra 3 — 3",
                    shortcut: "3",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "+",
                    tooltip: "più — +",
                    shortcut: "+",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
            // Riga 2 (y = 184)
            [
                KeyDef {
                    title: "4",
                    tooltip: "cifra 4 — 4",
                    shortcut: "4",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "5",
                    tooltip: "cifra 5 — 5",
                    shortcut: "5",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "6",
                    tooltip: "cifra 6 — 6",
                    shortcut: "6",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "−",
                    tooltip: "meno — -",
                    shortcut: "-",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
            // Riga 3 (y = 268)
            [
                KeyDef {
                    title: "7",
                    tooltip: "cifra 7 — 7",
                    shortcut: "7",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "8",
                    tooltip: "cifra 8 — 8",
                    shortcut: "8",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "9",
                    tooltip: "cifra 9 — 9",
                    shortcut: "9",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "×",
                    tooltip: "moltiplicato — *",
                    shortcut: "*",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
            // Riga 4 (y = 352)
            [
                KeyDef {
                    title: "⌫",
                    tooltip: "cancella l'ultima cifra — ⌫",
                    shortcut: "Backspace / Delete",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "C",
                    tooltip: "azzera tutto — Esc",
                    shortcut: "Esc",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "%",
                    tooltip: "percento: divide per 100 — %",
                    shortcut: "%",
                    is_orange: false,
                    font_size: 24.0,
                },
                KeyDef {
                    title: "÷",
                    tooltip: "diviso — /",
                    shortcut: "/",
                    is_orange: true,
                    font_size: 24.0,
                },
            ],
        ];

        let cols = if scientific {
            [
                KEYPAD_COLS_SCIENTIFIC[2],
                KEYPAD_COLS_SCIENTIFIC[3],
                KEYPAD_COLS_SCIENTIFIC[4],
                KEYPAD_COLS_SCIENTIFIC[5],
            ]
        } else {
            KEYPAD_COLS_STANDARD
        };

        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 0.0,
            x: 0.0,
            y: 0.0,
            width: 76.0,
            height: 76.0,
        }; 20];

        let mut idx = 0;
        for (row_idx, row) in KEYPAD_DEFS.iter().enumerate() {
            let y = 16.0 + row_idx as f64 * 84.0;
            for (col_idx, def) in row.iter().enumerate() {
                let x = cols[col_idx];
                specs[idx] = ButtonSpec {
                    title: def.title,
                    tooltip: def.tooltip,
                    shortcut: def.shortcut,
                    is_orange: def.is_orange,
                    font_size: def.font_size,
                    x,
                    y,
                    width: 76.0,
                    height: 76.0,
                };
                idx += 1;
            }
        }

        specs
    }

    /// Specifiche delle 7 capsule di gestione stack e registri (y = 440).
    #[must_use]
    pub fn capsule_button_specs(scientific: bool) -> [ButtonSpec; 7] {
        const CAPSULE_DEFS: [(&str, &str, &str); 7] = [
            ("x↔y", "scambia X e Y — x", "x"),
            ("dup", "duplica la cima — d", "d"),
            ("R↓", "rotola lo stack in giù — r", "r"),
            ("R↑", "rotola lo stack in su — ⇧R", "⇧R"),
            ("drop", "elimina la cima — ⇧D", "⇧D"),
            (
                "STO",
                "memorizza X in un registro: premi e poi la cifra — ⌥M",
                "⌥M",
            ),
            (
                "RCL",
                "richiama un registro: premi e poi la cifra — ⌥R",
                "⌥R",
            ),
        ];

        let start_x = if scientific { 184.0 } else { 16.0 };
        let mut specs = [ButtonSpec {
            title: "",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: CAPSULE_FONT_SIZE,
            x: 0.0,
            y: 524.0,
            width: CAPSULE_WIDTH,
            height: CAPSULE_HEIGHT,
        }; 7];

        for (idx, &(title, tooltip, shortcut)) in CAPSULE_DEFS.iter().enumerate() {
            let x = start_x + idx as f64 * (CAPSULE_WIDTH + 8.0);
            specs[idx] = ButtonSpec {
                title,
                tooltip,
                shortcut,
                is_orange: false,
                font_size: CAPSULE_FONT_SIZE,
                x,
                y: 524.0,
                width: CAPSULE_WIDTH,
                height: CAPSULE_HEIGHT,
            };
        }

        specs
    }

    /// Specifica del pulsante di commutazione della vista (sci, 36x36, y = 704).
    #[must_use]
    pub fn toggle_button_spec(scientific: bool) -> ButtonSpec {
        let x = if scientific {
            WINDOW_WIDTH_SCIENTIFIC - 16.0 - TOGGLE_SIZE
        } else {
            WINDOW_WIDTH_STANDARD - 16.0 - TOGGLE_SIZE
        };
        ButtonSpec {
            title: "sci",
            tooltip: "tastierino scientifico: mostra o nascondi — ⌘K",
            shortcut: "⌘K",
            is_orange: false,
            font_size: 13.0,
            x,
            y: TOGGLE_Y,
            width: TOGGLE_SIZE,
            height: TOGGLE_SIZE,
        }
    }

    /// Restituisce le specifiche di tutti i 41 pulsanti (20 tastierino + 7 capsule + 12 scientifici + 1 commutatore sci + 1 tasto 2º).
    #[must_use]
    pub fn all_button_specs() -> Vec<ButtonSpec> {
        let mut specs = Vec::with_capacity(41);
        for k in keypad_button_specs(false) {
            specs.push(k);
        }
        for c in capsule_button_specs(false) {
            specs.push(c);
        }
        for s in scientific_button_specs() {
            specs.push(s);
        }
        specs.push(toggle_button_spec(false));
        specs.push(second_button_spec(false));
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
            _ => None,
        }
    }

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnController`.
    ///
    /// Lo stato è racchiuso in `RefCell` perché le action arrivano tramite riferimento condiviso `&self`.
    struct ControllerIvars {
        engine: RefCell<Engine>,
        buffer: RefCell<String>,
        pending: RefCell<PendingState>,
        view_mode: RefCell<ViewMode>,
        second_function: RefCell<bool>,
        display_x: Retained<NSTextField>,
        display_y: Retained<NSTextField>,
        display_z: Retained<NSTextField>,
        display_t: Retained<NSTextField>,
        window: RefCell<Option<Retained<NSWindow>>>,
        toggle_button: RefCell<Option<Retained<NSButton>>>,
        second_button: RefCell<Option<Retained<NSButton>>>,
        angle_button: RefCell<Option<Retained<NSButton>>>,
        scientific_buttons: RefCell<Vec<Retained<NSButton>>>,
        keypad_buttons: RefCell<Vec<Retained<NSButton>>>,
        capsule_buttons: RefCell<Vec<Retained<NSButton>>>,
        separators: RefCell<Vec<Retained<NSBox>>>,
    }

    define_class!(
        // SAFETY:
        // - `NSObject` non impone requisiti di sottoclasse non rispettati.
        // - `RpnController` non implementa `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnController"]
        #[ivars = ControllerIvars]
        struct RpnController;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnController {}

        // SAFETY: `NSApplicationDelegate` non ha requisiti di sicurezza particolari.
        unsafe impl NSApplicationDelegate for RpnController {
            #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
            fn application_should_terminate_after_last_window_closed(
                &self,
                _sender: &NSApplication,
            ) -> bool {
                true
            }
        }

        impl RpnController {
            /// Action per tutti i pulsanti operativi (tastierino, capsule, scientifici).
            #[unsafe(method(pressed:))]
            fn pressed(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                self.handle_action(&title);
            }

            /// Action per commutare la vista scientifica / standard.
            #[unsafe(method(toggleScientific:))]
            fn toggle_scientific_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_scientific();
            }

            /// Action per commutare la seconda funzione (2º).
            #[unsafe(method(toggleSecondFunction:))]
            fn toggle_second_function_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_second_function();
            }

            /// Action per commutare gradi e radianti (Deg / Rad).
            #[unsafe(method(toggleAngleMode:))]
            fn toggle_angle_mode_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_angle_mode();
            }
        }
    );

    /// Insieme dei riferimenti alle viste gestite per il ridimensionamento dinamico.
    struct AttachedViews {
        window: Retained<NSWindow>,
        toggle_button: Retained<NSButton>,
        second_button: Retained<NSButton>,
        angle_button: Retained<NSButton>,
        scientific_buttons: Vec<Retained<NSButton>>,
        keypad_buttons: Vec<Retained<NSButton>>,
        capsule_buttons: Vec<Retained<NSButton>>,
        separators: Vec<Retained<NSBox>>,
    }

    impl RpnController {
        /// Alloca e inizializza una nuova istanza di `RpnController`.
        fn new(
            display_x: Retained<NSTextField>,
            display_y: Retained<NSTextField>,
            display_z: Retained<NSTextField>,
            display_t: Retained<NSTextField>,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let mut engine = Engine::new();
            // All'apertura la UI imposta Deg (parità con la Calcolatrice di macOS)
            engine.set_angle_mode(AngleMode::Deg);

            let ivars = ControllerIvars {
                engine: RefCell::new(engine),
                buffer: RefCell::new(String::new()),
                pending: RefCell::new(PendingState::None),
                view_mode: RefCell::new(ViewMode::Standard),
                second_function: RefCell::new(false),
                display_x,
                display_y,
                display_z,
                display_t,
                window: RefCell::new(None),
                toggle_button: RefCell::new(None),
                second_button: RefCell::new(None),
                angle_button: RefCell::new(None),
                scientific_buttons: RefCell::new(Vec::new()),
                keypad_buttons: RefCell::new(Vec::new()),
                capsule_buttons: RefCell::new(Vec::new()),
                separators: RefCell::new(Vec::new()),
            };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: La chiamata a `init` di `NSObject` è corretta e sicura.
            unsafe { msg_send![super(this), init] }
        }

        /// Collega i riferimenti alle viste gestite per il ridimensionamento dinamico.
        fn attach_views(&self, views: AttachedViews) {
            *self.ivars().window.borrow_mut() = Some(views.window);
            *self.ivars().toggle_button.borrow_mut() = Some(views.toggle_button);
            *self.ivars().second_button.borrow_mut() = Some(views.second_button);
            *self.ivars().angle_button.borrow_mut() = Some(views.angle_button);
            *self.ivars().scientific_buttons.borrow_mut() = views.scientific_buttons;
            *self.ivars().keypad_buttons.borrow_mut() = views.keypad_buttons;
            *self.ivars().capsule_buttons.borrow_mut() = views.capsule_buttons;
            *self.ivars().separators.borrow_mut() = views.separators;
        }

        /// Commuta tra vista standard e scientifica, ridimensionando la finestra e
        /// conservando l'angolo in alto a sinistra.
        fn toggle_scientific(&self) {
            let new_mode = self.ivars().view_mode.borrow().toggle();
            *self.ivars().view_mode.borrow_mut() = new_mode;
            let is_sci = new_mode.is_scientific();

            // 1. Finestra: ridimensiona e conserva l'angolo in alto a sinistra
            if let Some(ref window) = *self.ivars().window.borrow() {
                let target_width = new_mode.window_width();
                let old_frame = window.frame();
                let top_left = NSPoint::new(
                    old_frame.origin.x,
                    old_frame.origin.y + old_frame.size.height,
                );
                window.setContentSize(NSSize::new(target_width, WINDOW_HEIGHT));
                window.setFrameTopLeftPoint(top_left);
            }

            // 2. Mostra/nascondi i 12 tasti scientifici e il tasto 2º
            for btn in self.ivars().scientific_buttons.borrow().iter() {
                btn.setHidden(!is_sci);
            }
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                btn.setHidden(!is_sci);
            }

            // 3. Sposta i 20 tasti del tastierino
            let keypad_cols = if is_sci {
                [
                    KEYPAD_COLS_SCIENTIFIC[2],
                    KEYPAD_COLS_SCIENTIFIC[3],
                    KEYPAD_COLS_SCIENTIFIC[4],
                    KEYPAD_COLS_SCIENTIFIC[5],
                ]
            } else {
                KEYPAD_COLS_STANDARD
            };
            let keypad_btns = self.ivars().keypad_buttons.borrow();
            for (idx, btn) in keypad_btns.iter().enumerate() {
                let col = idx % 4;
                let row = idx / 4;
                let y = 16.0 + row as f64 * 84.0;
                let x = keypad_cols[col];
                btn.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(76.0, 76.0)));
            }

            // 4. Sposta le 7 capsule
            let capsule_x_start = if is_sci { 184.0 } else { 16.0 };
            let capsule_btns = self.ivars().capsule_buttons.borrow();
            for (idx, btn) in capsule_btns.iter().enumerate() {
                let x = capsule_x_start + idx as f64 * (CAPSULE_WIDTH + 8.0);
                btn.setFrame(NSRect::new(
                    NSPoint::new(x, 524.0),
                    NSSize::new(CAPSULE_WIDTH, CAPSULE_HEIGHT),
                ));
            }

            // 5. Sposta il pulsante di commutazione (sci)
            let toggle_x = if is_sci {
                WINDOW_WIDTH_SCIENTIFIC - 16.0 - TOGGLE_SIZE
            } else {
                WINDOW_WIDTH_STANDARD - 16.0 - TOGGLE_SIZE
            };
            if let Some(ref toggle_btn) = *self.ivars().toggle_button.borrow() {
                toggle_btn.setFrame(NSRect::new(
                    NSPoint::new(toggle_x, TOGGLE_Y),
                    NSSize::new(TOGGLE_SIZE, TOGGLE_SIZE),
                ));
            }

            // 6. Ridimensiona display e separatori
            let display_width = if is_sci {
                WINDOW_WIDTH_SCIENTIFIC - 32.0
            } else {
                WINDOW_WIDTH_STANDARD - 32.0
            };
            self.ivars().display_x.setFrame(NSRect::new(
                NSPoint::new(16.0, 564.0),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_y.setFrame(NSRect::new(
                NSPoint::new(16.0, 595.0),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_z.setFrame(NSRect::new(
                NSPoint::new(16.0, 626.0),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_t.setFrame(NSRect::new(
                NSPoint::new(16.0, 657.0),
                NSSize::new(display_width, 31.0),
            ));

            for (idx, sep) in self.ivars().separators.borrow().iter().enumerate() {
                let y = [595.0, 626.0, 657.0][idx];
                sep.setFrame(NSRect::new(
                    NSPoint::new(16.0, y),
                    NSSize::new(display_width, 1.0),
                ));
            }
        }

        /// Commuta lo stato del tasto 2º e inverte titoli e tooltip dei 12 tasti scientifici.
        fn toggle_second_function(&self) {
            let new_state = !*self.ivars().second_function.borrow();
            *self.ivars().second_function.borrow_mut() = new_state;

            // Evidenzia il tasto 2º quando attivo
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                let orange = NSColor::systemOrangeColor();
                let tint = if new_state { Some(&*orange) } else { None };
                btn.setContentTintColor(tint);
            }

            // Aggiorna titolo, tooltip e font dei 12 tasti scientifici
            let specs = scientific_button_specs_level(new_state);
            let sci_btns = self.ivars().scientific_buttons.borrow();
            for (idx, btn) in sci_btns.iter().enumerate() {
                if idx < specs.len() {
                    let spec = &specs[idx];
                    btn.setTitle(&NSString::from_str(spec.title));
                    btn.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                    let font = NSFont::systemFontOfSize(spec.font_size);
                    btn.setFont(Some(&font));
                }
            }
        }

        /// Commuta tra gradi (Deg) e radianti (Rad) nel motore e aggiorna l'etichetta del tasto.
        fn toggle_angle_mode(&self) {
            let next_mode = {
                let mut engine = self.ivars().engine.borrow_mut();
                let current = engine.angle_mode();
                let next = match current {
                    AngleMode::Rad => AngleMode::Deg,
                    AngleMode::Deg => AngleMode::Rad,
                };
                engine.set_angle_mode(next);
                next
            };
            self.update_angle_button_display(next_mode);
        }

        /// Aggiorna titolo e tooltip del tasto del commutatore gradi/radianti.
        fn update_angle_button_display(&self, mode: AngleMode) {
            let is_deg = mode == AngleMode::Deg;
            let spec = angle_button_spec(is_deg);
            if let Some(ref btn) = *self.ivars().angle_button.borrow() {
                btn.setTitle(&NSString::from_str(spec.title));
                btn.setToolTip(Some(&NSString::from_str(spec.tooltip)));
            }
        }

        /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra).
        fn update_display_with(&self, engine: &Engine, buffer: &str, pending: PendingState) {
            self.update_angle_button_display(engine.angle_mode());

            let stack = engine.stack();
            let len = stack.len();

            let (text_x, text_y, text_z, text_t) = match pending {
                PendingState::Store => {
                    let x = "STO _".to_string();
                    let y = if len >= 1 {
                        stack[len - 1].to_string()
                    } else {
                        String::new()
                    };
                    let z = if len >= 2 {
                        stack[len - 2].to_string()
                    } else {
                        String::new()
                    };
                    let t = if len >= 3 {
                        stack[len - 3].to_string()
                    } else {
                        String::new()
                    };
                    (x, y, z, t)
                }
                PendingState::Recall => {
                    let x = "RCL _".to_string();
                    let y = if len >= 1 {
                        stack[len - 1].to_string()
                    } else {
                        String::new()
                    };
                    let z = if len >= 2 {
                        stack[len - 2].to_string()
                    } else {
                        String::new()
                    };
                    let t = if len >= 3 {
                        stack[len - 3].to_string()
                    } else {
                        String::new()
                    };
                    (x, y, z, t)
                }
                PendingState::None => {
                    if !buffer.is_empty() {
                        let x = buffer.to_string();
                        let y = if len >= 1 {
                            stack[len - 1].to_string()
                        } else {
                            String::new()
                        };
                        let z = if len >= 2 {
                            stack[len - 2].to_string()
                        } else {
                            String::new()
                        };
                        let t = if len >= 3 {
                            stack[len - 3].to_string()
                        } else {
                            String::new()
                        };
                        (x, y, z, t)
                    } else {
                        let x = if len >= 1 {
                            stack[len - 1].to_string()
                        } else {
                            String::new()
                        };
                        let y = if len >= 2 {
                            stack[len - 2].to_string()
                        } else {
                            String::new()
                        };
                        let z = if len >= 3 {
                            stack[len - 3].to_string()
                        } else {
                            String::new()
                        };
                        let t = if len >= 4 {
                            stack[len - 4].to_string()
                        } else {
                            String::new()
                        };
                        (x, y, z, t)
                    }
                }
            };

            self.ivars()
                .display_x
                .setStringValue(&NSString::from_str(&text_x));
            self.ivars()
                .display_y
                .setStringValue(&NSString::from_str(&text_y));
            self.ivars()
                .display_z
                .setStringValue(&NSString::from_str(&text_z));
            self.ivars()
                .display_t
                .setStringValue(&NSString::from_str(&text_t));
        }

        /// Testo attualmente mostrato sul display nella riga X (per l'azione di copia negli appunti).
        fn current_display_text(&self) -> String {
            let pending = *self.ivars().pending.borrow();
            match pending {
                PendingState::Store => "STO _".to_string(),
                PendingState::Recall => "RCL _".to_string(),
                PendingState::None => {
                    let buffer = self.ivars().buffer.borrow();
                    if !buffer.is_empty() {
                        buffer.clone()
                    } else if let Some(top) = self.ivars().engine.borrow().top() {
                        top.to_string()
                    } else {
                        String::new()
                    }
                }
            }
        }

        /// Gestione centralizzata dell'input (condivisa tra tastierino a video e tastiera fisica).
        fn handle_action(&self, action: &str) {
            let mut pending = self.ivars().pending.borrow_mut();
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();

            // 1. Se siamo in attesa (STO o RCL), il tasto successivo viene gestito dalla macchina a stati.
            if let Some((outcome, next_state)) = pending.handle_key(action) {
                *pending = next_state;
                match outcome {
                    PendingOutcome::Execute(cmd) => {
                        if let Err(err) = engine.apply_command(cmd) {
                            eprintln!("rpn: {err}");
                        }
                    }
                    PendingOutcome::CancelAndClear => {
                        engine.clear();
                        buffer.clear();
                    }
                    PendingOutcome::CancelAndIgnore => {
                        // Qualsiasi altro tasto durante l'attesa annulla l'attesa e viene ignorato.
                    }
                }
                self.update_display_with(&engine, &buffer, *pending);
                return;
            }

            // 2. Azioni standard a riposo (nessuna attesa)
            match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "," | "." => {
                    buffer.push_str(action);
                }
                "enter" | "Enter" => {
                    if !buffer.is_empty() {
                        let normalized = buffer.replace(',', ".");
                        if let Err(err) = engine.eval_line(&normalized) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                }
                "C" => {
                    engine.clear();
                    buffer.clear();
                }
                "⌫" | "Backspace" => {
                    buffer.pop();
                }
                "STO" => {
                    if !buffer.is_empty() {
                        let normalized = buffer.replace(',', ".");
                        if let Err(err) = engine.eval_line(&normalized) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                    *pending = PendingState::Store;
                }
                "RCL" => {
                    if !buffer.is_empty() {
                        let normalized = buffer.replace(',', ".");
                        if let Err(err) = engine.eval_line(&normalized) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                    *pending = PendingState::Recall;
                }
                "2º" => {
                    self.toggle_second_function();
                }
                "deg_rad_toggle" | "Deg" | "Rad" => {
                    self.toggle_angle_mode();
                }
                _ => {
                    if let Some(op) = action_to_op(action) {
                        let mut can_apply_op = true;
                        if !buffer.is_empty() {
                            let normalized = buffer.replace(',', ".");
                            if let Err(err) = engine.eval_line(&normalized) {
                                eprintln!("rpn: {err}");
                                can_apply_op = false;
                            }
                            buffer.clear();
                        }
                        if can_apply_op && let Err(err) = engine.apply(op) {
                            eprintln!("rpn: {err}");
                        }
                    } else {
                        eprintln!("rpn: tasto non riconosciuto: '{action}'");
                    }
                }
            }

            self.update_display_with(&engine, &buffer, *pending);
        }

        /// Chiamata quando un tasto premuto non è mappato; se in attesa (STO/RCL), annulla l'attesa.
        fn handle_unmapped_key(&self) {
            let mut pending = self.ivars().pending.borrow_mut();
            if *pending != PendingState::None {
                *pending = PendingState::None;
                let engine = self.ivars().engine.borrow();
                let buffer = self.ivars().buffer.borrow();
                self.update_display_with(&engine, &buffer, *pending);
            }
        }

        /// Gestione incolla: passa la stringa al motore con `eval_line`.
        /// Se il motore la rifiuta, stampa su stderr e non cambia niente.
        fn paste_line(&self, text: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut pending = self.ivars().pending.borrow_mut();
            *pending = PendingState::None;
            if let Err(err) = engine.eval_line(text) {
                eprintln!("rpn: {err}");
                return;
            }
            let mut buffer = self.ivars().buffer.borrow_mut();
            buffer.clear();
            self.update_display_with(&engine, &buffer, *pending);
        }

        /// Annulla l'ultima operazione effettuata nel motore.
        /// Se la storia è vuota, scrive "niente da annullare" su stderr.
        fn undo(&self) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            let mut pending = self.ivars().pending.borrow_mut();
            *pending = PendingState::None;
            buffer.clear();
            if !engine.undo() {
                eprintln!("niente da annullare");
            }
            self.update_display_with(&engine, &buffer, *pending);
        }
    }

    /// Mappa le scorciatoie con il modificatore `⌥` (Option + lettera o cifra).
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

    /// Mappa l'input da tastiera (NSEvent::charactersIgnoringModifiers) nell'azione corrispondente.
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

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnKeyView`.
    struct KeyIvars {
        controller: Retained<RpnController>,
    }

    define_class!(
        // SAFETY:
        // - `NSView` non impone requisiti di sottoclasse non rispettati.
        // - `RpnKeyView` non implementa `Drop`.
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnKeyView"]
        #[ivars = KeyIvars]
        struct RpnKeyView;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnKeyView {}

        impl RpnKeyView {
            #[unsafe(method(acceptsFirstResponder))]
            fn accepts_first_responder(&self) -> bool {
                true
            }

            #[unsafe(method(keyDown:))]
            fn key_down(&self, event: &NSEvent) {
                let flags = event.modifierFlags();

                // ⌘K commuta il tastierino scientifico se non intercettato prima dal menu
                if flags.contains(NSEventModifierFlags::Command) {
                    if event
                        .charactersIgnoringModifiers()
                        .is_some_and(|chars| chars.to_string().eq_ignore_ascii_case("k"))
                    {
                        self.ivars().controller.toggle_scientific();
                        return;
                    }
                    // Le altre scorciatoie Command (⌘Z, ⌘C, ⌘V) passano dal menu AppKit.
                    return;
                }

                if flags.contains(NSEventModifierFlags::Control) {
                    return;
                }

                // Scorciatoie con Option (scientifico e registri): charactersIgnoringModifiers ignora Option
                if flags.contains(NSEventModifierFlags::Option) {
                    if let Some(chars) = event.charactersIgnoringModifiers() {
                        let s = chars.to_string();
                        if let Some(action) = option_key_to_action(&s) {
                            self.ivars().controller.handle_action(action);
                        } else {
                            // Se in attesa (STO/RCL), qualsiasi tasto non mappato annulla l'attesa
                            self.ivars().controller.handle_unmapped_key();
                        }
                    }
                    return;
                }

                // Tasti piani e con Shift
                if let Some(chars) = event.charactersIgnoringModifiers() {
                    let s = chars.to_string();
                    if let Some(action) = key_to_action(&s) {
                        self.ivars().controller.handle_action(action);
                    } else {
                        // Se in attesa (STO/RCL), qualsiasi tasto non mappato annulla l'attesa
                        self.ivars().controller.handle_unmapped_key();
                    }
                }
            }

            #[unsafe(method(copy:))]
            fn copy_action(&self, _sender: Option<&AnyObject>) {
                let text = self.ivars().controller.current_display_text();
                let pboard = NSPasteboard::generalPasteboard();
                pboard.clearContents();
                let ns_text = NSString::from_str(&text);
                pboard.setString_forType(&ns_text, unsafe { NSPasteboardTypeString });
            }

            #[unsafe(method(undo:))]
            fn undo_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.undo();
            }

            #[unsafe(method(paste:))]
            fn paste_action(&self, _sender: Option<&AnyObject>) {
                let pboard = NSPasteboard::generalPasteboard();
                if let Some(ns_str) = pboard.stringForType(unsafe { NSPasteboardTypeString }) {
                    let text = ns_str.to_string();
                    self.ivars().controller.paste_line(&text);
                }
            }

            #[unsafe(method(toggleScientific:))]
            fn toggle_scientific_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_scientific();
            }

            #[unsafe(method(toggleSecondFunction:))]
            fn toggle_second_function_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_second_function();
            }

            #[unsafe(method(toggleAngleMode:))]
            fn toggle_angle_mode_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_angle_mode();
            }
        }
    );

    impl RpnKeyView {
        /// Alloca e inizializza una nuova istanza di `RpnKeyView`.
        fn new(
            frame: NSRect,
            controller: Retained<RpnController>,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let ivars = KeyIvars { controller };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: Inizializza `NSView` con il frame specificato.
            unsafe { msg_send![super(this), initWithFrame: frame] }
        }
    }

    /// Crea un campo `NSTextField` non editabile per una singola riga del display.
    fn create_display_row(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::textColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!(""));
        field
    }

    /// Punto di ingresso nativo per macOS.
    pub fn main() {
        let Some(mtm) = MainThreadMarker::new() else {
            eprintln!("rpn-app: errore: non in esecuzione sul main thread");
            std::process::exit(1);
        };

        // Applicazione e politica di attivazione regolare per comparsa in primo piano da terminale.
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

        // Barra dei menu completa con menu RPN, Modifica, Vista e Finestra.
        let main_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("MainMenu"));

        // 1. Menu RPN
        let app_menu_item = NSMenuItem::new(mtm);
        let app_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("RPN"));

        let about_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Informazioni su RPN"),
                Some(sel!(orderFrontStandardAboutPanel:)),
                ns_string!(""),
            )
        };
        unsafe { about_item.setTarget(Some(&app)) };
        app_menu.addItem(&about_item);

        app_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let hide_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Nascondi RPN"),
                Some(sel!(hide:)),
                ns_string!("h"),
            )
        };
        unsafe { hide_item.setTarget(Some(&app)) };
        app_menu.addItem(&hide_item);

        let quit_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Esci RPN"),
                Some(sel!(terminate:)),
                ns_string!("q"),
            )
        };
        unsafe { quit_item.setTarget(Some(&app)) };
        app_menu.addItem(&quit_item);

        app_menu_item.setSubmenu(Some(&app_menu));
        main_menu.addItem(&app_menu_item);

        // 2. Menu Modifica (Annulla, Copia e Incolla delegati alla responder chain per attivarsi con RpnKeyView)
        let edit_menu_item = NSMenuItem::new(mtm);
        let edit_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Modifica"));

        let undo_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Annulla"),
                Some(sel!(undo:)),
                ns_string!("z"),
            )
        };
        undo_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&undo_item);

        edit_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let copy_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Copia"),
                Some(sel!(copy:)),
                ns_string!("c"),
            )
        };
        copy_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&copy_item);

        let paste_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Incolla"),
                Some(sel!(paste:)),
                ns_string!("v"),
            )
        };
        paste_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&paste_item);

        edit_menu_item.setSubmenu(Some(&edit_menu));
        main_menu.addItem(&edit_menu_item);

        // 3. Menu Vista (Tastierino scientifico — ⌘K)
        let view_menu_item = NSMenuItem::new(mtm);
        let view_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Vista"));

        let sci_menu_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Tastierino scientifico"),
                Some(sel!(toggleScientific:)),
                ns_string!("k"),
            )
        };
        sci_menu_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        view_menu.addItem(&sci_menu_item);

        view_menu_item.setSubmenu(Some(&view_menu));
        main_menu.addItem(&view_menu_item);

        // 4. Menu Finestra (Riduci e Zoom)
        let window_menu_item = NSMenuItem::new(mtm);
        let window_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Finestra"));

        let miniaturize_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Riduci"),
                Some(sel!(performMiniaturize:)),
                ns_string!("m"),
            )
        };
        miniaturize_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        window_menu.addItem(&miniaturize_item);

        let zoom_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Zoom"),
                Some(sel!(performZoom:)),
                ns_string!(""),
            )
        };
        window_menu.addItem(&zoom_item);

        window_menu_item.setSubmenu(Some(&window_menu));
        main_menu.addItem(&window_menu_item);

        app.setMainMenu(Some(&main_menu));
        app.setWindowsMenu(Some(&window_menu));

        // Finestra principale con contentView 360x744, centrata, stile Titled | Closable | Miniaturizable.
        let window_rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(WINDOW_WIDTH_STANDARD, WINDOW_HEIGHT),
        );
        let window_style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable;

        // SAFETY: Creiamo la finestra specificando le opzioni corrette di backing store e stile.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                window_rect,
                window_style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: Evita il rilascio automatico quando la finestra viene chiusa fuori da un window controller.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("RPN"));
        // Colore semantico di sistema per lo sfondo della finestra.
        window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));

        let Some(content_view) = window.contentView() else {
            eprintln!("rpn-app: errore: contentView mancante");
            std::process::exit(1);
        };

        // Display: da y = 564 a y = 688, 4 righe alte 31, allineate a destra, margine interno 16,
        // font monospaziato di sistema a 22 punti.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

        let display_x = create_display_row(
            NSRect::new(NSPoint::new(16.0, 564.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );
        let display_y = create_display_row(
            NSRect::new(NSPoint::new(16.0, 595.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );
        let display_z = create_display_row(
            NSRect::new(NSPoint::new(16.0, 626.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );
        let display_t = create_display_row(
            NSRect::new(NSPoint::new(16.0, 657.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );

        // Controller con ivars dello stato e riferimenti alle 4 righe del display.
        let controller = RpnController::new(
            display_x.clone(),
            display_y.clone(),
            display_z.clone(),
            display_t.clone(),
            mtm,
        );
        app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

        // Vista per la gestione dei tasti e degli appunti: aggiunta come prima vista (la più in fondo),
        // con autoresizingMask per seguire automaticamente i bounds della contentView quando ridimensionata.
        let key_view = RpnKeyView::new(content_view.bounds(), controller.clone(), mtm);
        key_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content_view.addSubview(&key_view);

        // Aggiunta delle righe del display
        content_view.addSubview(&display_x);
        content_view.addSubview(&display_y);
        content_view.addSubview(&display_z);
        content_view.addSubview(&display_t);

        // Tre separatori orizzontali sottili fra le quattro righe (NSBox con NSBoxType::Separator)
        let mut separators = Vec::with_capacity(3);
        for &sep_y in &[595.0, 626.0, 657.0] {
            let sep = NSBox::initWithFrame(
                NSBox::alloc(mtm),
                NSRect::new(NSPoint::new(16.0, sep_y), NSSize::new(328.0, 1.0)),
            );
            sep.setBoxType(NSBoxType::Separator);
            content_view.addSubview(&sep);
            separators.push(sep);
        }

        // Commutatore gradi/radianti (nel display, angolo in basso a sinistra)
        let angle_spec = angle_button_spec(true);
        let angle_btn_title = NSString::from_str(angle_spec.title);
        let angle_button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &angle_btn_title,
                Some(&controller),
                Some(sel!(toggleAngleMode:)),
                mtm,
            )
        };
        angle_button.setFrame(NSRect::new(
            NSPoint::new(angle_spec.x, angle_spec.y),
            NSSize::new(angle_spec.width, angle_spec.height),
        ));
        angle_button.setBezelStyle(NSBezelStyle::FlexiblePush);
        let angle_btn_font = NSFont::systemFontOfSize(angle_spec.font_size);
        angle_button.setFont(Some(&angle_btn_font));
        angle_button.setToolTip(Some(&NSString::from_str(angle_spec.tooltip)));
        content_view.addSubview(&angle_button);

        let orange_color = NSColor::systemOrangeColor();
        let mut keypad_buttons = Vec::with_capacity(20);
        let mut capsule_buttons = Vec::with_capacity(7);
        let mut scientific_buttons = Vec::with_capacity(12);
        let mut toggle_button_opt = None;
        let mut second_button_opt = None;

        for (idx, spec) in all_button_specs().iter().enumerate() {
            let btn_title = NSString::from_str(spec.title);
            if idx < 20 {
                // Keypad (20 tasti)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressed:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                if spec.is_orange {
                    button.setContentTintColor(Some(&orange_color));
                }
                content_view.addSubview(&button);
                keypad_buttons.push(button);
            } else if idx < 27 {
                // Capsule (7 tasti)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressed:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                content_view.addSubview(&button);
                capsule_buttons.push(button);
            } else if idx < 39 {
                // Scientifici (12 tasti)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(pressed:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                scientific_buttons.push(button);
            } else if idx == 39 {
                // Commutatore vista (sci, 1 tasto)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(toggleScientific:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                content_view.addSubview(&button);
                toggle_button_opt = Some(button);
            } else {
                // Tasto seconda funzione (2º, 1 tasto)
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &btn_title,
                        Some(&controller),
                        Some(sel!(toggleSecondFunction:)),
                        mtm,
                    )
                };
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, spec.y),
                    NSSize::new(spec.width, spec.height),
                ));
                button.setBezelStyle(NSBezelStyle::FlexiblePush);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                second_button_opt = Some(button);
            }
        }

        let Some(toggle_button) = toggle_button_opt else {
            eprintln!("rpn-app: errore: commutatore mancante");
            std::process::exit(1);
        };
        let Some(second_button) = second_button_opt else {
            eprintln!("rpn-app: errore: tasto 2º mancante");
            std::process::exit(1);
        };

        // Collega i widget al controller per supportare il ridimensionamento
        controller.attach_views(AttachedViews {
            window: window.clone(),
            toggle_button,
            second_button,
            angle_button,
            scientific_buttons,
            keypad_buttons,
            capsule_buttons,
            separators,
        });

        // Rende `key_view` primo responder prima dell'attivazione per gestire subito la tastiera.
        let key_responder: &NSResponder = &key_view;
        window.makeFirstResponder(Some(key_responder));

        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        app.run();
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::macos::*;
    use rpn_core::{Command, Op};
    use std::collections::HashSet;

    #[test]
    fn test_all_41_buttons_present() {
        let buttons = all_button_specs();
        assert_eq!(
            buttons.len(),
            41,
            "Ci devono essere esattamente 41 pulsanti (20 tastierino + 7 capsule + 12 scientifici + 1 commutatore sci + 1 tasto 2º)"
        );

        // Verifica che ogni pulsante abbia titolo, tooltip con em-dash e scorciatoia
        for btn in &buttons {
            assert!(!btn.title.is_empty(), "Titolo non vuoto");
            assert!(
                !btn.tooltip.is_empty(),
                "Tooltip non vuoto per {}",
                btn.title
            );
            assert!(
                btn.tooltip.contains(" — "),
                "Tooltip deve contenere em-dash nel formato 'descrizione — scorciatoia': {}",
                btn.tooltip
            );
            assert!(
                !btn.shortcut.is_empty(),
                "Scorciatoia non vuota per {}",
                btn.title
            );
        }
    }

    #[test]
    fn test_scientific_two_levels_and_no_shortcut_collisions() {
        let l1 = scientific_button_specs_level(false);
        let l2 = scientific_button_specs_level(true);

        assert_eq!(l1.len(), 12, "Livello 1 deve avere esattamente 12 tasti");
        assert_eq!(l2.len(), 12, "Livello 2 deve avere esattamente 12 tasti");

        let mut shortcuts_l1 = HashSet::new();
        let mut shortcuts_l2 = HashSet::new();

        for i in 0..12 {
            let b1 = &l1[i];
            let b2 = &l2[i];

            // Posizioni fisiche identiche tra i due livelli
            assert_eq!(
                (b1.x, b1.y, b1.width, b1.height),
                (b2.x, b2.y, b2.width, b2.height),
                "La posizione fisica del tasto {} deve coincidere tra i due livelli",
                i + 1
            );

            // Titoli diversi
            assert_ne!(
                b1.title,
                b2.title,
                "Il titolo del tasto {} deve cambiare tra i livelli",
                i + 1
            );

            // Entrambi mappano su operazioni RPN valide
            assert!(
                action_to_op(b1.title).is_some(),
                "Livello 1 '{}' deve mappare su un'operazione valida",
                b1.title
            );
            assert!(
                action_to_op(b2.title).is_some(),
                "Livello 2 '{}' deve mappare su un'operazione valida",
                b2.title
            );

            // Tooltip nel formato richiesto
            assert!(b1.tooltip.contains(" — "));
            assert!(b2.tooltip.contains(" — "));

            // Scorciatoie
            assert!(
                shortcuts_l1.insert(b1.shortcut),
                "Scorciatoia duplicata in livello 1: {}",
                b1.shortcut
            );
            assert!(
                shortcuts_l2.insert(b2.shortcut),
                "Scorciatoia duplicata in livello 2: {}",
                b2.shortcut
            );
        }

        // Verifica che le scorciatoie del livello 2 non collidano con quelle del livello 1
        let intersection: Vec<_> = shortcuts_l1.intersection(&shortcuts_l2).copied().collect();
        assert!(
            intersection.is_empty(),
            "Le scorciatoie del livello 2 non devono collidere con quelle del livello 1: {:?}",
            intersection
        );

        // Verifica unicità globale di tutte le scorciatoie Option registrate nell'app
        let all_option_keys = [
            // Livello 1 (12)
            "u", "3", "w", "d", "n", "q", "b", "l", "g", "s", "c", "t", // Livello 2 (12)
            "i", "x", "y", "p", "e", "f", "h", "o", "z", "j", "k", "v", // Registri (2)
            "m", "r", // Tasto 2º (1)
            "2", // Tasto Angolo (1)
            "a",
        ];
        let mut seen = HashSet::new();
        for key in all_option_keys {
            assert!(seen.insert(key), "Scorciatoia Option duplicata: {key}");
            assert!(
                option_key_to_action(key).is_some(),
                "Tasto Option '{key}' non mappato"
            );
        }
        assert_eq!(
            seen.len(),
            28,
            "Devono esserci esattamente 28 scorciatoie Option distinte"
        );
    }

    #[test]
    fn test_angle_button_exists_and_tooltip() {
        let deg_spec = angle_button_spec(true);
        assert_eq!(deg_spec.title, "Deg");
        assert!(deg_spec.tooltip.contains("unità degli angoli: gradi — ⌥A"));
        assert_eq!(deg_spec.shortcut, "⌥A");
        assert_eq!(deg_spec.x, 20.0);
        assert_eq!(deg_spec.y, 568.0);
        assert_eq!(deg_spec.width, 44.0);
        assert_eq!(deg_spec.height, 24.0);

        let rad_spec = angle_button_spec(false);
        assert_eq!(rad_spec.title, "Rad");
        assert!(
            rad_spec
                .tooltip
                .contains("unità degli angoli: radianti — ⌥A")
        );
        assert_eq!(rad_spec.shortcut, "⌥A");
        assert_eq!(rad_spec.x, 20.0);
        assert_eq!(rad_spec.y, 568.0);
        assert_eq!(rad_spec.width, 44.0);
        assert_eq!(rad_spec.height, 24.0);
    }

    #[test]
    fn test_action_to_op_mappings() {
        assert_eq!(action_to_op("+"), Some(Op::Add));
        assert_eq!(action_to_op("-"), Some(Op::Sub));
        assert_eq!(action_to_op("−"), Some(Op::Sub));
        assert_eq!(action_to_op("*"), Some(Op::Mul));
        assert_eq!(action_to_op("×"), Some(Op::Mul));
        assert_eq!(action_to_op("/"), Some(Op::Div));
        assert_eq!(action_to_op("÷"), Some(Op::Div));
        assert_eq!(action_to_op("%"), Some(Op::Percent));
        assert_eq!(action_to_op("+/−"), Some(Op::Neg));
        assert_eq!(action_to_op("neg"), Some(Op::Neg));
        assert_eq!(action_to_op("x↔y"), Some(Op::Swap));
        assert_eq!(action_to_op("swap"), Some(Op::Swap));
        assert_eq!(action_to_op("dup"), Some(Op::Dup));
        assert_eq!(action_to_op("drop"), Some(Op::Drop));
        assert_eq!(action_to_op("R↓"), Some(Op::RollDown));
        assert_eq!(action_to_op("rd"), Some(Op::RollDown));
        assert_eq!(action_to_op("R↑"), Some(Op::RollUp));
        assert_eq!(action_to_op("ru"), Some(Op::RollUp));

        // 12 funzioni scientifiche Livello 1
        assert_eq!(action_to_op("x²"), Some(Op::Square));
        assert_eq!(action_to_op("sq"), Some(Op::Square));
        assert_eq!(action_to_op("x³"), Some(Op::Cube));
        assert_eq!(action_to_op("cube"), Some(Op::Cube));
        assert_eq!(action_to_op("xʸ"), Some(Op::Pow));
        assert_eq!(action_to_op("pow"), Some(Op::Pow));
        assert_eq!(action_to_op("10ˣ"), Some(Op::Exp10));
        assert_eq!(action_to_op("exp10"), Some(Op::Exp10));
        assert_eq!(action_to_op("EE"), Some(Op::Ee));
        assert_eq!(action_to_op("ee"), Some(Op::Ee));
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("∛"), Some(Op::Cbrt));
        assert_eq!(action_to_op("cbrt"), Some(Op::Cbrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("ʸ√x"), Some(Op::NthRoot));
        assert_eq!(action_to_op("yroot"), Some(Op::NthRoot));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
        assert_eq!(action_to_op("x!"), Some(Op::Factorial));
        assert_eq!(action_to_op("fact"), Some(Op::Factorial));
        assert_eq!(action_to_op("!"), Some(Op::Factorial));
        assert_eq!(action_to_op("sinh"), Some(Op::Sinh));
        assert_eq!(action_to_op("cosh"), Some(Op::Cosh));
        assert_eq!(action_to_op("tanh"), Some(Op::Tanh));
        assert_eq!(action_to_op("sin⁻¹"), Some(Op::Asin));
        assert_eq!(action_to_op("asin"), Some(Op::Asin));
        assert_eq!(action_to_op("cos⁻¹"), Some(Op::Acos));
        assert_eq!(action_to_op("acos"), Some(Op::Acos));
        assert_eq!(action_to_op("tan⁻¹"), Some(Op::Atan));
        assert_eq!(action_to_op("atan"), Some(Op::Atan));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("enter"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("STO"), None);
        assert_eq!(action_to_op("RCL"), None);
        assert_eq!(action_to_op("2º"), None);
        assert_eq!(action_to_op("deg_rad_toggle"), None);
    }

    #[test]
    fn test_orange_operators() {
        let buttons = all_button_specs();
        let orange_titles: Vec<&str> = buttons
            .iter()
            .filter(|b| b.is_orange)
            .map(|b| b.title)
            .collect();

        assert_eq!(
            orange_titles,
            vec!["enter", "+", "−", "×", "÷"],
            "Esattamente i 5 operatori a destra devono essere arancioni"
        );
    }

    #[test]
    fn test_keypad_and_stack_geometry() {
        // Finestra standard e scientifica
        assert_eq!(WINDOW_WIDTH_STANDARD, 360.0);
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC, 528.0);
        assert_eq!(WINDOW_HEIGHT, 744.0);

        // Colonne tastierino
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 100.0, 184.0, 268.0]);
        assert_eq!(
            KEYPAD_COLS_SCIENTIFIC,
            [16.0, 100.0, 184.0, 268.0, 352.0, 436.0]
        );

        // Dimensioni tastierino
        let keypad = keypad_button_specs(false);
        assert_eq!(keypad.len(), 20);
        for btn in &keypad {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert!(btn.y >= 16.0 && btn.y <= 352.0);
        }

        // Specifiche e geometria capsule (salite a y = 524.0)
        assert_eq!(CAPSULE_WIDTH, 40.0);
        assert_eq!(CAPSULE_HEIGHT, 28.0);
        assert_eq!(CAPSULE_FONT_SIZE, 12.0);

        let std_caps = capsule_button_specs(false);
        assert_eq!(std_caps.len(), 7);
        for cap in &std_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 524.0);
            assert!(!cap.is_orange);
        }
        assert_eq!(std_caps[0].x, 16.0);
        assert_eq!(std_caps[6].x, 304.0);

        let sci_caps = capsule_button_specs(true);
        assert_eq!(sci_caps.len(), 7);
        for cap in &sci_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 524.0);
        }
        assert_eq!(sci_caps[0].x, 184.0);
        assert_eq!(sci_caps[6].x, 472.0);

        // Commutatore 36x36 a y = 704
        let toggle_std = toggle_button_spec(false);
        assert_eq!(toggle_std.width, 36.0);
        assert_eq!(toggle_std.height, 36.0);
        assert_eq!(toggle_std.y, 704.0);
        assert_eq!(toggle_std.x, 308.0);

        let toggle_sci = toggle_button_spec(true);
        assert_eq!(toggle_sci.width, 36.0);
        assert_eq!(toggle_sci.height, 36.0);
        assert_eq!(toggle_sci.y, 704.0);
        assert_eq!(toggle_sci.x, 476.0);

        // Tasto 2º (sopra colonna scientifica a y = 524)
        let second_btn = second_button_spec(false);
        assert_eq!(second_btn.title, "2º");
        assert_eq!(second_btn.x, 16.0);
        assert_eq!(second_btn.y, 524.0);
        assert_eq!(second_btn.width, 76.0);
        assert_eq!(second_btn.height, 28.0);

        // 12 Tasti scientifici (2 colonne x 6 righe)
        let sci_btns = scientific_button_specs();
        assert_eq!(sci_btns.len(), 12);
        for btn in &sci_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert!(btn.x == 16.0 || btn.x == 100.0);
            assert!(btn.y >= 16.0 && btn.y <= 436.0);
        }
    }

    #[test]
    fn test_key_to_action_mappings() {
        for c in '0'..='9' {
            let s = c.to_string();
            assert_eq!(key_to_action(&s), Some(s.as_str()));
        }
        assert_eq!(key_to_action(","), Some(","));
        assert_eq!(key_to_action("."), Some("."));
        assert_eq!(key_to_action("\r"), Some("enter"));
        assert_eq!(key_to_action("\n"), Some("enter"));
        assert_eq!(key_to_action("\u{3}"), Some("enter"));
        assert_eq!(key_to_action("+"), Some("+"));
        assert_eq!(key_to_action("-"), Some("−"));
        assert_eq!(key_to_action("*"), Some("×"));
        assert_eq!(key_to_action("/"), Some("÷"));
        assert_eq!(key_to_action("%"), Some("%"));
        assert_eq!(key_to_action("\u{1b}"), Some("C"));
        assert_eq!(key_to_action("\u{8}"), Some("⌫"));
        assert_eq!(key_to_action("\u{7f}"), Some("⌫"));
        assert_eq!(key_to_action("n"), Some("+/−"));
        assert_eq!(key_to_action("x"), Some("x↔y"));
        assert_eq!(key_to_action("d"), Some("dup"));
        assert_eq!(key_to_action("D"), Some("drop"));
        assert_eq!(key_to_action("r"), Some("R↓"));
        assert_eq!(key_to_action("R"), Some("R↑"));

        assert_eq!(key_to_action("q"), None);
        assert_eq!(key_to_action("a"), None);
    }

    #[test]
    fn test_option_key_mappings() {
        // 12 funzioni scientifiche Livello 1
        assert_eq!(option_key_to_action("q"), Some("√"));
        assert_eq!(option_key_to_action("Q"), Some("√"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("u"), Some("x²"));
        assert_eq!(option_key_to_action("U"), Some("x²"));
        assert_eq!(option_key_to_action("3"), Some("x³"));
        assert_eq!(option_key_to_action("w"), Some("xʸ"));
        assert_eq!(option_key_to_action("W"), Some("xʸ"));
        assert_eq!(option_key_to_action("d"), Some("10ˣ"));
        assert_eq!(option_key_to_action("D"), Some("10ˣ"));
        assert_eq!(option_key_to_action("n"), Some("EE"));
        assert_eq!(option_key_to_action("N"), Some("EE"));
        assert_eq!(option_key_to_action("b"), Some("∛"));
        assert_eq!(option_key_to_action("B"), Some("∛"));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));
        assert_eq!(option_key_to_action("x"), Some("e^x"));
        assert_eq!(option_key_to_action("X"), Some("e^x"));
        assert_eq!(option_key_to_action("y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("Y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));
        assert_eq!(option_key_to_action("f"), Some("x!"));
        assert_eq!(option_key_to_action("F"), Some("x!"));
        assert_eq!(option_key_to_action("h"), Some("sinh"));
        assert_eq!(option_key_to_action("H"), Some("sinh"));
        assert_eq!(option_key_to_action("o"), Some("cosh"));
        assert_eq!(option_key_to_action("O"), Some("cosh"));
        assert_eq!(option_key_to_action("z"), Some("tanh"));
        assert_eq!(option_key_to_action("Z"), Some("tanh"));
        assert_eq!(option_key_to_action("j"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("J"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("k"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("K"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("v"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("V"), Some("tan⁻¹"));

        // 2 comandi di registro
        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("M"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("R"), Some("RCL"));

        // Tasto 2º
        assert_eq!(option_key_to_action("2"), Some("2º"));

        // Commutatore gradi/radianti
        assert_eq!(option_key_to_action("a"), Some("deg_rad_toggle"));
        assert_eq!(option_key_to_action("A"), Some("deg_rad_toggle"));

        // Tasti non mappati
        assert_eq!(option_key_to_action("1"), None);
        assert_eq!(option_key_to_action("4"), None);
    }

    #[test]
    fn test_pending_state_machine() {
        // STO -> cifra -> Command::Store(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Store.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Store(digit)));
        }

        // RCL -> cifra -> Command::Recall(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Recall.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Recall(digit)));
        }

        // STO -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Store.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // RCL -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Recall.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // STO -> altro tasto -> annullata e tasto ignorato
        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
            let (outcome, next) = PendingState::Store.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }

        // RCL -> altro tasto -> annullata e tasto ignorato
        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
            let (outcome, next) = PendingState::Recall.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }
    }

    #[test]
    fn test_commutatore_inverts_view() {
        let mut mode = ViewMode::Standard;
        assert!(!mode.is_scientific());
        assert_eq!(mode.window_width(), 360.0);

        mode = mode.toggle();
        assert!(mode.is_scientific());
        assert_eq!(mode.window_width(), 528.0);

        mode = mode.toggle();
        assert!(!mode.is_scientific());
        assert_eq!(mode.window_width(), 360.0);
    }
}
