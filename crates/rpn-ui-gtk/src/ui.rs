//! Costruzione dell'interfaccia grafica GTK4 / libadwaita e gestione degli eventi.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita::prelude::*;
use rpn_core::Engine;

use crate::spec::{
    ButtonSpec, PendingOutcome, PendingState, ViewMode, WINDOW_HEIGHT, WINDOW_WIDTH_STANDARD,
    action_to_op, capsule_button_specs, key_to_action, keypad_button_specs, option_key_to_action,
    scientific_button_specs, toggle_button_spec,
};

/// Foglio di stile CSS dell'applicazione (tema scuro coerente, bordi arrotondati 12px, arancione #ff9f0a).
const CSS_DATA: &str = r#"
window, .background {
    background-color: #1e1e1e;
    color: #ffffff;
}

.main-container {
    background-color: #1e1e1e;
    padding: 0;
}

.display-box {
    margin-left: 16px;
    margin-right: 16px;
    margin-top: 4px;
    margin-bottom: 8px;
}

.display-label {
    font-family: monospace;
    font-size: 22px;
    font-weight: 400;
    color: #ffffff;
    padding-right: 4px;
    min-height: 31px;
}

.display-separator {
    min-height: 1px;
    background-color: #38383a;
}

/* Pulsanti base */
button.calc-btn {
    border-radius: 12px;
    border: none;
    background-image: none;
    background-color: #3a3a3c;
    color: #ffffff;
    font-weight: 400;
    box-shadow: none;
    padding: 0;
}

button.calc-btn:hover {
    background-color: #48484a;
}

button.calc-btn:active {
    background-color: #636366;
}

button.calc-btn label {
    color: #ffffff;
}

/* Pulsanti arancioni: operatori ÷ × − + enter e capsule */
button.calc-btn.orange-btn {
    background-color: #ff9f0a;
    color: #ffffff;
}

button.calc-btn.orange-btn:hover {
    background-color: #ffb340;
}

button.calc-btn.orange-btn:active {
    background-color: #cc7f08;
}

/* Capsule (40x28, 12px font) */
button.calc-btn.capsule-btn {
    background-color: #ff9f0a;
    color: #ffffff;
    border-radius: 12px;
    min-height: 28px;
    min-width: 40px;
}

/* Commutatore sci (36x36, 13px font) */
button.calc-btn.toggle-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 12px;
    min-width: 36px;
    min-height: 36px;
}

button.calc-btn.toggle-btn:hover {
    background-color: #48484a;
}

/* Dimensioni del testo dei pulsanti */
button.calc-btn.font-24 label {
    font-size: 24px;
}

button.calc-btn.font-20 label {
    font-size: 20px;
}

button.calc-btn.font-18 label {
    font-size: 18px;
}

button.calc-btn.font-13 label {
    font-size: 13px;
}

button.calc-btn.font-12 label {
    font-size: 12px;
}
"#;

struct AppControllerInner {
    engine: RefCell<Engine>,
    buffer: RefCell<String>,
    pending: RefCell<PendingState>,
    view_mode: RefCell<ViewMode>,
    display_t: gtk4::Label,
    display_z: gtk4::Label,
    display_y: gtk4::Label,
    display_x: gtk4::Label,
    scientific_grid: gtk4::Grid,
    window: libadwaita::ApplicationWindow,
}

#[derive(Clone)]
pub struct AppController(Rc<AppControllerInner>);

impl AppController {
    #[must_use]
    pub fn new(
        display_t: gtk4::Label,
        display_z: gtk4::Label,
        display_y: gtk4::Label,
        display_x: gtk4::Label,
        scientific_grid: gtk4::Grid,
        window: libadwaita::ApplicationWindow,
    ) -> Self {
        let inner = AppControllerInner {
            engine: RefCell::new(Engine::new()),
            buffer: RefCell::new(String::new()),
            pending: RefCell::new(PendingState::None),
            view_mode: RefCell::new(ViewMode::Standard),
            display_t,
            display_z,
            display_y,
            display_x,
            scientific_grid,
            window,
        };
        let controller = Self(Rc::new(inner));
        controller.update_display();
        controller
    }

