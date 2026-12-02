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
    use rpn_core::{Command, Engine, Op};

    pub const WINDOW_WIDTH_STANDARD: f64 = 360.0;
    pub const WINDOW_WIDTH_SCIENTIFIC: f64 = 528.0;
    pub const WINDOW_HEIGHT: f64 = 660.0;

    pub const KEYPAD_COLS_STANDARD: [f64; 4] = [16.0, 100.0, 184.0, 268.0];
    pub const KEYPAD_COLS_SCIENTIFIC: [f64; 6] = [16.0, 100.0, 184.0, 268.0, 352.0, 436.0];

    pub const CAPSULE_WIDTH: f64 = 40.0;
    pub const CAPSULE_HEIGHT: f64 = 28.0;
    pub const CAPSULE_FONT_SIZE: f64 = 12.0;

    pub const TOGGLE_SIZE: f64 = 36.0;
    pub const TOGGLE_Y: f64 = 620.0;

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

    /// Specifiche dei 10 tasti scientifici (2 colonne x 5 righe).
    #[must_use]
    pub fn scientific_button_specs() -> [ButtonSpec; 10] {
        [
            // Riga 4 (y = 352)
            ButtonSpec {
                title: "√",
                tooltip: "radice quadrata — ⌥Q",
                shortcut: "⌥Q",
                is_orange: false,
                font_size: 20.0,
                x: 16.0,
                y: 352.0,
                width: 76.0,
                height: 76.0,
            },
            ButtonSpec {
                title: "ln",
                tooltip: "logaritmo naturale — ⌥L",
                shortcut: "⌥L",
                is_orange: false,
                font_size: 18.0,
                x: 100.0,
                y: 352.0,
                width: 76.0,
                height: 76.0,
            },
            // Riga 3 (y = 268)
            ButtonSpec {
                title: "log",
                tooltip: "logaritmo in base 10 — ⌥G",
                shortcut: "⌥G",
                is_orange: false,
                font_size: 18.0,
                x: 16.0,
                y: 268.0,
                width: 76.0,
                height: 76.0,
            },
            ButtonSpec {
                title: "e^x",
                tooltip: "e elevato a X — ⌥X",
                shortcut: "⌥X",
                is_orange: false,
                font_size: 18.0,
                x: 100.0,
                y: 268.0,
                width: 76.0,
                height: 76.0,
            },
            // Riga 2 (y = 184)
            ButtonSpec {
                title: "1/x",
                tooltip: "uno su X — ⌥I",
                shortcut: "⌥I",
                is_orange: false,
                font_size: 18.0,
                x: 16.0,
                y: 184.0,
                width: 76.0,
                height: 76.0,
            },
            ButtonSpec {
                title: "π",
                tooltip: "pi greco — ⌥P",
                shortcut: "⌥P",
                is_orange: false,
                font_size: 20.0,
                x: 100.0,
                y: 184.0,
                width: 76.0,
                height: 76.0,
            },
            // Riga 1 (y = 100)
            ButtonSpec {
                title: "sin",
                tooltip: "seno, radianti — ⌥S",
                shortcut: "⌥S",
                is_orange: false,
                font_size: 18.0,
                x: 16.0,
                y: 100.0,
                width: 76.0,
                height: 76.0,
            },
            ButtonSpec {
                title: "cos",
                tooltip: "coseno, radianti — ⌥C",
                shortcut: "⌥C",
                is_orange: false,
                font_size: 18.0,
                x: 100.0,
                y: 100.0,
                width: 76.0,
                height: 76.0,
            },
            // Riga 0 (y = 16)
            ButtonSpec {
                title: "tan",
                tooltip: "tangente, radianti — ⌥T",
                shortcut: "⌥T",
                is_orange: false,
                font_size: 18.0,
                x: 16.0,
                y: 16.0,
                width: 76.0,
                height: 76.0,
            },
            ButtonSpec {
                title: "e",
                tooltip: "costante e — ⌥E",
                shortcut: "⌥E",
                is_orange: false,
                font_size: 20.0,
                x: 100.0,
                y: 16.0,
                width: 76.0,
                height: 76.0,
            },
        ]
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
            y: 440.0,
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
                y: 440.0,
                width: CAPSULE_WIDTH,
                height: CAPSULE_HEIGHT,
            };
        }

        specs
    }

    /// Specifica del pulsante di commutazione della vista (sci, 36x36, y = 620).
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

    /// Restituisce le specifiche di tutti i 38 pulsanti (20 tastierino + 7 capsule + 10 scientifici + 1 commutatore).
    #[must_use]
    pub fn all_button_specs() -> Vec<ButtonSpec> {
        let mut specs = Vec::with_capacity(38);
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

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnController`.
    ///
    /// Lo stato è racchiuso in `RefCell` perché le action arrivano tramite riferimento condiviso `&self`.
    struct ControllerIvars {
        engine: RefCell<Engine>,
        buffer: RefCell<String>,
        pending: RefCell<PendingState>,
        view_mode: RefCell<ViewMode>,
        display_x: Retained<NSTextField>,
        display_y: Retained<NSTextField>,
        display_z: Retained<NSTextField>,
        display_t: Retained<NSTextField>,
        window: RefCell<Option<Retained<NSWindow>>>,
        toggle_button: RefCell<Option<Retained<NSButton>>>,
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
        }
    );

    impl RpnController {
        /// Alloca e inizializza una nuova istanza di `RpnController`.
        fn new(
            display_x: Retained<NSTextField>,
            display_y: Retained<NSTextField>,
            display_z: Retained<NSTextField>,
            display_t: Retained<NSTextField>,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let ivars = ControllerIvars {
                engine: RefCell::new(Engine::new()),
                buffer: RefCell::new(String::new()),
                pending: RefCell::new(PendingState::None),
                view_mode: RefCell::new(ViewMode::Standard),
                display_x,
                display_y,
                display_z,
                display_t,
                window: RefCell::new(None),
                toggle_button: RefCell::new(None),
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
        fn attach_views(
            &self,
            window: Retained<NSWindow>,
            toggle_button: Retained<NSButton>,
            scientific_buttons: Vec<Retained<NSButton>>,
            keypad_buttons: Vec<Retained<NSButton>>,
            capsule_buttons: Vec<Retained<NSButton>>,
            separators: Vec<Retained<NSBox>>,
        ) {
            *self.ivars().window.borrow_mut() = Some(window);
            *self.ivars().toggle_button.borrow_mut() = Some(toggle_button);
            *self.ivars().scientific_buttons.borrow_mut() = scientific_buttons;
            *self.ivars().keypad_buttons.borrow_mut() = keypad_buttons;
            *self.ivars().capsule_buttons.borrow_mut() = capsule_buttons;
            *self.ivars().separators.borrow_mut() = separators;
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

            // 2. Mostra/nascondi i 10 tasti scientifici
            for btn in self.ivars().scientific_buttons.borrow().iter() {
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
                    NSPoint::new(x, 440.0),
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
                NSPoint::new(16.0, 480.0),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_y.setFrame(NSRect::new(
                NSPoint::new(16.0, 511.0),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_z.setFrame(NSRect::new(
                NSPoint::new(16.0, 542.0),
                NSSize::new(display_width, 31.0),
            ));
            self.ivars().display_t.setFrame(NSRect::new(
                NSPoint::new(16.0, 573.0),
                NSSize::new(display_width, 31.0),
            ));

            for (idx, sep) in self.ivars().separators.borrow().iter().enumerate() {
                let y = [511.0, 542.0, 573.0][idx];
                sep.setFrame(NSRect::new(
                    NSPoint::new(16.0, y),
                    NSSize::new(display_width, 1.0),
                ));
            }
        }

        /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra).
        fn update_display_with(&self, engine: &Engine, buffer: &str, pending: PendingState) {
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

    /// Mappa le scorciatoie con il modificatore `⌥` (Option + lettera).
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

        // Finestra principale con contentView 360x660, centrata, stile Titled | Closable | Miniaturizable.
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

        // Display: da y = 480 a y = 604, 4 righe alte 31, allineate a destra, margine interno 16,
        // font monospaziato di sistema a 22 punti.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

        let display_x = create_display_row(
            NSRect::new(NSPoint::new(16.0, 480.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );
        let display_y = create_display_row(
            NSRect::new(NSPoint::new(16.0, 511.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );
        let display_z = create_display_row(
            NSRect::new(NSPoint::new(16.0, 542.0), NSSize::new(328.0, 31.0)),
            &display_font,
            mtm,
        );
        let display_t = create_display_row(
            NSRect::new(NSPoint::new(16.0, 573.0), NSSize::new(328.0, 31.0)),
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
        for &sep_y in &[511.0, 542.0, 573.0] {
            let sep = NSBox::initWithFrame(
                NSBox::alloc(mtm),
                NSRect::new(NSPoint::new(16.0, sep_y), NSSize::new(328.0, 1.0)),
            );
            sep.setBoxType(NSBoxType::Separator);
            content_view.addSubview(&sep);
            separators.push(sep);
        }

        let orange_color = NSColor::systemOrangeColor();
        let mut keypad_buttons = Vec::with_capacity(20);
        let mut capsule_buttons = Vec::with_capacity(7);
        let mut scientific_buttons = Vec::with_capacity(10);
        let mut toggle_button_opt = None;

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
            } else if idx < 37 {
                // Scientifici (10 tasti)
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
            } else {
                // Commutatore (1 tasto)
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
            }
        }

        let Some(toggle_button) = toggle_button_opt else {
            eprintln!("rpn-app: errore: commutatore mancante");
            std::process::exit(1);
        };

        // Collega i widget al controller per supportare il ridimensionamento
        controller.attach_views(
            window.clone(),
            toggle_button,
            scientific_buttons,
            keypad_buttons,
            capsule_buttons,
            separators,
        );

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

    #[test]
    fn test_all_38_buttons_present() {
        let buttons = all_button_specs();
        assert_eq!(
            buttons.len(),
            38,
            "Ci devono essere esattamente 38 pulsanti (20 tastierino + 7 capsule + 10 scientifici + 1 commutatore)"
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

        // 10 funzioni scientifiche
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));
        assert_eq!(action_to_op("e"), Some(Op::E));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("enter"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("STO"), None);
        assert_eq!(action_to_op("RCL"), None);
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
        assert_eq!(WINDOW_HEIGHT, 660.0);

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

        // Specifiche e geometria capsule
        assert_eq!(CAPSULE_WIDTH, 40.0);
        assert_eq!(CAPSULE_HEIGHT, 28.0);
        assert_eq!(CAPSULE_FONT_SIZE, 12.0);

        let std_caps = capsule_button_specs(false);
        assert_eq!(std_caps.len(), 7);
        for cap in &std_caps {
            assert_eq!(cap.width, 40.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 440.0);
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
            assert_eq!(cap.y, 440.0);
        }
        assert_eq!(sci_caps[0].x, 184.0);
        assert_eq!(sci_caps[6].x, 472.0);

        // Commutatore 36x36 a y = 620
        let toggle_std = toggle_button_spec(false);
        assert_eq!(toggle_std.width, 36.0);
        assert_eq!(toggle_std.height, 36.0);
        assert_eq!(toggle_std.y, 620.0);
        assert_eq!(toggle_std.x, 308.0);

        let toggle_sci = toggle_button_spec(true);
        assert_eq!(toggle_sci.width, 36.0);
        assert_eq!(toggle_sci.height, 36.0);
        assert_eq!(toggle_sci.y, 620.0);
        assert_eq!(toggle_sci.x, 476.0);

        // Tasti scientifici
        let sci_btns = scientific_button_specs();
        assert_eq!(sci_btns.len(), 10);
        for btn in &sci_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert!(btn.x == 16.0 || btn.x == 100.0);
            assert!(btn.y >= 16.0 && btn.y <= 352.0);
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
        // 10 funzioni scientifiche (con verifica maiuscolo e minuscolo)
        assert_eq!(option_key_to_action("q"), Some("√"));
        assert_eq!(option_key_to_action("Q"), Some("√"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("x"), Some("e^x"));
        assert_eq!(option_key_to_action("X"), Some("e^x"));
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));

        // 2 comandi di registro
        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("M"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("R"), Some("RCL"));

        assert_eq!(option_key_to_action("z"), None);
        assert_eq!(option_key_to_action("1"), None);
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
