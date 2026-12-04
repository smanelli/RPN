//! Costruzione dell'interfaccia grafica GTK4 / libadwaita e gestione degli eventi.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita::prelude::*;
use rpn_core::{AngleMode, Base, Command, Engine, NumberMode, Value, format_value};

use crate::spec::{
    ButtonSpec, PendingOutcome, PendingState, ViewMode, action_to_op, angle_button_spec,
    base_button_specs, bit_op_button_specs, bit_row_specs, capsule_button_specs, hex_button_specs,
    key_to_action, keypad_button_specs, option_key_to_action, scientific_button_specs_level,
    second_button_spec, toggle_button_spec,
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

/* Tasto 2º (76x28, 13px font) */
button.calc-btn.second-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 12px;
    min-width: 76px;
    min-height: 28px;
}

/* Commutatore angolare Deg/Rad (44x24, 11px font) */
button.calc-btn.angle-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 8px;
    min-width: 44px;
    min-height: 24px;
}

/* Tasti basi numeriche (118x28, 13px font) */
button.calc-btn.base-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 10px;
    min-width: 118px;
    min-height: 28px;
}

/* Pulsanti parola a 64 bit (6x44, 9px font) */
button.calc-btn.bit-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 2px;
    min-width: 6px;
    min-height: 44px;
    padding: 0;
    margin: 0;
}

button.calc-btn.bit-btn label {
    font-size: 9px;
    padding: 0;
    margin: 0;
}

/* Pulsanti operazioni bit (76x42, 14px font) */
button.calc-btn.bit-op-btn {
    min-width: 76px;
    min-height: 42px;
    border-radius: 12px;
}

