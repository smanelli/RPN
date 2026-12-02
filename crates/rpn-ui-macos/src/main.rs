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
    use objc2::runtime::ProtocolObject;
    use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
        NSButton, NSFont, NSFontWeightRegular, NSMenu, NSMenuItem, NSTextAlignment, NSTextField,
        NSWindow, NSWindowStyleMask,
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
            /// Legge il titolo del pulsante e aggiorna buffer, motore e display.
            #[unsafe(method(pressed:))]
            fn pressed(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                let mut engine = self.ivars().engine.borrow_mut();
                let mut buffer = self.ivars().buffer.borrow_mut();

                match title.as_str() {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "." => {
                        buffer.push_str(&title);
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
                            && let Some(op) = Op::from_token(&title)
                            && let Err(err) = engine.apply(op)
                        {
                            eprintln!("rpn: {err}");
                        }
                    }
                    unknown => {
                        eprintln!("rpn: tasto non riconosciuto: '{unknown}'");
                    }
                }

                // Il display mostra il buffer se non è vuoto, altrimenti la cima dello stack, altrimenti stringa vuota.
                let display_text = if !buffer.is_empty() {
                    buffer.clone()
                } else if let Some(top) = engine.top() {
                    top.to_string()
                } else {
                    String::new()
                };

                let ns_text = NSString::from_str(&display_text);
                self.ivars().display.setStringValue(&ns_text);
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

        // Barra dei menu minima con voce "Esci RPN" (Cmd+Q, terminate: verso NSApp).
        let main_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("MainMenu"));
        let app_menu_item = NSMenuItem::new(mtm);
        let app_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("RPN"));

        // SAFETY: il selettore `terminate:` è valido per NSApplication.
        let quit_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Esci RPN"),
                Some(sel!(terminate:)),
                ns_string!("q"),
            )
        };
        // SAFETY: il target `app` è vivo per l'intera durata dell'applicazione.
        unsafe { quit_item.setTarget(Some(&app)) };
        app_menu.addItem(&quit_item);
        app_menu_item.setSubmenu(Some(&app_menu));
        main_menu.addItem(&app_menu_item);
        app.setMainMenu(Some(&main_menu));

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
        // SAFETY: lettura del peso del font di sistema NSFontWeightRegular.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(28.0, weight);
        display.setFont(Some(&display_font));
        display.setStringValue(ns_string!(""));
        content_view.addSubview(&display);

        // Controller con ivars dello stato e riferimento al display.
        let controller = RpnController::new(display, mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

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

        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        app.run();
    }
}