    /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra).
    pub fn update_display(&self) {
        let engine = self.0.engine.borrow();
        let buffer = self.0.buffer.borrow();
        let pending = *self.0.pending.borrow();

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
                    let x = buffer.clone();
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

        self.0.display_x.set_text(&text_x);
        self.0.display_y.set_text(&text_y);
        self.0.display_z.set_text(&text_z);
        self.0.display_t.set_text(&text_t);
    }

    /// Testo attualmente mostrato sul display nella riga X (per l'azione di copia negli appunti).
    #[must_use]
    pub fn current_display_text(&self) -> String {
        let pending = *self.0.pending.borrow();
        match pending {
            PendingState::Store => "STO _".to_string(),
            PendingState::Recall => "RCL _".to_string(),
            PendingState::None => {
                let buffer = self.0.buffer.borrow();
                if !buffer.is_empty() {
                    buffer.clone()
                } else if let Some(top) = self.0.engine.borrow().top() {
                    top.to_string()
                } else {
                    String::new()
                }
            }
        }
    }

    /// Gestione centralizzata dell'input (tasti a video e tastiera fisica).
    pub fn handle_action(&self, action: &str) {
        let mut pending = self.0.pending.borrow_mut();
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();

        // 1. Se siamo in attesa (STO o RCL), gestisci l'esito della macchina a stati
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
                    // Tasto non valido in attesa: annulla senza ulteriori azioni
                }
            }
            drop(pending);
            drop(engine);
            drop(buffer);
            self.update_display();
            return;
        }

        // 2. Azioni standard a riposo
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

        drop(pending);
        drop(engine);
        drop(buffer);
        self.update_display();
    }

    /// Se in attesa di un registro (STO/RCL), annulla l'attesa.
    pub fn handle_unmapped_key(&self) {
        let mut pending = self.0.pending.borrow_mut();
        if *pending != PendingState::None {
            *pending = PendingState::None;
            drop(pending);
            self.update_display();
        }
    }

    /// Incolla una linea nel motore con `eval_line`.
    pub fn paste_line(&self, text: &str) {
        let mut engine = self.0.engine.borrow_mut();
        let mut pending = self.0.pending.borrow_mut();
        *pending = PendingState::None;
        if let Err(err) = engine.eval_line(text) {
            eprintln!("rpn: {err}");
            return;
        }
        let mut buffer = self.0.buffer.borrow_mut();
        buffer.clear();
        drop(engine);
        drop(pending);
        drop(buffer);
        self.update_display();
    }

    /// Annulla l'ultima operazione nel motore.
    pub fn undo(&self) {
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();
        let mut pending = self.0.pending.borrow_mut();
        *pending = PendingState::None;
        buffer.clear();
        if !engine.undo() {
            eprintln!("niente da annullare");
        }
        drop(engine);
        drop(buffer);
        drop(pending);
        self.update_display();
    }

    /// Copia il testo corrente di X negli appunti di sistema.
    pub fn copy_to_clipboard(&self) {
        let text = self.current_display_text();
        if let Some(display) = gdk::Display::default() {
            display.clipboard().set_text(&text);
        }
    }

    /// Incolla il testo dagli appunti nel motore.
    pub fn paste_from_clipboard(&self) {
        if let Some(display) = gdk::Display::default() {
            let this = self.clone();
            display
                .clipboard()
                .read_text_async(None::<&gtk4::gio::Cancellable>, move |res| {
                    if let Ok(Some(text)) = res {
                        this.paste_line(&text);
                    }
                });
        }
    }

    /// Commuta la modalità di vista (standard/scientifica).
    pub fn toggle_scientific(&self) {
        let new_mode = self.0.view_mode.borrow().toggle();
        *self.0.view_mode.borrow_mut() = new_mode;
        let is_sci = new_mode.is_scientific();

        self.0.scientific_grid.set_visible(is_sci);
        let target_width = new_mode.window_width();
        self.0.window.set_default_size(target_width, WINDOW_HEIGHT);
    }
}

/// Crea un pulsante configurato con stile CSS, dimensioni e tooltip.
fn create_button(
    spec: &ButtonSpec,
    controller: &AppController,
    extra_class: Option<&str>,
) -> gtk4::Button {
    let button = gtk4::Button::with_label(spec.title);
    button.set_tooltip_text(Some(spec.tooltip));
    button.add_css_class("calc-btn");

    if spec.is_orange {
        button.add_css_class("orange-btn");
    }

    if let Some(cls) = extra_class {
        button.add_css_class(cls);
    }

    let font_class = match spec.font_size as i32 {
        24 => "font-24",
        20 => "font-20",
        18 => "font-18",
        13 => "font-13",
        12 => "font-12",
        _ => "font-18",
    };
    button.add_css_class(font_class);

    let ctrl = controller.clone();
    let title = spec.title;
    button.connect_clicked(move |_| {
        ctrl.handle_action(title);
    });

    button
}