/* Tasti esadecimali A-F (76x76, 24px font) */
button.calc-btn.hex-btn {
    min-width: 76px;
    min-height: 76px;
    border-radius: 12px;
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

button.calc-btn.font-16 label {
    font-size: 16px;
}

button.calc-btn.font-14 label {
    font-size: 14px;
}

button.calc-btn.font-13 label {
    font-size: 13px;
}

button.calc-btn.font-12 label {
    font-size: 12px;
}

button.calc-btn.font-11 label {
    font-size: 11px;
}

button.calc-btn.font-9 label {
    font-size: 9px;
}
"#;

pub struct UiWidgets {
    pub display_t: gtk4::Label,
    pub display_z: gtk4::Label,
    pub display_y: gtk4::Label,
    pub display_x: gtk4::Label,
    pub angle_button: gtk4::Button,
    pub toggle_button: gtk4::Button,
    pub second_button: gtk4::Button,
    pub scientific_buttons: Vec<gtk4::Button>,
    pub programmer_base_buttons: Vec<gtk4::Button>,
    pub programmer_bit_buttons: Vec<gtk4::Button>,
    pub scientific_grid: gtk4::Grid,
    pub programmer_box: gtk4::Box,
    pub programmer_mid_box: gtk4::Box,
}

struct AppControllerInner {
    engine: RefCell<Engine>,
    buffer: RefCell<String>,
    pending: RefCell<PendingState>,
    view_mode: RefCell<ViewMode>,
    second_function: RefCell<bool>,
    display_t: gtk4::Label,
    display_z: gtk4::Label,
    display_y: gtk4::Label,
    display_x: gtk4::Label,
    angle_button: gtk4::Button,
    toggle_button: gtk4::Button,
    second_button: gtk4::Button,
    scientific_buttons: RefCell<Vec<gtk4::Button>>,
    programmer_base_buttons: RefCell<Vec<gtk4::Button>>,
    programmer_bit_buttons: RefCell<Vec<gtk4::Button>>,
    scientific_grid: gtk4::Grid,
    programmer_box: gtk4::Box,
    programmer_mid_box: gtk4::Box,
    window: libadwaita::ApplicationWindow,
}

#[derive(Clone)]
pub struct AppController(Rc<AppControllerInner>);

impl AppController {
    #[must_use]
    pub fn new(
        initial_view: ViewMode,
        widgets: UiWidgets,
        window: libadwaita::ApplicationWindow,
    ) -> Self {
        let mut engine = Engine::new();
        if initial_view == ViewMode::Programmer {
            engine.set_number_mode(NumberMode::Integer);
            engine.set_base(Base::Hex);
        } else if initial_view == ViewMode::Scientific {
            engine.set_angle_mode(AngleMode::Deg);
        }

        let inner = AppControllerInner {
            engine: RefCell::new(engine),
            buffer: RefCell::new(String::new()),
            pending: RefCell::new(PendingState::None),
            view_mode: RefCell::new(initial_view),
            second_function: RefCell::new(false),
            display_t: widgets.display_t,
            display_z: widgets.display_z,
            display_y: widgets.display_y,
            display_x: widgets.display_x,
            angle_button: widgets.angle_button,
            toggle_button: widgets.toggle_button,
            second_button: widgets.second_button,
            scientific_buttons: RefCell::new(widgets.scientific_buttons),
            programmer_base_buttons: RefCell::new(widgets.programmer_base_buttons),
            programmer_bit_buttons: RefCell::new(widgets.programmer_bit_buttons),
            scientific_grid: widgets.scientific_grid,
            programmer_box: widgets.programmer_box,
            programmer_mid_box: widgets.programmer_mid_box,
            window,
        };
        let controller = Self(Rc::new(inner));
        controller.apply_view_visibility(initial_view);
        controller.update_display();
        controller
    }

    #[must_use]
    pub fn view_mode(&self) -> ViewMode {
        *self.0.view_mode.borrow()
    }

    /// Applica la visibilità dei widget per la modalità selezionata.
    fn apply_view_visibility(&self, mode: ViewMode) {
        let is_sci = mode.is_scientific();
        let is_prog = mode.is_programmer();

        self.0.scientific_grid.set_visible(is_sci);
        self.0.second_button.set_visible(is_sci);
        self.0.angle_button.set_visible(is_sci);

        self.0.programmer_box.set_visible(is_prog);
        self.0.programmer_mid_box.set_visible(is_prog);

        let toggle_spec = toggle_button_spec(mode);
        self.0.toggle_button.set_label(toggle_spec.title);
        self.0
            .toggle_button
            .set_tooltip_text(Some(toggle_spec.tooltip));
    }

    /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra) e i widget attivi.
    pub fn update_display(&self) {
        let engine = self.0.engine.borrow();
        let buffer = self.0.buffer.borrow();
        let pending = *self.0.pending.borrow();
        let base = engine.base();

        let stack = engine.stack();
        let len = stack.len();

        let (text_x, text_y, text_z, text_t) = match pending {
            PendingState::Store => {
                let x = "STO _".to_string();
                let y = if len >= 1 {
                    format_value(&stack[len - 1], base)
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    format_value(&stack[len - 2], base)
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    format_value(&stack[len - 3], base)
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::Recall => {
                let x = "RCL _".to_string();
                let y = if len >= 1 {
                    format_value(&stack[len - 1], base)
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    format_value(&stack[len - 2], base)
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    format_value(&stack[len - 3], base)
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::None => {
                if !buffer.is_empty() {
                    let x = buffer.clone();
                    let (y, z, t) = if engine.lift_enabled() {
                        let y = if len >= 1 {
                            format_value(&stack[len - 1], base)
                        } else {
                            String::new()
                        };
                        let z = if len >= 2 {
                            format_value(&stack[len - 2], base)
                        } else {
                            String::new()
                        };
                        let t = if len >= 3 {
                            format_value(&stack[len - 3], base)
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    } else {
                        let y = if len >= 2 {
                            format_value(&stack[len - 2], base)
                        } else {
                            String::new()
                        };
                        let z = if len >= 3 {
                            format_value(&stack[len - 3], base)
                        } else {
                            String::new()
                        };
                        let t = if len >= 4 {
                            format_value(&stack[len - 4], base)
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    };
                    (x, y, z, t)
                } else {
                    let x = if len >= 1 {
                        format_value(&stack[len - 1], base)
                    } else {
                        String::new()
                    };
                    let y = if len >= 2 {
                        format_value(&stack[len - 2], base)
                    } else {
                        String::new()
                    };
                    let z = if len >= 3 {
                        format_value(&stack[len - 3], base)
                    } else {
                        String::new()
                    };
                    let t = if len >= 4 {
                        format_value(&stack[len - 4], base)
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

        // Aggiorna commutatore gradi/radianti
        let is_deg = engine.angle_mode() == AngleMode::Deg;
        let angle_spec = angle_button_spec(is_deg);
        self.0.angle_button.set_label(angle_spec.title);
        self.0
            .angle_button
            .set_tooltip_text(Some(angle_spec.tooltip));

        // Aggiorna evidenziazione tasti base
        let base_buttons = self.0.programmer_base_buttons.borrow();
        for btn in base_buttons.iter() {
            let is_active = matches!(
                (btn.label().as_deref(), base),
                (Some("HEX"), Base::Hex)
                    | (Some("DEC"), Base::Dec)
                    | (Some("OCT"), Base::Oct)
                    | (Some("BIN"), Base::Bin)
            );
            if is_active {
                btn.add_css_class("orange-btn");
            } else {
                btn.remove_css_class("orange-btn");
            }
        }

        // Aggiorna parola a 64 bit (MSB 63 a LSB 0)
        let int_val_opt = match engine.top() {
            Some(Value::Int(i)) => Some(i as u64),
            _ => None,
        };
        let bit_buttons = self.0.programmer_bit_buttons.borrow();
        for (idx, btn) in bit_buttons.iter().enumerate() {
            let bit = 63 - idx;
            let is_one = if let Some(val) = int_val_opt {
                (val >> bit) & 1 == 1
            } else {
                false
            };
            if is_one {
                btn.set_label("1");
                btn.add_css_class("orange-btn");
            } else {
                btn.set_label("0");
                btn.remove_css_class("orange-btn");
            }
        }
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
                    format_value(&top, self.0.engine.borrow().base())
                } else {
                    String::new()
                }
            }
        }
    }

    /// Gestione click su uno dei 64 bit: inverte il bit se la cima è intera.
    pub fn handle_bit_click(&self, bit: u8) {
        let mut engine = self.0.engine.borrow_mut();
        if let Some(Value::Int(_)) = engine.top()
            && let Err(err) = engine.apply_command(Command::ToggleBit(bit))
        {
            eprintln!("rpn: {err}");
        }
        drop(engine);
        self.update_display();
    }

    /// Gestione click sui selettori di base (HEX, DEC, OCT, BIN).
    pub fn handle_base_action(&self, base_name: &str) {
        let mut engine = self.0.engine.borrow_mut();
        let base = match base_name {
            "HEX" => Base::Hex,
            "DEC" => Base::Dec,
            "OCT" => Base::Oct,
            "BIN" => Base::Bin,
            _ => return,
        };
        engine.set_base(base);
        drop(engine);
        self.update_display();
    }

    /// Commuta la seconda funzione (2º) per i tasti scientifici.
    pub fn toggle_second_function(&self) {
        let new_state = !*self.0.second_function.borrow();
        *self.0.second_function.borrow_mut() = new_state;

        if new_state {
            self.0.second_button.add_css_class("orange-btn");
        } else {
            self.0.second_button.remove_css_class("orange-btn");
        }

        let specs = scientific_button_specs_level(new_state);
        let sci_btns = self.0.scientific_buttons.borrow();
        for (idx, btn) in sci_btns.iter().enumerate() {
            if idx < specs.len() {
                let spec = &specs[idx];
                btn.set_label(spec.title);
                btn.set_tooltip_text(Some(spec.tooltip));
            }
        }
    }

    /// Commuta l'unità angolare tra gradi (Deg) e radianti (Rad).
    pub fn toggle_angle_mode(&self) {
        {
            let mut engine = self.0.engine.borrow_mut();
            let current = engine.angle_mode();
            let next = match current {
                AngleMode::Rad => AngleMode::Deg,
                AngleMode::Deg => AngleMode::Rad,
                _ => AngleMode::Deg,
            };
            engine.set_angle_mode(next);
        }
        self.update_display();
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
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "A" | "B" | "D" | "E"
            | "F" | "," | "." => {
                buffer.push_str(action);
            }
            "C_hex" => {
                buffer.push('C');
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
                drop(pending);
                drop(engine);
                drop(buffer);
                self.toggle_second_function();
                return;
            }
            "deg_rad_toggle" | "Deg" | "Rad" => {
                drop(pending);
                drop(engine);
                drop(buffer);
                self.toggle_angle_mode();
                return;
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

    /// Commuta ciclicamente la modalità di vista: Base -> Scientifica -> Programmatore -> Base.
    pub fn toggle_view(&self) {
        let prev_mode = *self.0.view_mode.borrow();
        let new_mode = prev_mode.cycle();
        *self.0.view_mode.borrow_mut() = new_mode;

        // Commutazione di stato del motore rpn-core
        {
            let mut engine = self.0.engine.borrow_mut();
            if new_mode == ViewMode::Programmer {
                engine.set_number_mode(NumberMode::Integer);
                engine.set_base(Base::Hex);
            } else if prev_mode == ViewMode::Programmer {
                engine.set_number_mode(NumberMode::Real);
                engine.set_base(Base::Dec);
            }

            if new_mode == ViewMode::Scientific {
                engine.set_angle_mode(AngleMode::Deg);
            }
        }

        self.apply_view_visibility(new_mode);
        self.0
            .window
            .set_default_size(new_mode.window_width(), new_mode.window_height());
        self.update_display();
    }

    /// Alias per toggle_view per compatibilità.
    #[allow(dead_code)]
    pub fn toggle_scientific(&self) {
        self.toggle_view();
    }
}

/// Crea un pulsante configurato con stile CSS, dimensioni, tooltip e action opzionale sovrascritta.
fn create_button_with_action(
    spec: &ButtonSpec,
    controller: &AppController,
    extra_class: Option<&str>,
    action_override: Option<&'static str>,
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
        16 => "font-16",
        14 => "font-14",
        13 => "font-13",
        12 => "font-12",
        11 => "font-11",
        9 => "font-9",
        _ => "font-18",
    };
    button.add_css_class(font_class);

    let ctrl = controller.clone();
    let action_name = action_override.unwrap_or(spec.title);
    button.connect_clicked(move |_| {
        ctrl.handle_action(action_name);
    });

    button
}

/// Crea un pulsante configurato standard con la sua azione coincidente con spec.title.
fn create_button(
    spec: &ButtonSpec,
    controller: &AppController,
    extra_class: Option<&str>,
) -> gtk4::Button {
    create_button_with_action(spec, controller, extra_class, None)
}

/// Costruisce l'interfaccia dell'applicazione all'interno della finestra.
pub fn build_ui(
    app: &libadwaita::Application,
    initial_view: ViewMode,
) -> (libadwaita::ApplicationWindow, AppController) {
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
        .default_width(initial_view.window_width())
        .default_height(initial_view.window_height())
        .resizable(false)
        .build();

    let main_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    main_box.add_css_class("main-container");

    // 1. Barra superiore con pulsante toggle ciclico a destra (36x36)
    let top_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    top_bar.set_margin_top(12);
    top_bar.set_margin_bottom(8);
    top_bar.set_margin_end(16);
    top_bar.set_halign(gtk4::Align::End);

    let toggle_spec = toggle_button_spec(initial_view);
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

    let angle_spec = angle_button_spec(true);
    let angle_button = gtk4::Button::with_label(angle_spec.title);
    angle_button.set_tooltip_text(Some(angle_spec.tooltip));
    angle_button.add_css_class("calc-btn");
    angle_button.add_css_class("angle-btn");
    angle_button.add_css_class("font-11");
    angle_button.set_size_request(44, 24);
    angle_button.set_valign(gtk4::Align::Center);
    angle_button.set_visible(false);

    let display_x_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    display_x_row.append(&angle_button);
    display_x_row.append(&display_x);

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
    display_box.append(&display_x_row);
    main_box.append(&display_box);

    // 3. Contenitore intermedio programmatore: basi numeriche e parola a 64 bit
    let programmer_mid_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    programmer_mid_box.set_visible(false);

    // Basi numeriche: HEX, DEC, OCT, BIN (118x28 ciascuno)
    let bases_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bases_box.set_margin_start(16);
    bases_box.set_margin_end(16);
    bases_box.set_margin_bottom(8);
    bases_box.set_halign(gtk4::Align::Fill);

    let mut programmer_base_buttons = Vec::with_capacity(4);
    for spec in &base_button_specs() {
        let btn = gtk4::Button::with_label(spec.title);
        btn.set_tooltip_text(Some(spec.tooltip));
        btn.add_css_class("calc-btn");
        btn.add_css_class("base-btn");
        btn.add_css_class("font-13");
        btn.set_size_request(118, 28);
        btn.set_hexpand(true);
        bases_box.append(&btn);
        programmer_base_buttons.push(btn);
    }
    programmer_mid_box.append(&bases_box);

    // Parola a 64 bit: 8 byte da 8 bit ciascuno (pulsanti 6x44)
    let bits_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bits_box.set_margin_start(16);
    bits_box.set_margin_end(16);
    bits_box.set_margin_bottom(12);
    bits_box.set_halign(gtk4::Align::Center);

    let bit_specs = bit_row_specs();
    let mut programmer_bit_buttons = Vec::with_capacity(64);

    for byte_idx in 0..8 {
        let byte_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 1);
        for bit_in_byte in 0..8 {
            let spec_idx = byte_idx * 8 + bit_in_byte;
            let spec = &bit_specs[spec_idx];
            let btn = gtk4::Button::with_label(spec.title);
            btn.set_tooltip_text(Some(spec.tooltip));
            btn.add_css_class("calc-btn");
            btn.add_css_class("bit-btn");
            btn.add_css_class("font-9");
            btn.set_size_request(6, 44);
            byte_box.append(&btn);
            programmer_bit_buttons.push(btn);
        }
        bits_box.append(&byte_box);
    }
    programmer_mid_box.append(&bits_box);
    main_box.append(&programmer_mid_box);

    // 4. Griglia scientifica (2 colonne x 6 righe, bottoni 76x76, spaziatura 8)
    let scientific_grid = gtk4::Grid::new();
    scientific_grid.set_column_spacing(8);
    scientific_grid.set_row_spacing(8);
    scientific_grid.set_visible(false);

    // 5. Tasto seconda funzione (2º, 76x28, sopra la colonna scientifica)
    let sec_spec = second_button_spec(false);
    let second_button = gtk4::Button::with_label(sec_spec.title);
    second_button.set_tooltip_text(Some(sec_spec.tooltip));
    second_button.add_css_class("calc-btn");
    second_button.add_css_class("second-btn");
    second_button.add_css_class("font-13");
    second_button.set_size_request(76, 28);
    second_button.set_visible(false);

    // 6. Contenitore programmatore inferiore: 9 bit ops (col 0) + 6 hex keys A-F (col 1)
    let programmer_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    programmer_box.set_visible(false);

    let bit_op_box = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    bit_op_box.set_valign(gtk4::Align::End);

    let hex_grid = gtk4::Grid::new();
    hex_grid.set_column_spacing(8);
    hex_grid.set_row_spacing(8);
    hex_grid.set_valign(gtk4::Align::End);

    programmer_box.append(&bit_op_box);
    programmer_box.append(&hex_grid);

    let widgets = UiWidgets {
        display_t,
        display_z,
        display_y,
        display_x,
        angle_button: angle_button.clone(),
        toggle_button: toggle_btn.clone(),
        second_button: second_button.clone(),
        scientific_buttons: Vec::new(),
        programmer_base_buttons: programmer_base_buttons.clone(),
        programmer_bit_buttons: programmer_bit_buttons.clone(),
        scientific_grid: scientific_grid.clone(),
        programmer_box: programmer_box.clone(),
        programmer_mid_box: programmer_mid_box.clone(),
    };

    let controller = AppController::new(initial_view, widgets, window.clone());

    // Collega l'azione del commutatore di vista
    let ctrl_for_toggle = controller.clone();
    toggle_btn.connect_clicked(move |_| {
        ctrl_for_toggle.toggle_view();
    });

    // Collega l'azione del commutatore di unità angolare Deg/Rad
    let ctrl_for_angle = controller.clone();
    angle_button.connect_clicked(move |_| {
        ctrl_for_angle.toggle_angle_mode();
    });

    // Collega l'azione del tasto seconda funzione (2º)
    let ctrl_for_sec = controller.clone();
    second_button.connect_clicked(move |_| {
        ctrl_for_sec.toggle_second_function();
    });

    // Collega i 4 selettori di base
    for btn in &programmer_base_buttons {
        let ctrl = controller.clone();
        let base_name = btn.label().unwrap_or_default().to_string();
        btn.connect_clicked(move |_| {
            ctrl.handle_base_action(&base_name);
        });
    }

    // Collega i 64 pulsanti bit (0 è bit 63, 63 è bit 0)
    for (idx, btn) in programmer_bit_buttons.iter().enumerate() {
        let ctrl = controller.clone();
        let bit = (63 - idx) as u8;
        btn.connect_clicked(move |_| {
            ctrl.handle_bit_click(bit);
        });
    }

    // Popola la griglia scientifica (2 colonne x 6 righe, bottoni 76x76)
    let sci_specs = scientific_button_specs_level(false);
    let mut created_sci_buttons = Vec::with_capacity(12);
    for (idx, spec) in sci_specs.iter().enumerate() {
        let col = if idx < 6 { 0 } else { 1 };
        let row = (idx % 6) as i32;
        let btn = create_button(spec, &controller, Some("sci-btn"));
        btn.set_size_request(76, 76);
        scientific_grid.attach(&btn, col, row, 1, 1);
        created_sci_buttons.push(btn);
    }
    *controller.0.scientific_buttons.borrow_mut() = created_sci_buttons;

    // Popola le operazioni sui bit in colonna 0 (9 bottoni, 76x42)
    for spec in &bit_op_button_specs() {
        let btn = create_button(spec, &controller, Some("bit-op-btn"));
        btn.set_size_request(76, 42);
        bit_op_box.append(&btn);
    }

    // Popola i 6 tasti esadecimali A-F in colonna 1 (1 colonna x 6 righe, 76x76)
    for (idx, spec) in hex_button_specs().iter().enumerate() {
        let action_override = if spec.title == "C" {
            Some("C_hex")
        } else {
            None
        };
        let btn = create_button_with_action(spec, &controller, Some("hex-btn"), action_override);
        btn.set_size_request(76, 76);
        hex_grid.attach(&btn, 0, idx as i32, 1, 1);
    }

    // 7. Riga delle capsule (40x28, spaziatura 8) con tasto 2º a sinistra
    let capsule_area = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    capsule_area.set_margin_start(16);
    capsule_area.set_margin_end(16);
    capsule_area.set_margin_bottom(12);

    capsule_area.append(&second_button);

    let capsule_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    capsule_box.set_halign(gtk4::Align::End);
    capsule_box.set_hexpand(true);

    let cap_specs = capsule_button_specs();
    for spec in &cap_specs {
        let btn = create_button(spec, &controller, Some("capsule-btn"));
        btn.set_size_request(40, 28);
        capsule_box.append(&btn);
    }
    capsule_area.append(&capsule_box);
    main_box.append(&capsule_area);

    // 8. Griglia del tastierino base (4 colonne x 5 righe, bottoni 76x76, spaziatura 8)
    let keypad_grid = gtk4::Grid::new();
    keypad_grid.set_column_spacing(8);
    keypad_grid.set_row_spacing(8);
    keypad_grid.set_valign(gtk4::Align::End);

    let kp_specs = keypad_button_specs();
    for (idx, spec) in kp_specs.iter().enumerate() {
        let col = (idx % 4) as i32;
        let row = (idx / 4) as i32;
        let btn = create_button(spec, &controller, None);
        btn.set_size_request(76, 76);
        keypad_grid.attach(&btn, col, row, 1, 1);
    }

    // Contenitore inferiore: scientific_grid / programmer_box + keypad_grid
    let bottom_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bottom_box.set_margin_start(16);
    bottom_box.set_margin_end(16);
    bottom_box.set_margin_bottom(16);
    bottom_box.set_halign(gtk4::Align::End);

    bottom_box.append(&scientific_grid);
    bottom_box.append(&programmer_box);
    bottom_box.append(&keypad_grid);
    main_box.append(&bottom_box);

    window.set_content(Some(&main_box));

    // 9. Controller per eventi da tastiera
    setup_keyboard_events(&window, &controller);

    (window, controller)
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
                    ctrl.toggle_view();
                    return glib::Propagation::Stop;
                }
                _ => return glib::Propagation::Proceed,
            }
        }

        // Scorciatoie con Alt / Option (scientifico e registri)
        if is_alt {
            let key_str = if let Some(name) = key.name() {
                name.to_string()
            } else if let Some(c) = key.to_unicode() {
                c.to_string()
            } else {
                String::new()
            };

            if let Some(action) = option_key_to_action(&key_str) {
                ctrl.handle_action(action);
                return glib::Propagation::Stop;
            }
            ctrl.handle_unmapped_key();
            return glib::Propagation::Proceed;
        }

        // Tasti esadecimali A-F in modalità programmatore
        if ctrl.view_mode() == ViewMode::Programmer {
            match key {
                gdk::Key::a | gdk::Key::A => {
                    ctrl.handle_action("A");
                    return glib::Propagation::Stop;
                }
                gdk::Key::b | gdk::Key::B => {
                    ctrl.handle_action("B");
                    return glib::Propagation::Stop;
                }
                gdk::Key::c | gdk::Key::C => {
                    ctrl.handle_action("C_hex");
                    return glib::Propagation::Stop;
                }
                gdk::Key::d | gdk::Key::D => {
                    ctrl.handle_action("D");
                    return glib::Propagation::Stop;
                }
                gdk::Key::e | gdk::Key::E => {
                    ctrl.handle_action("E");
                    return glib::Propagation::Stop;
                }
                gdk::Key::f | gdk::Key::F => {
                    ctrl.handle_action("F");
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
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

    // Riempie il rettangolo di sfondo con il colore scuro #1e1e1e (30/255) per solidità e contrasto
    let rect = gtk4::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let bg_color = gdk::RGBA::new(30.0 / 255.0, 30.0 / 255.0, 30.0 / 255.0, 1.0);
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
