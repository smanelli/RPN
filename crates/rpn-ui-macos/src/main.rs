//! Sonda UI nativa per macOS della calcolatrice RPN (`objc2-app-kit`).
//!
//! Mostra una singola finestra con widget AppKit di sistema (display multi-riga,
//! riga di capsule per lo stack e tastierino) collegati direttamente al motore
//! `rpn_core::Engine`.
//!
//! Vedi `DESIGN.md`, §9 e decisioni D3, D9, D10, D12.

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
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
        NSBezelStyle, NSBox, NSBoxType, NSButton, NSColor, NSEvent, NSEventModifierFlags, NSFont,
        NSFontWeightRegular, NSMenu, NSMenuItem, NSPasteboard, NSPasteboardTypeString, NSResponder,
        NSTextAlignment, NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{
        MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
    };
    use rpn_core::{Engine, Op};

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

    /// Restituisce le specifiche di tutti i 25 pulsanti (20 nel tastierino + 5 capsule di stack).
    pub fn all_button_specs() -> Vec<ButtonSpec> {
        let mut buttons = Vec::with_capacity(25);

        // 1. Tastierino: 4 colonne x 5 righe (pulsanti quadrati 76x76)
        // Margine laterale 16, gap 8.
        // Coordinate AppKit: riga 0 dal basso (y = 16), ogni riga sale di 84 (76 + 8).
        const KEYPAD_ROWS: [[KeyDef; 4]; 5] = [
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

        let padding_x = 16.0;
        let gap_x = 8.0;
        let btn_size = 76.0;
        let gap_y = 8.0;
        let row_step = btn_size + gap_y;
        let margin_bottom = 16.0;

        for (row_idx, row) in KEYPAD_ROWS.iter().enumerate() {
            let y = margin_bottom + row_idx as f64 * row_step;
            for (col_idx, key_def) in row.iter().enumerate() {
                let x = padding_x + col_idx as f64 * (btn_size + gap_x);
                buttons.push(ButtonSpec {
                    title: key_def.title,
                    tooltip: key_def.tooltip,
                    shortcut: key_def.shortcut,
                    is_orange: key_def.is_orange,
                    font_size: key_def.font_size,
                    x,
                    y,
                    width: btn_size,
                    height: btn_size,
                });
            }
        }

        // 2. Riga dello stack: y = 440, 5 capsule alte 28 e larghe 59
        // ((360 - 32 - 8*4) / 5) = 59.2 -> 59.0
        const STACK_CAPSULES: [(&str, &str, &str); 5] = [
            ("x↔y", "scambia X e Y — x", "x"),
            ("dup", "duplica la cima — d", "d"),
            ("R↓", "rotola lo stack in giù — r", "r"),
            ("R↑", "rotola lo stack in su — ⇧R", "⇧R"),
            ("drop", "elimina la cima — ⇧D", "⇧D"),
        ];

        let capsule_width = 59.0;
        let capsule_height = 28.0;
        let capsule_y = 440.0;
        for (col_idx, &(title, tooltip, shortcut)) in STACK_CAPSULES.iter().enumerate() {
            let x = padding_x + col_idx as f64 * (capsule_width + gap_x);
            buttons.push(ButtonSpec {
                title,
                tooltip,
                shortcut,
                is_orange: false,
                font_size: 13.0,
                x,
                y: capsule_y,
                width: capsule_width,
                height: capsule_height,
            });
        }

        buttons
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
            _ => None,
        }
    }

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnController`.
    ///
    /// Lo stato è racchiuso in `RefCell` perché le action arrivano tramite riferimento condiviso `&self`.
    struct ControllerIvars {
        engine: RefCell<Engine>,
        buffer: RefCell<String>,
        display_x: Retained<NSTextField>,
        display_y: Retained<NSTextField>,
        display_z: Retained<NSTextField>,
        display_t: Retained<NSTextField>,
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
            /// Unica action per tutti i pulsanti del tastierino.
            ///
            /// Chiama `handle_action` per condividere l'intera logica con la tastiera fisica.
            #[unsafe(method(pressed:))]
            fn pressed(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                self.handle_action(&title);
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
                display_x,
                display_y,
                display_z,
                display_t,
            };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: La chiamata a `init` di `NSObject` è corretta e sicura.
            unsafe { msg_send![super(this), init] }
        }

        /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra).
        fn update_display_with(&self, engine: &Engine, buffer: &str) {
            let stack = engine.stack();
            let len = stack.len();

            let (text_x, text_y, text_z, text_t) = if !buffer.is_empty() {
                // Durante la digitazione, X mostra il buffer fedele (con eventuale virgola).
                // Sopra a X ci sono i valori correnti dello stack a scendere dalla cima.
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
                // A riposo, la riga X è la cima dello stack (engine.top()).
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
            let buffer = self.ivars().buffer.borrow();
            if !buffer.is_empty() {
                buffer.clone()
            } else if let Some(top) = self.ivars().engine.borrow().top() {
                top.to_string()
            } else {
                String::new()
            }
        }

        /// Gestione centralizzata dell'input (condivisa tra tastierino a video e tastiera fisica).
        fn handle_action(&self, action: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();

            match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "," | "." => {
                    buffer.push_str(action);
                }
                "enter" | "Enter" => {
                    if !buffer.is_empty() {
                        // Nell'impilare la virgola va convertita in . perché il motore accetta 1.5 (D12).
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

            self.update_display_with(&engine, &buffer);
        }

        /// Gestione incolla: passa la stringa al motore con `eval_line`.
        /// Se il motore la rifiuta, stampa su stderr e non cambia niente.
        fn paste_line(&self, text: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            if let Err(err) = engine.eval_line(text) {
                eprintln!("rpn: {err}");
                return;
            }
            let mut buffer = self.ivars().buffer.borrow_mut();
            buffer.clear();
            self.update_display_with(&engine, &buffer);
        }
    }

    /// Mappa l'input da tastiera (NSEvent::charactersIgnoringModifiers) nell'azione corrispondente.
    #[must_use]
    pub fn key_to_action(key: &str) -> Option<&'static str> {
        match key {
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "," | "." => {
                // Le cifre e il separatore decimale passano direttamente al buffer.
                // Restituiamo una stringa statica corrispondente.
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
                    _ => None,
                }
            }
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
                // ⌘C, ⌘V e le altre scorciatoie da tastiera con Command o Control passano dal menu AppKit.
                if flags.contains(NSEventModifierFlags::Command)
                    || flags.contains(NSEventModifierFlags::Control)
                {
                    return;
                }

                if let Some(chars) = event.charactersIgnoringModifiers() {
                    let s = chars.to_string();
                    if let Some(action) = key_to_action(&s) {
                        self.ivars().controller.handle_action(action);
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

            #[unsafe(method(paste:))]
            fn paste_action(&self, _sender: Option<&AnyObject>) {
                let pboard = NSPasteboard::generalPasteboard();
                if let Some(ns_str) = pboard.stringForType(unsafe { NSPasteboardTypeString }) {
                    let text = ns_str.to_string();
                    self.ivars().controller.paste_line(&text);
                }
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

        // Barra dei menu completa con menu RPN, Modifica e Finestra.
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

        // 2. Menu Modifica (Copia e Incolla delegati alla responder chain per attivarsi con RpnKeyView)
        let edit_menu_item = NSMenuItem::new(mtm);
        let edit_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Modifica"));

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

        // 3. Menu Finestra (Riduci e Zoom)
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

        // Finestra principale con contentView 360x620, centrata, stile Titled | Closable | Miniaturizable.
        let window_rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(360.0, 620.0));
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
        // con frame uguale ai bounds della contentView, così i click continuano ad arrivare ai pulsanti.
        let key_view = RpnKeyView::new(content_view.bounds(), controller.clone(), mtm);
        content_view.addSubview(&key_view);

        // Aggiunta delle righe del display
        content_view.addSubview(&display_x);
        content_view.addSubview(&display_y);
        content_view.addSubview(&display_z);
        content_view.addSubview(&display_t);

        // Tre separatori orizzontali sottili fra le quattro righe (NSBox con NSBoxType::Separator)
        for &sep_y in &[511.0, 542.0, 573.0] {
            let sep = NSBox::initWithFrame(
                NSBox::alloc(mtm),
                NSRect::new(NSPoint::new(16.0, sep_y), NSSize::new(328.0, 1.0)),
            );
            sep.setBoxType(NSBoxType::Separator);
            content_view.addSubview(&sep);
        }

        // Creazione di tutti i 25 pulsanti (tastierino e capsule di stack)
        let orange_color = NSColor::systemOrangeColor();
        for spec in all_button_specs() {
            let btn_title = NSString::from_str(spec.title);
            // SAFETY: il target `controller` è valido e risponde al selettore `pressed:`.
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
        }

        // Rende `key_view` primo responder prima dell'attivazione per gestire subito la tastiera.
        let key_responder: &NSResponder = &key_view;
        window.makeFirstResponder(Some(key_responder));

        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        app.run();
    }
}

#[cfg(test)]
mod tests {
    use super::macos::*;
    use rpn_core::Op;

    #[test]
    fn test_all_25_buttons_present() {
        let buttons = all_button_specs();
        assert_eq!(
            buttons.len(),
            25,
            "Ci devono essere esattamente 25 pulsanti (20 tastierino + 5 capsule)"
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

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("enter"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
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
        let buttons = all_button_specs();
        // Primi 20 pulsanti: tastierino 76x76
        for btn in &buttons[..20] {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert!(btn.y >= 16.0 && btn.y <= 352.0);
        }
        // Ultimi 5 pulsanti: capsule dello stack 59x28 a y = 440
        for btn in &buttons[20..] {
            assert_eq!(btn.width, 59.0);
            assert_eq!(btn.height, 28.0);
            assert_eq!(btn.y, 440.0);
            assert_eq!(btn.font_size, 13.0);
            assert!(!btn.is_orange);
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
}