/// Costruisce l'interfaccia dell'applicazione all'interno della finestra.
pub fn build_ui(app: &libadwaita::Application) -> libadwaita::ApplicationWindow {
    // Inizializza il provider CSS per l'intero display
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(CSS_DATA);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let window = libadwaita::ApplicationWindow::builder()
        .application(app)
        .title("RPN")
        .default_width(WINDOW_WIDTH_STANDARD)
        .default_height(WINDOW_HEIGHT)
        .resizable(false)
        .build();

    let main_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    main_box.add_css_class("main-container");

    // 1. Barra superiore con pulsante toggle "sci" a destra (36x36, y in alto)
    let top_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    top_bar.set_margin_top(12);
    top_bar.set_margin_bottom(8);
    top_bar.set_margin_end(16);
    top_bar.set_halign(gtk4::Align::End);

    let toggle_spec = toggle_button_spec();
    let toggle_btn = gtk4::Button::with_label(toggle_spec.title);
    toggle_btn.set_tooltip_text(Some(toggle_spec.tooltip));
    toggle_btn.add_css_class("calc-btn");
    toggle_btn.add_css_class("toggle-btn");
    toggle_btn.add_css_class("font-13");
    toggle_btn.set_size_request(36, 36);
    top_bar.append(&toggle_btn);
    main_box.append(&top_bar);

    // 2. Display a 4 righe (T in alto, Z, Y, X in basso), font monospazio 22px, allineato a destra
    let display_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    display_box.add_css_class("display-box");

    let create_row = || {
        let label = gtk4::Label::new(None);
        label.set_xalign(1.0);
        label.set_halign(gtk4::Align::End);
        label.set_hexpand(true);
        label.set_size_request(-1, 31);
        label.add_css_class("display-label");
        label
    };

    let display_t = create_row();
    let display_z = create_row();
    let display_y = create_row();
    let display_x = create_row();

    let create_sep = || {
        let sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
        sep.add_css_class("display-separator");
        sep
    };

    display_box.append(&display_t);
    display_box.append(&create_sep());
    display_box.append(&display_z);
    display_box.append(&create_sep());
    display_box.append(&display_y);
    display_box.append(&create_sep());
    display_box.append(&display_x);
    main_box.append(&display_box);

    // 3. Griglia dei tasti scientifici (2 colonne x 5 righe, bottoni 76x76, spaziatura 8)
    let scientific_grid = gtk4::Grid::new();
    scientific_grid.set_column_spacing(8);
    scientific_grid.set_row_spacing(8);
    scientific_grid.set_visible(false); // Inizialmente nascosta nella vista standard

    // Controller
    let controller = AppController::new(
        display_t,
        display_z,
        display_y,
        display_x,
        scientific_grid.clone(),
        window.clone(),
    );

    // Collega l'azione del commutatore scientifico
    let ctrl_for_toggle = controller.clone();
    toggle_btn.connect_clicked(move |_| {
        ctrl_for_toggle.toggle_scientific();
    });

    // Popola la griglia scientifica
    let sci_specs = scientific_button_specs();
    for (idx, spec) in sci_specs.iter().enumerate() {
        let col = (idx % 2) as i32;
        let row = (idx / 2) as i32;
        let btn = create_button(spec, &controller, Some("sci-btn"));
        btn.set_size_request(76, 76);
        scientific_grid.attach(&btn, col, row, 1, 1);
    }

    // 4. Riga delle 7 capsule (40x28, spaziatura 8, allineata sopra il tastierino)
    let capsule_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    capsule_box.set_margin_bottom(8);
    capsule_box.set_margin_end(16);
    capsule_box.set_halign(gtk4::Align::End);

    let cap_specs = capsule_button_specs();
    for spec in &cap_specs {
        let btn = create_button(spec, &controller, Some("capsule-btn"));
        btn.set_size_request(40, 28);
        capsule_box.append(&btn);
    }
    main_box.append(&capsule_box);

    // 5. Griglia del tastierino base (4 colonne x 5 righe, bottoni 76x76, spaziatura 8, margini 16)
    let keypad_grid = gtk4::Grid::new();
    keypad_grid.set_column_spacing(8);
    keypad_grid.set_row_spacing(8);

    let kp_specs = keypad_button_specs();
    for (idx, spec) in kp_specs.iter().enumerate() {
        let col = (idx % 4) as i32;
        let row = (idx / 4) as i32;
        let btn = create_button(spec, &controller, None);
        btn.set_size_request(76, 76);
        keypad_grid.attach(&btn, col, row, 1, 1);
    }

    // Contenitore inferiore per pannello scientifico + tastierino standard
    let bottom_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bottom_box.set_margin_start(16);
    bottom_box.set_margin_end(16);
    bottom_box.set_margin_bottom(16);
    bottom_box.set_halign(gtk4::Align::End);

    bottom_box.append(&scientific_grid);
    bottom_box.append(&keypad_grid);
    main_box.append(&bottom_box);

    window.set_content(Some(&main_box));

    // 6. Controller per eventi da tastiera
    setup_keyboard_events(&window, &controller);

    if std::env::var("RPN_SCIENTIFIC").is_ok() {
        controller.toggle_scientific();
    }

    window
}

