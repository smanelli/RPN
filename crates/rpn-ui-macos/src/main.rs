//! Sonda UI nativa per macOS della calcolatrice RPN (`objc2-app-kit`).
//!
//! Mostra una singola finestra con widget AppKit di sistema (display e tastierino)
//! collegati direttamente al motore `rpn_core::Engine`.
//!
//! Vedi `DESIGN.md`, §9 e decisioni D3, D9, D10.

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
        NSButton, NSColor, NSEvent, NSEventModifierFlags, NSFont, NSFontWeightRegular, NSMenu,
        NSMenuItem, NSPasteboard, NSPasteboardTypeString, NSResponder, NSTextAlignment,
        NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{
        MainThreadMarker, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string,
    };
    use rpn_core::{Engine, Op};

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnController`.
    ///
    /// Lo stato è racchiuso in `RefCell` perché le action arrivano tramite riferimento condiviso `&self`.
    struct ControllerIvars {
        engine: RefCell<Engine>,
        buffer: RefCell<String>,
        display: Retained<NSTextField>,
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
        fn new(display: Retained<NSTextField>, mtm: MainThreadMarker) -> Retained<Self> {
            let ivars = ControllerIvars {
                engine: RefCell::new(Engine::new()),
                buffer: RefCell::new(String::new()),
                display,
            };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: La chiamata a `init` di `NSObject` è corretta e sicura.
            unsafe { msg_send![super(this), init] }
        }

        /// Aggiorna il testo del display in base allo stato corrente di engine e buffer.
        fn update_display_with(&self, engine: &Engine, buffer: &str) {
            let display_text = if !buffer.is_empty() {
                buffer.to_string()
            } else if let Some(top) = engine.top() {
                top.to_string()
            } else {
                String::new()
            };

            let ns_text = NSString::from_str(&display_text);
            self.ivars().display.setStringValue(&ns_text);
        }

        /// Testo attualmente mostrato sul display (per l'azione di copia negli appunti).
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
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "." => {
                    buffer.push_str(action);
                }
                "Enter" => {
                    if !buffer.is_empty() {
                        if let Err(err) = engine.eval_line(&buffer) {
                            eprintln!("rpn: {err}");
                        }
                        buffer.clear();
                    }
                }
                "C" => {
                    engine.clear();
                    buffer.clear();
                }
                "Backspace" => {
                    buffer.pop();
                }
                "+" | "-" | "*" | "/" | "dup" | "swap" | "drop" => {
                    let mut can_apply_op = true;
                    if !buffer.is_empty() {
                        if let Err(err) = engine.eval_line(&buffer) {
                            eprintln!("rpn: {err}");
                            can_apply_op = false;
                        }
                        buffer.clear();
                    }
                    if can_apply_op
                        && let Some(op) = Op::from_token(action)
                        && let Err(err) = engine.apply(op)
                    {
                        eprintln!("rpn: {err}");
                    }
                }
                unknown => {
                    eprintln!("rpn: tasto non riconosciuto: '{unknown}'");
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
                    match s.as_str() {
                        "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "." => {
                            self.ivars().controller.handle_action(&s);
                        }
                        "\r" | "\n" | "\u{3}" => {
                            self.ivars().controller.handle_action("Enter");
                        }
                        "+" | "-" | "*" | "/" => {
                            self.ivars().controller.handle_action(&s);
                        }
                        "\u{1b}" => {
                            self.ivars().controller.handle_action("C");
                        }
                        "\u{8}" | "\u{7f}" => {
                            self.ivars().controller.handle_action("Backspace");
                        }
                        _ => {}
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

        // Finestra principale (~360x520), stile Titled | Closable | Miniaturizable.
        let window_rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(360.0, 520.0));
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

        // Display: NSTextField non editabile, non bezelato, senza sfondo, font monospaziato grande, a destra.
        let display_rect = NSRect::new(NSPoint::new(16.0, 400.0), NSSize::new(328.0, 80.0));
        let display = NSTextField::initWithFrame(NSTextField::alloc(mtm), display_rect);
        display.setEditable(false);
        display.setBezeled(false);
        display.setBordered(false);
        display.setDrawsBackground(false);
        display.setAlignment(NSTextAlignment::Right);
        // Colore semantico di sistema per il testo del display.
        display.setTextColor(Some(&NSColor::textColor()));
        // SAFETY: lettura del peso del font di sistema NSFontWeightRegular.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(28.0, weight);
        display.setFont(Some(&display_font));
        display.setStringValue(ns_string!(""));

        // Controller con ivars dello stato e riferimento al display.
        let controller = RpnController::new(display.clone(), mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

        // Vista per la gestione dei tasti e degli appunti: aggiunta come prima vista (la più in fondo),
        // con frame uguale ai bounds della contentView, così i click continuano ad arrivare ai pulsanti.
        let key_view = RpnKeyView::new(content_view.bounds(), controller.clone(), mtm);
        content_view.addSubview(&key_view);
        content_view.addSubview(&display);

        // Tastierino: pulsanti veri con frame calcolati a mano.
        // Righe ordinate dall'alto verso il basso:
        // 7 8 9 /
        // 4 5 6 *
        // 1 2 3 -
        // 0 . Enter +
        // dup swap drop C
        const BUTTON_ROWS: [[&str; 4]; 5] = [
            ["7", "8", "9", "/"],
            ["4", "5", "6", "*"],
            ["1", "2", "3", "-"],
            ["0", ".", "Enter", "+"],
            ["dup", "swap", "drop", "C"],
        ];

        let button_font = NSFont::systemFontOfSize(18.0);
        let padding_x = 16.0;
        let gap_x = 8.0;
        let btn_width = 76.0;
        let btn_height = 64.0;
        let gap_y = 10.0;
        let margin_bottom = 20.0;
        let row_step = btn_height + gap_y;

        for (row_idx, row) in BUTTON_ROWS.iter().enumerate() {
            // Nelle coordinate AppKit l'origine (0,0) è in basso a sinistra:
            // la riga BUTTON_ROWS[0] è la più in alto (y maggiore), BUTTON_ROWS[4] la più in basso.
            let y = margin_bottom + (4 - row_idx) as f64 * row_step;
            for (col_idx, &title_str) in row.iter().enumerate() {
                let x = padding_x + col_idx as f64 * (btn_width + gap_x);
                let btn_title = NSString::from_str(title_str);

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
                    NSPoint::new(x, y),
                    NSSize::new(btn_width, btn_height),
                ));
                button.setFont(Some(&button_font));
                content_view.addSubview(&button);
            }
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