/// Configura l'ascolto della tastiera per mappare gli input fisici alle azioni.
fn setup_keyboard_events(window: &libadwaita::ApplicationWindow, controller: &AppController) {
    let key_controller = gtk4::EventControllerKey::new();
    let ctrl = controller.clone();

    key_controller.connect_key_pressed(move |_ctrl_key, key, _keycode, state| {
        let is_ctrl = state.contains(gdk::ModifierType::CONTROL_MASK)
            || state.contains(gdk::ModifierType::SUPER_MASK);
        let is_alt = state.contains(gdk::ModifierType::ALT_MASK);

        // Scorciatoie con Ctrl (o Cmd su macOS)
        if is_ctrl {
            match key {
                gdk::Key::z | gdk::Key::Z => {
                    ctrl.undo();
                    return glib::Propagation::Stop;
                }
                gdk::Key::c | gdk::Key::C => {
                    ctrl.copy_to_clipboard();
                    return glib::Propagation::Stop;
                }
                gdk::Key::v | gdk::Key::V => {
                    ctrl.paste_from_clipboard();
                    return glib::Propagation::Stop;
                }
                gdk::Key::k | gdk::Key::K => {
                    ctrl.toggle_scientific();
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            }
        }

        // Scorciatoie con Alt / Option (scientifico e registri)
        if is_alt {
            if let Some(name) = key.name()
                && let Some(action) = option_key_to_action(name.as_str())
            {
                ctrl.handle_action(action);
                return glib::Propagation::Stop;
            }
            if let Some(c) = key.to_unicode() {
                let s = c.to_string();
                if let Some(action) = option_key_to_action(&s) {
                    ctrl.handle_action(action);
                    return glib::Propagation::Stop;
                }
            }
            ctrl.handle_unmapped_key();
            return glib::Propagation::Proceed;
        }

        // Tasti speciali e tastierino numerico
        let action_opt = match key {
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter => Some("enter"),
            gdk::Key::BackSpace => Some("⌫"),
            gdk::Key::Escape => Some("C"),
            gdk::Key::KP_Add => Some("+"),
            gdk::Key::KP_Subtract => Some("−"),
            gdk::Key::KP_Multiply => Some("×"),
            gdk::Key::KP_Divide => Some("÷"),
            gdk::Key::KP_Decimal => Some("."),
            gdk::Key::KP_0 => Some("0"),
            gdk::Key::KP_1 => Some("1"),
            gdk::Key::KP_2 => Some("2"),
            gdk::Key::KP_3 => Some("3"),
            gdk::Key::KP_4 => Some("4"),
            gdk::Key::KP_5 => Some("5"),
            gdk::Key::KP_6 => Some("6"),
            gdk::Key::KP_7 => Some("7"),
            gdk::Key::KP_8 => Some("8"),
            gdk::Key::KP_9 => Some("9"),
            _ => {
                if let Some(c) = key.to_unicode() {
                    let s = c.to_string();
                    key_to_action(&s)
                } else {
                    None
                }
            }
        };

        if let Some(action) = action_opt {
            ctrl.handle_action(action);
            glib::Propagation::Stop
        } else {
            ctrl.handle_unmapped_key();
            glib::Propagation::Proceed
        }
    });

    window.add_controller(key_controller);
}

/// Esegue il dump della finestra su file PNG.
pub fn dump_window_to_png(
    window: &libadwaita::ApplicationWindow,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let paintable = gtk4::WidgetPaintable::new(Some(window));
    let snapshot = gtk4::Snapshot::new();
    let width = window.width() as f64;
    let height = window.height() as f64;

    // Riempie il rettangolo di sfondo con il colore scuro #1e1e1e per garantire solidità e contrasto
    let rect = gtk4::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let bg_color = gdk::RGBA::new(0.12, 0.12, 0.12, 1.0);
    snapshot.append_color(&bg_color, &rect);

    paintable.snapshot(&snapshot, width, height);

    let node = snapshot
        .to_node()
        .ok_or("impossibile ottenere render node dallo snapshot")?;
    let native = window
        .native()
        .ok_or("nessun native widget per la finestra")?;
    let renderer = native.renderer().ok_or("nessun renderer disponibile")?;
    let texture = renderer.render_texture(&node, Some(&rect));
    texture.save_to_png(path)?;
    Ok(())
}
