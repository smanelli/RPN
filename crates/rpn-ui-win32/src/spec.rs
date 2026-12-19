//! Specifiche dei controlli, geometrie e macchina a stati per la UI Win32.
//!
//! Questo modulo adotta le definizioni canoniche di `rpn-layout` ed è eseguibile
//! ed esaminabile in modalità headless in qualsiasi ambiente, inclusa la CI senza display.

#![allow(dead_code)]

pub use rpn_layout::*;

use rpn_core::{AngleMode, Base, Command, DisplayStyle, Engine, NumberMode, Op, Value};

// Costanti geometriche convertite in i32 per uso nativo con l'API Win32
pub const WINDOW_WIDTH_STANDARD_I32: i32 = WINDOW_WIDTH_STANDARD as i32;
pub const WINDOW_WIDTH_SCIENTIFIC_I32: i32 = WINDOW_WIDTH_SCIENTIFIC as i32;
pub const WINDOW_WIDTH_PROGRAMMER_I32: i32 = WINDOW_WIDTH_PROGRAMMER as i32;
pub const WINDOW_HEIGHT_STANDARD_I32: i32 = WINDOW_HEIGHT_STANDARD as i32;
pub const WINDOW_HEIGHT_SCIENTIFIC_I32: i32 = WINDOW_HEIGHT_SCIENTIFIC as i32;
pub const WINDOW_HEIGHT_PROGRAMMER_I32: i32 = WINDOW_HEIGHT_PROGRAMMER as i32;

/// Costante di disegno per il corpo del font del messaggio d'errore nella fascia (Fase 9e3).
pub const WIN32_FONT_SIZE_ERROR_NOTICE: f32 = FONT_SIZE_ERROR_NOTICE;

/// Costante di disegno per l'altezza del rettangolo del messaggio d'errore nella fascia (Fase 9e3).
pub const WIN32_ERROR_NOTICE_RECT_HEIGHT: f32 = ERROR_NOTICE_BOX_HEIGHT;

/// Restituisce la dimensione (larghezza, altezza) dell'area cliente in pixel per ciascuna vista.
#[must_use]
pub const fn window_dimensions_for_view(mode: ViewMode) -> (i32, i32) {
    match mode {
        ViewMode::Standard => (WINDOW_WIDTH_STANDARD_I32, WINDOW_HEIGHT_STANDARD_I32),
        ViewMode::Scientific => (WINDOW_WIDTH_SCIENTIFIC_I32, WINDOW_HEIGHT_SCIENTIFIC_I32),
        ViewMode::Programmer => (WINDOW_WIDTH_PROGRAMMER_I32, WINDOW_HEIGHT_PROGRAMMER_I32),
    }
}

/// Prefissi identificativi delle 4 righe del display dall'alto in basso (T:, Z:, Y:, X:).
#[allow(dead_code)]
pub const DISPLAY_ROW_PREFIXES: [&str; 4] = ["T:", "Z:", "Y:", "X:"];

/// Converte la coordinata Y dal sistema con origine in basso a sinistra (convenzione macOS/rpn-layout)
/// al sistema Win32 con origine in alto a sinistra.
#[inline]
#[must_use]
pub const fn to_win_y(window_height: f64, y: f64, height: f64) -> i32 {
    (window_height - y - height) as i32
}

/// Converte la coordinata X in i32 per Win32.
#[allow(dead_code)]
#[inline]
#[must_use]
pub const fn to_win_x(x: f64) -> i32 {
    x as i32
}

/// Calcola il fattore di scala DPI rispetto alla risoluzione standard di 96 DPI.
#[inline]
#[must_use]
pub fn dpi_scale_factor(dpi: u32) -> f64 {
    dpi as f64 / 96.0
}

/// Converte una coordinata o dimensione espressa in DIP (Device Independent Pixels)
/// nei corrispondenti pixel fisici in base al DPI effettivo.
#[inline]
#[must_use]
pub fn scale_dip(value: f64, dpi: u32) -> i32 {
    (value * dpi_scale_factor(dpi)).round() as i32
}

/// Restituisce la dimensione scalata (larghezza, altezza) dell'area cliente in pixel
/// per una determinata modalità di visualizzazione, un valore DPI e un fattore di scala dell'app.
#[must_use]
pub fn scaled_window_dimensions_for_view_and_scale(
    mode: ViewMode,
    dpi: u32,
    scale: Scale,
) -> (i32, i32) {
    let (w, h) = window_size_for_view(mode, scale);
    (scale_dip(w, dpi), scale_dip(h, dpi))
}

/// Restituisce la dimensione scalata (larghezza, altezza) dell'area cliente in pixel
/// per una determinata modalità di visualizzazione e un valore DPI.
#[must_use]
pub fn scaled_window_dimensions_for_view(mode: ViewMode, dpi: u32) -> (i32, i32) {
    scaled_window_dimensions_for_view_and_scale(mode, dpi, Scale::ONE)
}

/// Restituisce la dimensione (larghezza, altezza) dell'area cliente in DIP per ciascuna vista e fattore di scala.
#[must_use]
pub fn window_dimensions_for_view_scaled(mode: ViewMode, scale: Scale) -> (f64, f64) {
    window_size_for_view(mode, scale)
}

/// Converte la coordinata Y dal sistema con origine in basso a sinistra (DIP)
/// al sistema Win32 con origine in alto a sinistra (pixel fisici scalati).
#[inline]
#[must_use]
pub fn to_win_y_dpi(win_height: i32, y: f64, height: f64, dpi: u32) -> i32 {
    win_height - scale_dip(y, dpi) - scale_dip(height, dpi)
}

/// Converte la coordinata X in pixel fisici scalati per Win32.
#[inline]
#[must_use]
pub fn to_win_x_dpi(x: f64, dpi: u32) -> i32 {
    scale_dip(x, dpi)
}

/// Modificatori della tastiera (Alt, Shift, Ctrl) per la traduzione dei tasti.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    pub is_alt: bool,
    pub is_shift: bool,
    pub is_ctrl: bool,
}

/// Risolve un carattere tradotto o un codice di controllo nell'azione canonica
/// della calcolatrice RPN, tenendo conto dei modificatori e della vista attiva.
#[must_use]
pub fn translate_char_to_action(
    ch: char,
    modifiers: KeyModifiers,
    view_mode: ViewMode,
) -> Option<&'static str> {
    // 1. Se è premuto Alt (equivalente ad Option su macOS): usa option_key_to_action
    if modifiers.is_alt {
        let mut s = String::with_capacity(4);
        s.push(ch);
        if let Some(action) = rpn_layout::option_key_to_action(&s) {
            return Some(action);
        }
        let lower = ch.to_ascii_lowercase();
        if lower != ch {
            s.clear();
            s.push(lower);
            if let Some(action) = rpn_layout::option_key_to_action(&s) {
                return Some(action);
            }
        }
        return None;
    }

    // 2. In vista Programmatore, i tasti A-F inseriscono cifre esadecimali
    if view_mode == ViewMode::Programmer {
        match ch {
            'a' | 'A' => return Some("A"),
            'b' | 'B' => return Some("B"),
            'c' | 'C' => return Some("C_hex"),
            'd' | 'D' => return Some("D"),
            'e' | 'E' => return Some("E"),
            'f' | 'F' => return Some("F"),
            _ => {}
        }
    }

    // 3. Tasti di controllo, clear, fattoriale e mappatura standard
    match ch {
        '\r' | '\n' | '\u{3}' | '=' => Some("Enter"),
        '\u{8}' | '\u{7f}' => Some("⌫"),
        '\u{1b}' => Some("Clear"),
        'c' => Some("Clear"), // 'c' minuscolo pulisce (clear) in Standard/Scientifica
        '!' => Some("!"),     // Fattoriale (con Shift su tastiera italiana: Shift+1)
        _ => {
            let mut s = String::with_capacity(4);
            s.push(ch);
            rpn_layout::key_to_action(&s)
        }
    }
}

/// Stato di attesa per i comandi con argomento (STO, STO+op e RCL) in due tempi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingState {
    None,
    Store,
    StoreOp(Op),
    Recall,
}

/// Esito della pressione di un tasto durante l'attesa di un registro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingOutcome {
    Execute(Command),
    CancelAndClear,
    CancelAndIgnore,
    Continue,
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
                "+" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Add))),
                "-" | "−" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Sub))),
                "*" | "×" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Mul))),
                "/" | "÷" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Div))),
                "C" | "Clear" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
            },
            PendingState::StoreOp(op) => match action {
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    let reg = (action.as_bytes()[0] - b'0') as usize;
                    Some((
                        PendingOutcome::Execute(Command::StoreOp { op, register: reg }),
                        PendingState::None,
                    ))
                }
                "C" | "Clear" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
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
                "C" | "Clear" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
            },
        }
    }
}

/// Calcola il testo delle 4 righe del display (X, Y, Z, T) a partire dallo stato dell'engine,
/// del buffer e del pending state. Non formatta numeri a mano: usa esclusivamente il motore (`engine.format_value`).
#[must_use]
pub fn compute_display_rows(
    engine: &Engine,
    buffer: &str,
    pending: PendingState,
) -> (String, String, String, String) {
    let stack = engine.stack();
    let len = stack.len();

    match pending {
        PendingState::Store => {
            let x = "STO _".to_string();
            let y = if len >= 1 {
                engine.format_value(&stack[len - 1])
            } else {
                String::new()
            };
            let z = if len >= 2 {
                engine.format_value(&stack[len - 2])
            } else {
                String::new()
            };
            let t = if len >= 3 {
                engine.format_value(&stack[len - 3])
            } else {
                String::new()
            };
            (x, y, z, t)
        }
        PendingState::StoreOp(op) => {
            let sym = match op {
                Op::Add => "+",
                Op::Sub => "−",
                Op::Mul => "×",
                Op::Div => "÷",
                _ => "",
            };
            let x = format!("STO {sym} _");
            let y = if len >= 1 {
                engine.format_value(&stack[len - 1])
            } else {
                String::new()
            };
            let z = if len >= 2 {
                engine.format_value(&stack[len - 2])
            } else {
                String::new()
            };
            let t = if len >= 3 {
                engine.format_value(&stack[len - 3])
            } else {
                String::new()
            };
            (x, y, z, t)
        }
        PendingState::Recall => {
            let x = "RCL _".to_string();
            let y = if len >= 1 {
                engine.format_value(&stack[len - 1])
            } else {
                String::new()
            };
            let z = if len >= 2 {
                engine.format_value(&stack[len - 2])
            } else {
                String::new()
            };
            let t = if len >= 3 {
                engine.format_value(&stack[len - 3])
            } else {
                String::new()
            };
            (x, y, z, t)
        }
        PendingState::None => {
            let entry_disp = engine.entry_display();
            let effective_buf = entry_disp.as_deref().unwrap_or(buffer);
            if !effective_buf.is_empty() {
                let x = effective_buf.to_string();
                let (y, z, t) = if engine.lift_enabled() {
                    let y = if len >= 1 {
                        engine.format_value(&stack[len - 1])
                    } else {
                        String::new()
                    };
                    let z = if len >= 2 {
                        engine.format_value(&stack[len - 2])
                    } else {
                        String::new()
                    };
                    let t = if len >= 3 {
                        engine.format_value(&stack[len - 3])
                    } else {
                        String::new()
                    };
                    (y, z, t)
                } else {
                    let y = if len >= 2 {
                        engine.format_value(&stack[len - 2])
                    } else {
                        String::new()
                    };
                    let z = if len >= 3 {
                        engine.format_value(&stack[len - 3])
                    } else {
                        String::new()
                    };
                    let t = if len >= 4 {
                        engine.format_value(&stack[len - 4])
                    } else {
                        String::new()
                    };
                    (y, z, t)
                };
                (x, y, z, t)
            } else {
                let x = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    engine.format_value(&Value::Real(0.0))
                };
                let y = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let z = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                let t = if len >= 4 {
                    engine.format_value(&stack[len - 4])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
        }
    }
}

/// Risolve le etichette per il rendering di un tasto Win32 facendo il giro della tavola di layout `rpn-layout`.
///
/// Per qualsiasi tasto della tastiera che possiede una seconda funzione nella tavola condivisa
/// (`secondary_label.is_some()`), restituisce `(primary_label, Some(secondary_label))`,
/// garantendo che entrambe le funzioni siano presenti e visibili contemporaneamente
/// (modello bivalente a due livelli, come per i tasti scientifici con coppie inverse).
///
/// Per i tasti monovalenti restituisce `(primary_label, None)`.
#[allow(dead_code)]
#[must_use]
pub fn button_display_labels(key_title: &str) -> (&str, Option<&'static str>) {
    // Giro della tavola di layout: cerca la voce corrispondente nel catalogo standard
    if let Some(entry) = rpn_layout::CATALOG_STANDARD
        .iter()
        .find(|entry| entry.primary_label == key_title)
    {
        return (entry.primary_label, entry.secondary_label);
    }
    // Giro del catalogo scientifico per i tasti specifici
    if let Some(entry) = rpn_layout::CATALOG_SCIENTIFIC
        .iter()
        .find(|entry| entry.primary_label == key_title)
    {
        return (entry.primary_label, entry.secondary_label);
    }
    (key_title, None)
}

/// Restituisce la coppia `(Option<etichetta_secondaria>, Option<azione_secondaria>)` per un titolo di tasto,
/// ricavata dal giro della tavola di layout `rpn-layout`.
#[must_use]
pub fn button_dual_info_for_title(key_title: &str) -> (Option<&'static str>, Option<&'static str>) {
    if let Some(entry) = rpn_layout::CATALOG_STANDARD
        .iter()
        .find(|entry| entry.primary_label == key_title)
        && let Some((sec_label, sec_action)) = entry.secondary()
    {
        return (Some(sec_label), Some(sec_action.as_action_str()));
    }
    (None, None)
}

/// Specifica per una voce del menu conversioni.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionMenuItemSpec {
    pub label: String,
    pub index: u16,
    pub op: Op,
}

/// Specifica per un sottomenu di famiglia di conversioni.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionFamilyMenuSpec {
    pub family_name: String,
    pub items: Vec<ConversionMenuItemSpec>,
}

/// Specifica per una voce del menu costanti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantMenuItemSpec {
    pub label: String,
    pub index: u16,
    pub op: Op,
}

/// Elemento interattivo disegnato sulla superficie della finestra Win32.
///
/// Rappresenta qualsiasi tasto, capsula o commutatore presente nell'area tastiera,
/// con geometria condivisa, ruolo semantico per la tavolozza e azioni primaria/secondaria.
#[derive(Debug, Clone, PartialEq)]
pub struct InteractiveKey {
    /// Identificativo univoco del tasto nella vista
    pub id: &'static str,
    /// Specifica geometrica condivisa da rpn-layout (x, y, width, height, title, is_orange, font_size)
    pub spec: ButtonSpec,
    /// Ruolo semantico secondo rpn_layout::design (Digit, Operator, Second, Capsule, Clear, Scientific, ProgrammerBase, ProgrammerBit, Toggle, Angle)
    pub role: KeyRole,
    /// Azione primaria eseguita alla pressione
    pub primary_action: Action,
    /// Etichetta secondaria (per tasti bivalenti e scientifici), se presente
    pub secondary_label: Option<&'static str>,
    /// Azione secondaria (eseguita se il tasto 2º è armato), se presente
    pub secondary_action: Option<Action>,
}

impl InteractiveKey {
    /// Risolve l'azione effettiva da eseguire tenendo conto dello stato di armamento del tasto 2º.
    #[must_use]
    pub fn resolved_action(&self, is_second: bool) -> Action {
        if is_second && let Some(sec) = self.secondary_action {
            return sec;
        }
        self.primary_action
    }

    /// Restituisce una copia dell'elemento interattivo con la specifica geometrica scalata per `scale`.
    #[must_use]
    pub fn scaled(mut self, scale: Scale) -> Self {
        self.spec = self.spec.scaled(scale);
        self
    }

    /// Restituisce il rettangolo geometrico del tasto (`Rect`).
    #[must_use]
    pub const fn rect(&self) -> Rect {
        self.spec.rect()
    }

    /// Restituisce il rettangolo del tasto in coordinate Win32 DIP (origine in alto a sinistra).
    #[must_use]
    pub fn win_rect_dip(&self, window_height: f64) -> Rect {
        Rect::new(
            self.spec.x,
            window_height - self.spec.y - self.spec.height,
            self.spec.width,
            self.spec.height,
        )
    }

    /// Calcola il centro del tasto in coordinate logiche DIP Win32 (origine in alto a sinistra).
    #[must_use]
    pub fn center_win_dip(&self, window_height: f64) -> (f64, f64) {
        let cx = self.spec.x + self.spec.width / 2.0;
        let cy = window_height - self.spec.y - self.spec.height / 2.0;
        (cx, cy)
    }

    /// Verifica se il punto logico Win32 (x_dip, y_win_dip) cade all'interno del rettangolo del tasto.
    #[must_use]
    pub fn contains_dip(&self, window_height: f64, x_dip: f64, y_win_dip: f64) -> bool {
        let top = window_height - self.spec.y - self.spec.height;
        let bottom = top + self.spec.height;
        let left = self.spec.x;
        let right = left + self.spec.width;
        x_dip >= left && x_dip < right && y_win_dip >= top && y_win_dip < bottom
    }
}

/// Controller headless della calcolatrice RPN per la piattaforma Win32.
///
/// Incapsula il motore matematico (`rpn_core::Engine`), il buffer di digitazione corrente,
/// lo stato di attesa per comandi con argomento (`PendingState`), la vista attiva (`ViewMode`)
/// e lo stato di armamento della seconda funzione (`is_second`).
///
/// Garantisce la totale invarianza di comportamento con le interfacce macOS e GTK,
/// permettendo l'esecuzione della suite di test su qualsiasi piattaforma senza display.
#[derive(Debug, Clone, PartialEq)]
pub struct Win32Controller {
    pub engine: Engine,
    pub buffer: String,
    pub pending: PendingState,
    pub view_mode: ViewMode,
    pub is_second: bool,
    pub auto_save_registers: bool,
    pub error_message: Option<String>,
    pub scale: Scale,
}

impl Default for Win32Controller {
    fn default() -> Self {
        Self::new(
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        )
    }
}

/// Verifica se un'azione proviene da una voce di menu e quindi non deve consumare l'armamento
/// one-shot del tasto 2º (fase 9z3).
///
/// Le sole voci di menu che passano dall'imbuto dei tasti sono le conversioni gradi/ore del menu
/// *Formato* (`→HMS`, `→H`) e l'*Annulla*: **Aspetto, Formato, Conversioni, Costanti e Angolo hanno
/// metodi propri** (`set_angle_mode`, `toggle_appearance`, `handle_conversion`…) e non arrivano qui,
/// quindi non serve escluderli. Il tasto `2º` e' escluso a parte, e il cambio di vista disarma per
/// conto suo.
#[must_use]
pub fn is_menu_action(action: &str) -> bool {
    matches!(
        action,
        "→HMS" | "->HMS" | "hms" | "HMS" | "→H" | "->H" | "undo" | "Annulla"
    )
}

impl Win32Controller {
    #[must_use]
    pub fn new(
        view_mode: ViewMode,
        angle_mode: AngleMode,
        base: Base,
        display_style: DisplayStyle,
    ) -> Self {
        let mut engine = Engine::new();
        engine.set_angle_mode(angle_mode);
        engine.set_display_style(display_style);
        engine.set_base(base);
        if view_mode == ViewMode::Programmer {
            engine.set_number_mode(NumberMode::Integer);
        } else {
            engine.set_number_mode(NumberMode::Real);
        }
        Self {
            engine,
            buffer: String::new(),
            pending: PendingState::None,
            view_mode,
            is_second: false,
            auto_save_registers: false,
            error_message: None,
            scale: Scale::new(crate::prefs::load_pref_scale()),
        }
    }

    /// Imposta la scala geometrica della UI.
    pub fn set_scale(&mut self, scale: Scale) {
        self.scale = scale;
    }

    /// Simula la ricezione dell'evento WM_EXITSIZEMOVE salvando la scala nelle preferenze.
    pub fn handle_exit_size_move(&self) {
        crate::prefs::save_pref_scale(self.scale.factor());
    }

    /// Indica se l'indicatore di memoria M deve essere visualizzato sul display (quando il registro 0 non è zero).
    #[must_use]
    pub fn is_memory_indicator_visible(&self) -> bool {
        self.engine.register(0).is_some_and(|v| !v.is_zero())
    }

    /// Se il buffer contiene cifre o il motore ha una digitazione attiva, finalizza il valore nell'engine.
    /// Restituisce l'eventuale errore di finalizzazione (es. esponente fuori portata).
    #[must_use]
    pub fn push_number(&mut self) -> Option<String> {
        let err = self.engine.finalize_entry().err().map(|e| e.to_string());
        self.buffer = self.engine.entry_display().unwrap_or_default();
        err
    }

    /// Gestione centralizzata dell'input per stringa di azione.
    pub fn handle_action(&mut self, action_str: &str) {
        let regs_before = *self.engine.registers();
        self.handle_action_internal(action_str);
        if self.auto_save_registers && regs_before != *self.engine.registers() {
            crate::prefs::save_pref_registers(*self.engine.registers());
        }
    }

    fn handle_action_internal(&mut self, action_str: &str) {
        let mut action_error = None;

        // 1. Pending state (STO / RCL)
        if let Some((outcome, next_state)) = self.pending.handle_key(action_str) {
            self.pending = next_state;
            match outcome {
                PendingOutcome::Execute(cmd) => {
                    if let Err(err) = self.engine.apply_command(cmd) {
                        action_error = Some(err.to_string());
                    }
                }
                PendingOutcome::CancelAndClear => {
                    self.engine.clear();
                }
                PendingOutcome::CancelAndIgnore | PendingOutcome::Continue => {}
            }
            self.error_message = action_error;
            self.buffer = self.engine.entry_display().unwrap_or_default();
            if action_str != "2º" && !is_menu_action(action_str) {
                self.is_second = false;
            }
            return;
        }

        // 2. Azioni standard a riposo (nessuna attesa)
        match action_str {
            "1" => {
                if self.is_second {
                    if let Err(err) = self.engine.apply(Op::Pi) {
                        action_error = Some(err.to_string());
                    }
                } else {
                    self.engine.entry_digit('1');
                }
            }
            "2" => {
                if self.is_second {
                    if let Err(err) = self.engine.apply(Op::E) {
                        action_error = Some(err.to_string());
                    }
                } else {
                    self.engine.entry_digit('2');
                }
            }
            "0" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                if let Some(ch) = action_str.chars().next() {
                    self.engine.entry_digit(ch);
                }
            }
            "A" | "B" | "D" | "E" | "F" => {
                if self.engine.base() == Base::Hex
                    && let Some(ch) = action_str.chars().next()
                {
                    self.engine.entry_digit(ch);
                }
            }
            "C_hex" => {
                if self.engine.base() == Base::Hex {
                    self.engine.entry_digit('C');
                }
            }
            "," | "." => {
                self.engine.entry_comma();
            }
            "+/−" | "neg" => {
                if self.engine.digit_entry().is_empty() {
                    if let Err(err) = self.engine.apply(Op::Neg) {
                        action_error = Some(err.to_string());
                    }
                } else {
                    self.engine.entry_toggle_sign();
                }
            }
            "EE" | "ee" | "Exp" | "exp" => {
                self.engine.entry_ee();
            }
            "enter" | "Enter" | "ENTER↑" => {
                if let Err(err) = self.engine.apply(Op::Enter) {
                    action_error = Some(err.to_string());
                }
            }
            "C" | "Clear" => {
                // Un colpo solo: svuota cifre digitate e pila.
                self.engine.clear();
            }
            "⌫" | "Backspace" => {
                if self.is_second {
                    if let Err(err) = self.engine.apply(Op::ClearX) {
                        action_error = Some(err.to_string());
                    }
                } else if !self.engine.digit_entry().is_empty() {
                    self.engine.entry_backspace();
                } else if let Err(err) = self.engine.apply(Op::ClearX) {
                    action_error = Some(err.to_string());
                }
            }
            "CLX" | "clx" | "CLx" => {
                if let Err(err) = self.engine.apply(Op::ClearX) {
                    action_error = Some(err.to_string());
                }
            }
            "STO" => {
                if let Err(err) = self.engine.finalize_entry() {
                    action_error = Some(err.to_string());
                } else {
                    self.pending = PendingState::Store;
                }
            }
            "RCL" => {
                if let Err(err) = self.engine.finalize_entry() {
                    action_error = Some(err.to_string());
                } else {
                    self.pending = PendingState::Recall;
                }
            }
            "MS" => {
                if let Err(err) = self.engine.apply_command(rpn_core::Command::Store(0)) {
                    action_error = Some(err.to_string());
                }
            }
            "MR" => {
                if let Err(err) = self.engine.apply_command(rpn_core::Command::Recall(0)) {
                    action_error = Some(err.to_string());
                }
            }
            "M+" => {
                if let Err(err) = self.engine.apply_command(rpn_core::Command::StoreOp {
                    op: Op::Add,
                    register: 0,
                }) {
                    action_error = Some(err.to_string());
                }
            }
            "M\u{2212}" | "M-" => {
                if let Err(err) = self.engine.apply_command(rpn_core::Command::StoreOp {
                    op: Op::Sub,
                    register: 0,
                }) {
                    action_error = Some(err.to_string());
                }
            }
            "2º" => {
                self.is_second = !self.is_second;
            }
            "deg_rad_toggle" | "Deg" | "Rad" | "Grad" => {
                self.toggle_angle_mode();
            }
            "toggle_view" | "view_toggle" => {
                self.cycle_view();
            }
            _ => {
                if let Some(op) = action_to_op(action_str)
                    && let Err(err) = self.engine.apply(op)
                {
                    action_error = Some(err.to_string());
                }
            }
        }

        self.error_message = action_error;
        self.buffer = self.engine.entry_display().unwrap_or_default();

        if action_str != "2º" && !is_menu_action(action_str) {
            self.is_second = false;
        }
    }

    /// Esecuzione dell'azione di un tasto interattivo (`InteractiveKey`).
    pub fn execute_key(&mut self, key: &InteractiveKey) {
        match key.role {
            KeyRole::Toggle => {
                self.cycle_view();
            }
            KeyRole::Second => {
                self.is_second = !self.is_second;
            }
            KeyRole::Angle => {
                // Il tasto dell'angolo NON consuma l'armamento del 2º: e' un tasto di modalita',
                // come il commutatore di vista, e su macOS e GTK e' cablato a `toggle_angle_mode`
                // diretto, fuori dall'imbuto dei tasti (verificato: 9z3).
                self.toggle_angle_mode();
            }
            KeyRole::ProgrammerBase => {
                if let Action::SetBase(base) = key.primary_action {
                    self.set_base(base);
                }
            }
            KeyRole::ProgrammerBit => {
                if let Action::ToggleBit(bit) = key.primary_action {
                    self.toggle_bit(bit);
                }
            }
            _ => {
                let action_to_run = if self.is_second {
                    if let Some(sec) = key.secondary_action {
                        sec.as_action_str()
                    } else {
                        key.primary_action.as_action_str()
                    }
                } else {
                    key.primary_action.as_action_str()
                };

                self.handle_action(action_to_run);
            }
        }
    }

    pub fn set_view_mode(&mut self, new_mode: ViewMode) {
        self.view_mode = new_mode;
        self.is_second = false;
        self.error_message = self.push_number();
        if new_mode == ViewMode::Programmer {
            self.engine.set_number_mode(NumberMode::Integer);
            let prefs = crate::prefs::load_preferences();
            self.engine.set_base(prefs.programmer_base);
        } else {
            self.engine.set_number_mode(NumberMode::Real);
            self.engine.set_base(Base::Dec);
        }
    }

    pub fn switch_view(&mut self, new_mode: ViewMode) {
        self.set_view_mode(new_mode);
    }

    pub fn cycle_view(&mut self) -> ViewMode {
        let next = self.view_mode.cycle();
        self.switch_view(next);
        next
    }

    pub fn toggle_angle_mode(&mut self) -> AngleMode {
        let next = rpn_layout::cycle::next_angle_mode(self.engine.angle_mode());
        self.engine.set_angle_mode(next);
        next
    }

    pub fn set_angle_mode(&mut self, mode: AngleMode) {
        self.engine.set_angle_mode(mode);
    }

    pub fn set_base(&mut self, base: Base) {
        self.error_message = self.push_number();
        self.engine.set_base(base);
    }

    pub fn toggle_bit(&mut self, bit: u8) {
        let push_err = self.push_number();
        let mut action_error = push_err;
        if action_error.is_none()
            && let Some(Value::Int(_)) = self.engine.top()
            && let Err(err) = self.engine.apply_command(Command::ToggleBit(bit))
        {
            action_error = Some(err.to_string());
        }
        self.error_message = action_error;
    }

    pub fn toggle_second_function(&mut self) -> bool {
        self.is_second = !self.is_second;
        self.is_second
    }

    pub fn apply_conversion(&mut self, index: u16) {
        let push_err = self.push_number();
        self.error_message = if push_err.is_some() {
            push_err
        } else {
            match self.engine.apply(Op::Conv(index)) {
                Ok(_) => None,
                Err(err) => Some(err.to_string()),
            }
        };
    }

    pub fn apply_constant(&mut self, index: u16) {
        let push_err = self.push_number();
        self.error_message = if push_err.is_some() {
            push_err
        } else {
            match self.engine.apply(Op::Const(index)) {
                Ok(_) => None,
                Err(err) => Some(err.to_string()),
            }
        };
    }

    pub fn undo(&mut self) -> bool {
        self.pending = PendingState::None;
        self.buffer.clear();
        self.error_message = None;
        let regs_before = *self.engine.registers();
        let ok = self.engine.undo();
        if self.auto_save_registers && regs_before != *self.engine.registers() {
            crate::prefs::save_pref_registers(*self.engine.registers());
        }
        ok
    }

    #[must_use]
    pub fn error_message(&self) -> Option<&str> {
        self.error_message.as_deref()
    }

    #[must_use]
    pub fn fascia_text(&self) -> String {
        if let Some(ref err) = self.error_message {
            err.clone()
        } else {
            let count = self.engine.stack().len();
            let stack_str = format!("STACK: {count}");
            if let Some(indicator) = self.engine.display_style().indicator_label() {
                format!("{indicator}  {stack_str}")
            } else {
                stack_str
            }
        }
    }

    #[must_use]
    pub fn display_rows(&self) -> (String, String, String, String) {
        compute_display_rows(&self.engine, &self.buffer, self.pending)
    }

    #[must_use]
    pub fn current_display_text(&self) -> String {
        let (x, _, _, _) = self.display_rows();
        x
    }
}

/// Calcola il valore a 64 bit da visualizzare nella barra dei bit della vista programmatore.
///
/// Legge prioritariamente il buffer di digitazione interpretato nella base corrente;
/// se il buffer è vuoto ricade sul valore intero in cima alla pila.
#[must_use]
pub fn bit_value_for_display(controller: &Win32Controller) -> Option<u64> {
    controller.engine.programmer_bit_value().or_else(|| {
        rpn_core::int_value_for_bits(
            &controller.buffer,
            controller.engine.base(),
            controller.engine.top().as_ref(),
        )
    })
}

/// Restituisce l'elenco completo e ordinato di tutti i tasti interattivi presenti sulla superficie per una vista e un fattore di scala.
#[must_use]
pub fn interactive_keys_for_view_scaled(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
    scale: Scale,
) -> Vec<InteractiveKey> {
    interactive_keys_for_view_1x(view, angle_mode)
        .into_iter()
        .map(|k| k.scaled(scale))
        .collect()
}

/// Restituisce l'elenco completo e ordinato di tutti i tasti interattivi presenti sulla superficie per una vista a scala 1x.
#[must_use]
pub fn interactive_keys_for_view(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
) -> Vec<InteractiveKey> {
    interactive_keys_for_view_scaled(view, angle_mode, Scale::ONE)
}

fn interactive_keys_for_view_1x(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
) -> Vec<InteractiveKey> {
    let mut keys = Vec::new();

    match view {
        ViewMode::Standard => {
            // 1. Tasti tastierino standard (25 tasti: 4 colonne base + 5ª colonna)
            let specs = keypad_button_specs_for_mode(ViewMode::Standard);
            for spec in specs {
                // Cerca la voce nel catalogo standard
                let cat_entry = CATALOG_STANDARD
                    .iter()
                    .find(|e| e.primary_label == spec.title);

                let (id, primary_action, secondary_label, secondary_action) =
                    if let Some(entry) = cat_entry {
                        (
                            entry.id,
                            entry.primary_action,
                            entry.secondary_label,
                            entry.secondary_action,
                        )
                    } else {
                        (spec.title, Action::Backspace, None, None)
                    };

                let role = role_for_button(spec.title, spec.is_orange);
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role,
                    primary_action,
                    secondary_label,
                    secondary_action,
                });
            }

            // 2. Capsule stack (5 capsule: x⇄y, LSTx, drop, STO, RCL)
            let cap_specs = capsule_button_specs(false);
            for spec in cap_specs {
                let cat_entry = CATALOG_STANDARD
                    .iter()
                    .find(|e| e.primary_label == spec.title);
                let (id, action) = if let Some(e) = cat_entry {
                    (e.id, e.primary_action)
                } else {
                    ("capsule", Action::Op(Op::Swap))
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Capsule,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 2b. Tasti memoria (4 tasti: MS, MR, M+, M−)
            let mem_specs = memory_button_specs_for_mode(view);
            for spec in mem_specs {
                let cat_entry = CATALOG_STANDARD
                    .iter()
                    .find(|e| e.primary_label == spec.title);
                let (id, action) = if let Some(e) = cat_entry {
                    (e.id, e.primary_action)
                } else {
                    ("mem", Action::MemoryStore)
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Capsule,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 3. Commutatore vista (Std)
            let toggle = toggle_button_spec(view);
            keys.push(InteractiveKey {
                id: "toggle_view",
                spec: toggle,
                role: KeyRole::Toggle,
                primary_action: Action::ToggleView,
                secondary_label: None,
                secondary_action: None,
            });

            // 4. Seconda funzione (2º)
            let second = second_button_spec_for_mode(view);
            keys.push(InteractiveKey {
                id: "second",
                spec: second,
                role: KeyRole::Second,
                primary_action: Action::ToggleSecond,
                secondary_label: None,
                secondary_action: None,
            });

            // 5. Commutatore unità angolare (deg / rad / grad)
            let angle = angle_button_spec_for_mode(view, angle_mode);
            keys.push(InteractiveKey {
                id: "angle_toggle",
                spec: angle,
                role: KeyRole::Angle,
                primary_action: Action::ToggleAngle,
                secondary_label: None,
                secondary_action: None,
            });
        }
        ViewMode::Scientific => {
            // 1. Tasti tastierino scientifico (25 tasti: 6 colonne, Fase 9n)
            let specs = keypad_button_specs_for_mode(ViewMode::Scientific);
            for spec in specs {
                let cat_entry = CATALOG_SCIENTIFIC
                    .iter()
                    .find(|e| e.primary_label == spec.title);

                let (id, primary_action, secondary_label, secondary_action) =
                    if let Some(entry) = cat_entry {
                        (
                            entry.id,
                            entry.primary_action,
                            entry.secondary_label,
                            entry.secondary_action,
                        )
                    } else {
                        (spec.title, Action::Backspace, None, None)
                    };

                let role = role_for_button(spec.title, spec.is_orange);
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role,
                    primary_action,
                    secondary_label,
                    secondary_action,
                });
            }

            // 2. Capsule stack (5 capsule)
            let cap_specs = capsule_button_specs_for_mode(view);
            for spec in cap_specs {
                let cat_entry = CATALOG_SCIENTIFIC
                    .iter()
                    .find(|e| e.primary_label == spec.title);
                let (id, action) = if let Some(e) = cat_entry {
                    (e.id, e.primary_action)
                } else {
                    ("capsule", Action::Op(Op::Swap))
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Capsule,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 2b. Tasti memoria (4 tasti: MS, MR, M+, M−)
            let mem_specs = memory_button_specs_for_mode(view);
            for spec in mem_specs {
                let cat_entry = CATALOG_SCIENTIFIC
                    .iter()
                    .find(|e| e.primary_label == spec.title);
                let (id, action) = if let Some(e) = cat_entry {
                    (e.id, e.primary_action)
                } else {
                    ("mem", Action::MemoryStore)
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Capsule,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 3. Tasti scientifici (12 coppie inverse)
            let sci_specs = scientific_button_specs();
            for (idx, spec) in sci_specs.into_iter().enumerate() {
                let pair = &INVERSE_PAIRS[idx];
                keys.push(InteractiveKey {
                    id: pair.direct_label,
                    spec,
                    role: KeyRole::Scientific,
                    primary_action: pair.direct_action,
                    secondary_label: Some(pair.inverse_label),
                    secondary_action: Some(pair.inverse_action),
                });
            }

            // 4. Commutatore vista (Sci)
            let toggle = toggle_button_spec(view);
            keys.push(InteractiveKey {
                id: "toggle_view",
                spec: toggle,
                role: KeyRole::Toggle,
                primary_action: Action::ToggleView,
                secondary_label: None,
                secondary_action: None,
            });

            // 5. Seconda funzione (2º)
            let second = second_button_spec_for_mode(view);
            keys.push(InteractiveKey {
                id: "second",
                spec: second,
                role: KeyRole::Second,
                primary_action: Action::ToggleSecond,
                secondary_label: None,
                secondary_action: None,
            });

            // 6. Commutatore unità angolare (Deg / Rad / Grad)
            let angle = angle_button_spec_for_mode(view, angle_mode);
            keys.push(InteractiveKey {
                id: "angle_toggle",
                spec: angle,
                role: KeyRole::Angle,
                primary_action: Action::ToggleAngle,
                secondary_label: None,
                secondary_action: None,
            });
        }
        ViewMode::Programmer => {
            // 1. Tasti tastierino programmer (20 tasti: 4 colonne)
            let specs = keypad_button_specs_for_mode(ViewMode::Programmer);
            for spec in specs {
                let cat_entry = CATALOG_PROGRAMMER
                    .iter()
                    .find(|e| e.primary_label == spec.title);

                // La seconda etichetta viene dal catalogo, come nella vista Standard:
                // nel programmatore il tasto ⌫ e' bivalente (⌫ / CLX) dalla fase 9z, e
                // scrivere None qui lo lasciava senza la seconda funzione.
                let (id, primary_action, secondary_label, secondary_action) =
                    if let Some(entry) = cat_entry {
                        (
                            entry.id,
                            entry.primary_action,
                            entry.secondary_label,
                            entry.secondary_action,
                        )
                    } else {
                        (spec.title, Action::Backspace, None, None)
                    };

                let role = role_for_button(spec.title, spec.is_orange);
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role,
                    primary_action,
                    secondary_label,
                    secondary_action,
                });
            }

            // 2. Capsule stack (5 capsule)
            let cap_specs = capsule_button_specs_for_mode(view);
            for spec in cap_specs {
                let cat_entry = CATALOG_PROGRAMMER
                    .iter()
                    .find(|e| e.primary_label == spec.title);
                let (id, action) = if let Some(e) = cat_entry {
                    (e.id, e.primary_action)
                } else {
                    ("capsule", Action::Op(Op::Swap))
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Capsule,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 2b. Tasti memoria (4 tasti: MS, MR, M+, M−)
            let mem_specs = memory_button_specs_for_mode(view);
            for spec in mem_specs {
                let cat_entry = CATALOG_PROGRAMMER
                    .iter()
                    .find(|e| e.primary_label == spec.title);
                let (id, action) = if let Some(e) = cat_entry {
                    (e.id, e.primary_action)
                } else {
                    ("mem", Action::MemoryStore)
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Capsule,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 3. Tasti esadecimali A-F (6 tasti)
            let hex_specs = hex_button_specs();
            for (idx, spec) in hex_specs.into_iter().enumerate() {
                let digit = 10 + idx as u8;
                let id = match idx {
                    0 => "hex_a",
                    1 => "hex_b",
                    2 => "hex_c",
                    3 => "hex_d",
                    4 => "hex_e",
                    _ => "hex_f",
                };
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Digit,
                    primary_action: Action::Digit(digit),
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 4. Operazioni sui bit (9 tasti)
            let bit_op_specs = bit_op_button_specs();
            let bit_ops = [
                ("bit_not", Action::Op(Op::BitNot)),
                ("bit_and", Action::Op(Op::BitAnd)),
                ("bit_or", Action::Op(Op::BitOr)),
                ("bit_xor", Action::Op(Op::BitXor)),
                ("bit_shl", Action::Op(Op::Shl)),
                ("bit_shr", Action::Op(Op::Shr)),
                ("bit_rol", Action::Op(Op::RotateLeft)),
                ("bit_ror", Action::Op(Op::RotateRight)),
                ("bit_bswap", Action::Op(Op::ByteFlip)),
            ];
            for (idx, spec) in bit_op_specs.into_iter().enumerate() {
                let (id, action) = bit_ops[idx];
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::Operator,
                    primary_action: action,
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 5. Selettori base HEX, DEC, OCT, BIN (4 tasti)
            let base_specs = base_button_specs();
            let bases = [
                ("base_hex", rpn_core::Base::Hex),
                ("base_dec", rpn_core::Base::Dec),
                ("base_oct", rpn_core::Base::Oct),
                ("base_bin", rpn_core::Base::Bin),
            ];
            for (idx, spec) in base_specs.into_iter().enumerate() {
                let (id, base) = bases[idx];
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::ProgrammerBase,
                    primary_action: Action::SetBase(base),
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 6. Riga 64 bit (64 pulsanti individuali bit 63..0)
            let bit_specs = bit_row_specs();
            for (idx, spec) in bit_specs.into_iter().enumerate() {
                let bit = (63 - idx) as u8;
                let id = CATALOG_PROGRAMMER
                    .iter()
                    .find(|e| e.primary_action == Action::ToggleBit(bit))
                    .map(|e| e.id)
                    .unwrap_or("bit");
                keys.push(InteractiveKey {
                    id,
                    spec,
                    role: KeyRole::ProgrammerBit,
                    primary_action: Action::ToggleBit(bit),
                    secondary_label: None,
                    secondary_action: None,
                });
            }

            // 7. Commutatore vista (Prog)
            let toggle = toggle_button_spec(view);
            keys.push(InteractiveKey {
                id: "toggle_view",
                spec: toggle,
                role: KeyRole::Toggle,
                primary_action: Action::ToggleView,
                secondary_label: None,
                secondary_action: None,
            });

            // 8. Seconda funzione (2º) - presente ma inerte in programmatore
            let second = second_button_spec_for_mode(view);
            keys.push(InteractiveKey {
                id: "second",
                spec: second,
                role: KeyRole::Second,
                primary_action: Action::ToggleSecond,
                secondary_label: None,
                secondary_action: None,
            });

            // 9. Commutatore unità angolare (deg / rad / grad)
            let angle = angle_button_spec_for_mode(view, angle_mode);
            keys.push(InteractiveKey {
                id: "angle_toggle",
                spec: angle,
                role: KeyRole::Angle,
                primary_action: Action::ToggleAngle,
                secondary_label: None,
                secondary_action: None,
            });
        }
    }

    keys
}

/// Esegue l'hit-testing sulle coordinate logiche DIP (x_dip, y_win_dip con origine in alto a sinistra)
/// per una data modalità di visualizzazione e un fattore di scala.
///
/// Restituisce il tasto interattivo che contiene il punto, o `None` se il clic cade nello spazio vuoto o sul display.
#[must_use]
pub fn hit_test_dip_scaled(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
    scale: Scale,
    x_dip: f64,
    y_win_dip: f64,
) -> Option<InteractiveKey> {
    let win_h = window_height_for_view(view, scale);
    let keys = interactive_keys_for_view_scaled(view, angle_mode, scale);
    keys.into_iter()
        .find(|key| key.contains_dip(win_h, x_dip, y_win_dip))
}

/// Esegue l'hit-testing sulle coordinate logiche DIP (x_dip, y_win_dip con origine in alto a sinistra) a scala neutra 1x.
///
/// Restituisce il tasto interattivo che contiene il punto, o `None` se il clic cade nello spazio vuoto o sul display.
#[must_use]
pub fn hit_test_dip(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
    x_dip: f64,
    y_win_dip: f64,
) -> Option<InteractiveKey> {
    hit_test_dip_scaled(view, angle_mode, Scale::ONE, x_dip, y_win_dip)
}

/// Esegue l'hit-testing sulle coordinate fisiche in pixel per una data risoluzione DPI e un fattore di scala.
#[must_use]
pub fn hit_test_pixel_scaled(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
    scale: Scale,
    x_px: i32,
    y_px: i32,
    dpi: u32,
) -> Option<InteractiveKey> {
    let dpi_factor = dpi_scale_factor(dpi);
    let x_dip = x_px as f64 / dpi_factor;
    let y_dip = y_px as f64 / dpi_factor;
    hit_test_dip_scaled(view, angle_mode, scale, x_dip, y_dip)
}

/// Esegue l'hit-testing sulle coordinate fisiche in pixel per una data risoluzione DPI a scala neutra 1x.
#[must_use]
pub fn hit_test_pixel(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
    x_px: i32,
    y_px: i32,
    dpi: u32,
) -> Option<InteractiveKey> {
    hit_test_pixel_scaled(view, angle_mode, Scale::ONE, x_px, y_px, dpi)
}

/// Calcola il fattore di scala dell'interfaccia a partire dalle dimensioni dell'area cliente in pixel e dal DPI.
///
/// L'aspetto dell'interfaccia è bloccato sulle proporzioni della vista:
/// la scala risultante è `min(cw_dip / base_w, ch_dip / base_h)`, con clamping automatico all'intervallo `[Scale::MIN, Scale::MAX]` (0.6..2.5).
#[must_use]
pub fn calculate_scale_from_client_size(
    view: ViewMode,
    client_width_px: i32,
    client_height_px: i32,
    dpi: u32,
) -> Scale {
    if client_width_px <= 0 || client_height_px <= 0 {
        return Scale::ONE;
    }
    let dpi_factor = dpi_scale_factor(dpi);
    let cw_dip = client_width_px as f64 / dpi_factor;
    let ch_dip = client_height_px as f64 / dpi_factor;
    let (base_w, base_h) = window_size_for_view(view, Scale::ONE);
    let factor = (cw_dip / base_w).min(ch_dip / base_h);
    Scale::new(factor)
}

/// Restituisce l'identificativo del tasto (`key.id`) che corrisponde all'azione o scorciatoia richiesta nella vista corrente.
#[must_use]
pub fn key_id_for_action(
    view: ViewMode,
    angle_mode: rpn_core::AngleMode,
    action_str: &str,
) -> Option<&'static str> {
    interactive_keys_for_view(view, angle_mode)
        .into_iter()
        .find(|key| {
            key.spec.title == action_str
                || key.secondary_label == Some(action_str)
                || key.primary_action.as_action_str() == action_str
                || key.secondary_action.map(|a| a.as_action_str()) == Some(action_str)
                || key.id == action_str
                || key.spec.shortcut == action_str
                || (key.role == KeyRole::Toggle
                    && matches!(
                        action_str,
                        "toggle_view" | "view_toggle" | "Std" | "Sci" | "Prog"
                    ))
                || (key.role == KeyRole::Angle
                    && matches!(
                        action_str,
                        "deg_rad_toggle" | "Deg" | "Rad" | "Grad" | "DEG" | "RAD" | "GRAD"
                    ))
        })
        .map(|key| key.id)
}

/// Costruisce l'elenco delle voci di menu per le conversioni a partire dalle famiglie del catalogo.
#[must_use]
pub fn build_conversion_menu_spec(
    families: &[rpn_core::rpn_catalog::Family],
) -> Vec<ConversionFamilyMenuSpec> {
    let mut result = Vec::with_capacity(families.len());
    let mut fallback_idx: u16 = 0;
    for family in families {
        let mut items = Vec::with_capacity(family.conversions.len());
        for conv in family.conversions {
            let idx = rpn_core::rpn_catalog::find_conversion_index(conv).unwrap_or(fallback_idx);
            items.push(ConversionMenuItemSpec {
                label: conv.menu_label(),
                index: idx,
                op: Op::Conv(idx),
            });
            fallback_idx += 1;
        }
        result.push(ConversionFamilyMenuSpec {
            family_name: family.menu_title(),
            items,
        });
    }
    result
}

/// Costruisce l'elenco delle voci di menu per le costanti a partire dalle costanti del catalogo.
#[must_use]
pub fn build_constant_menu_spec(
    constants: &[rpn_core::rpn_catalog::Constant],
) -> Vec<ConstantMenuItemSpec> {
    let mut items = Vec::with_capacity(constants.len());
    for (i, c) in constants.iter().enumerate() {
        let idx = rpn_core::rpn_catalog::find_constant_index(c).unwrap_or(i as u16);
        items.push(ConstantMenuItemSpec {
            label: c.menu_label(),
            index: idx,
            op: Op::Const(idx),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use rpn_core::{DisplayFormat, DisplayStyle, Op, Value};

    #[test]
    fn test_all_table_keys_with_second_function_have_both_labels() {
        // 1. Tavola standard: tutti i tasti con seconda funzione devono mostrare entrambe le etichette
        let std_cat = rpn_layout::catalog_for_view(ViewMode::Standard);
        let bivalent_keys: Vec<_> = std_cat
            .iter()
            .filter(|k| k.secondary_label.is_some())
            .collect();

        assert!(
            !bivalent_keys.is_empty(),
            "La tavola standard deve contenere tasti con una seconda funzione"
        );

        for key in bivalent_keys {
            let (primary, secondary) = button_display_labels(key.primary_label);
            assert_eq!(
                primary, key.primary_label,
                "L'etichetta primaria del tasto {} deve corrispondere",
                key.primary_label
            );
            assert_eq!(
                secondary, key.secondary_label,
                "Il tasto '{}' deve contenere anche la seconda funzione {:?}, entrambe visibili contemporaneamente",
                key.primary_label, key.secondary_label
            );
            assert_ne!(
                primary,
                secondary.unwrap(),
                "Le due etichette del tasto bivalente '{}' devono essere distinte",
                key.primary_label
            );

            // Verifica che il giro della tavola produca anche la seconda azione
            let (sec_lbl, sec_act) = button_dual_info_for_title(key.primary_label);
            assert_eq!(sec_lbl, key.secondary_label);
            assert!(
                sec_act.is_some(),
                "Il tasto '{}' deve avere un'azione secondaria definita",
                key.primary_label
            );
        }

        // 2. Tavola scientifica: i 12 slot stabili corrispondenti alle coppie inverse
        // devono mostrare entrambe le funzioni contemporaneamente
        for pair in &rpn_layout::INVERSE_PAIRS {
            let (primary, secondary) = button_display_labels(pair.direct_label);
            assert_eq!(primary, pair.direct_label);
            assert_eq!(secondary, Some(pair.inverse_label));
        }
    }

    #[test]
    fn test_seconda_etichetta_dal_catalogo_in_ogni_vista() {
        // La lista interattiva e il catalogo sono due strade per lo stesso fatto: la seconda
        // etichetta di un tasto. Devono coincidere in OGNI vista. Nel programmatore la lista
        // scriveva `None` a mano, quindi il tasto ⌫ restava senza il `CLX` che il catalogo
        // dichiara, mentre macOS e GTK lo mostravano (fase 9z).
        for view in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let cat = rpn_layout::catalog_for_view(view);
            for key in interactive_keys_for_view(view, AngleMode::Deg) {
                let Some(entry) = cat.iter().find(|e| e.primary_label == key.spec.title) else {
                    continue;
                };
                assert_eq!(
                    key.secondary_label, entry.secondary_label,
                    "vista {:?}, tasto '{}': la seconda etichetta della lista interattiva deve \
                     venire dal catalogo",
                    view, key.spec.title
                );
            }
        }

        // Il caso concreto della 9z: nel programmatore il tasto ⌫ e' bivalente come altrove.
        let keys = interactive_keys_for_view(ViewMode::Programmer, AngleMode::Deg);
        let bs = keys
            .iter()
            .find(|k| k.spec.title == "⌫")
            .expect("il tasto ⌫ deve esistere nel programmatore");
        assert_eq!(bs.secondary_label, Some("CLX"));
        assert_eq!(bs.secondary_action, Some(Action::ClearX));
    }

    #[test]
    fn test_coordinate_conversion_to_win_y() {
        // Standard window: height = 696
        // Keypad row 0: y = 16, height = 76 => win_y = 660 - 16 - 76 = 568
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 16.0, 76.0), 568);

        // Keypad row 4: y = 352, height = 76 => win_y = 660 - 352 - 76 = 232
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 352.0, 76.0), 232);

        // Capsules: y = 440, height = 28 => win_y = 660 - 440 - 28 = 192
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 440.0, 28.0), 192);

        // Fase 9m2g: i tasti di memoria stanno SULLA riga delle capsule (all'altezza di RCL),
        // quindi non sono piu' un caso a parte: il loro ribaltamento coincide con quello sopra.
        assert_eq!(MEMORY_BUTTON_Y_STANDARD, CAPSULE_Y_STANDARD);
        assert_eq!(
            to_win_y(WINDOW_HEIGHT_STANDARD, MEMORY_BUTTON_Y_STANDARD, 28.0),
            192
        );

        // Scientific window: height = 780, capsules a 560 => win_y = 780 - 560 - 28 = 192
        assert_eq!(to_win_y(WINDOW_HEIGHT_SCIENTIFIC, 560.0, 28.0), 192);

        // Anche nella scientifica la riga di memoria e' quella delle capsule.
        assert_eq!(MEMORY_BUTTON_Y_SCIENTIFIC, CAPSULE_Y_SCIENTIFIC);
        assert_eq!(
            to_win_y(WINDOW_HEIGHT_SCIENTIFIC, MEMORY_BUTTON_Y_SCIENTIFIC, 28.0),
            192
        );
    }

    #[test]
    fn test_all_buttons_inside_client_area_and_no_overlaps_all_views() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let (cw, ch) = window_dimensions_for_view(mode);
            let buttons = buttons_for_view(mode);
            println!(
                "Invariante area cliente: vista {:?}, {} tasti, client {}x{}",
                mode,
                buttons.len(),
                cw,
                ch
            );

            // 1. Ogni rettangolo di ogni tasto deve stare dentro l'area cliente
            for btn in &buttons {
                let wx = to_win_x(btn.x);
                let wy = to_win_y(ch as f64, btn.y, btn.height);
                let ww = btn.width as i32;
                let wh = btn.height as i32;

                assert!(
                    wx >= 0,
                    "Tasto '{}' in {:?} esce a sinistra: x = {wx}",
                    btn.title,
                    mode
                );
                assert!(
                    wy >= 0,
                    "Tasto '{}' in {:?} esce in alto: y = {wy}",
                    btn.title,
                    mode
                );
                assert!(
                    wx + ww <= cw,
                    "Tasto '{}' in {:?} esce a destra: x + w = {} > {cw}",
                    btn.title,
                    mode,
                    wx + ww
                );
                assert!(
                    wy + wh <= ch,
                    "Tasto '{}' in {:?} esce in basso: y + h = {} > {ch}",
                    btn.title,
                    mode,
                    wy + wh
                );
            }

            // 2. Nessuna coppia di tasti deve sovrapporsi
            for i in 0..buttons.len() {
                for j in (i + 1)..buttons.len() {
                    let b1 = &buttons[i];
                    let b2 = &buttons[j];

                    let x1 = to_win_x(b1.x);
                    let y1 = to_win_y(ch as f64, b1.y, b1.height);
                    let w1 = b1.width as i32;
                    let h1 = b1.height as i32;

                    let x2 = to_win_x(b2.x);
                    let y2 = to_win_y(ch as f64, b2.y, b2.height);
                    let w2 = b2.width as i32;
                    let h2 = b2.height as i32;

                    let intersects = x1 < x2 + w2 && x1 + w1 > x2 && y1 < y2 + h2 && y1 + h1 > y2;

                    assert!(
                        !intersects,
                        "Sovrapposizione in vista {:?} tra '{}' ({x1},{y1},{w1},{h1}) e '{}' ({x2},{y2},{w2},{h2})",
                        mode, b1.title, b2.title
                    );
                }
            }
        }
    }

    #[test]
    fn test_pending_state_machine() {
        let (out, next) = PendingState::Store.handle_key("5").unwrap();
        assert_eq!(out, PendingOutcome::Execute(Command::Store(5)));
        assert_eq!(next, PendingState::None);

        let (out, next) = PendingState::Store.handle_key("+").unwrap();
        assert_eq!(out, PendingOutcome::Continue);
        assert_eq!(next, PendingState::StoreOp(Op::Add));

        let (out, next) = next.handle_key("9").unwrap();
        assert_eq!(
            out,
            PendingOutcome::Execute(Command::StoreOp {
                op: Op::Add,
                register: 9
            })
        );
        assert_eq!(next, PendingState::None);

        let (out, next) = PendingState::Recall.handle_key("3").unwrap();
        assert_eq!(out, PendingOutcome::Execute(Command::Recall(3)));
        assert_eq!(next, PendingState::None);

        let (out, next) = PendingState::Store.handle_key("C").unwrap();
        assert_eq!(out, PendingOutcome::CancelAndClear);
        assert_eq!(next, PendingState::None);

        let (out, next) = PendingState::Store.handle_key("Clear").unwrap();
        assert_eq!(out, PendingOutcome::CancelAndClear);
        assert_eq!(next, PendingState::None);
    }

    #[test]
    fn test_display_rows_empty_one_five_items() {
        let mut engine = Engine::new();

        // 1. Pila vuota
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "0");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");
        assert_eq!(engine.stack().len(), 0);

        // 2. Un valore: 42
        engine.push_number(Value::Real(42.0));
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "42");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");
        assert_eq!(engine.stack().len(), 1);

        // 3. Cinque valori: 10, 20, 30, 40, 50
        engine.clear();
        engine.push_number(Value::Real(10.0));
        engine.push_number(Value::Real(20.0));
        engine.push_number(Value::Real(30.0));
        engine.push_number(Value::Real(40.0));
        engine.push_number(Value::Real(50.0));
        assert_eq!(engine.stack().len(), 5);

        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "50");
        assert_eq!(y, "40");
        assert_eq!(z, "30");
        assert_eq!(t, "20");

        // 4. Formato Fix 2
        engine.set_display_style(DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        });
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "50.00");
        assert_eq!(y, "40.00");
        assert_eq!(z, "30.00");
        assert_eq!(t, "20.00");
        assert_eq!(
            engine.display_style().indicator_label(),
            Some("FIX 2".to_string())
        );

        // 5. Buffer digitazione attivo
        let (x, y, z, t) = compute_display_rows(&engine, "123.45", PendingState::None);
        assert_eq!(x, "123.45");
        assert_eq!(y, "50.00");
        assert_eq!(z, "40.00");
        assert_eq!(t, "30.00");
    }

    #[test]
    fn test_win32_menu_counts_and_labels_match_catalog() {
        use rpn_core::rpn_catalog::{CONSTANTS, CONVERSIONS, FAMILIES};

        let conv_menu = build_conversion_menu_spec(FAMILIES);
        assert_eq!(conv_menu.len(), FAMILIES.len(), "numero famiglie identico");

        let total_conv_items: usize = conv_menu.iter().map(|f| f.items.len()).sum();
        assert_eq!(
            total_conv_items,
            CONVERSIONS.len(),
            "numero conversioni identico: nè una in più nè una in meno"
        );

        for (fam_idx, fam_spec) in conv_menu.iter().enumerate() {
            let expected_fam = &FAMILIES[fam_idx];
            assert_eq!(fam_spec.family_name, expected_fam.menu_title());
            assert_eq!(fam_spec.items.len(), expected_fam.conversions.len());

            for (conv_idx, item) in fam_spec.items.iter().enumerate() {
                let expected_conv = &expected_fam.conversions[conv_idx];
                assert_eq!(item.label, expected_conv.menu_label());
                assert_eq!(item.op, Op::Conv(item.index));
            }
        }

        let const_menu = build_constant_menu_spec(CONSTANTS);
        assert_eq!(
            const_menu.len(),
            CONSTANTS.len(),
            "numero costanti identico: nè una in più nè una in meno"
        );

        for (i, item) in const_menu.iter().enumerate() {
            let expected_const = &CONSTANTS[i];
            assert_eq!(item.label, expected_const.menu_label());
            assert_eq!(item.index, i as u16);
            assert_eq!(item.op, Op::Const(i as u16));
        }
    }

    #[test]
    fn test_win32_conversion_index_not_off_by_one() {
        use rpn_core::rpn_catalog::FAMILIES;

        // La decima conversione (indice 9, 0-based) è LUNGHEZZA[9]: km → nmi (1/1.852)
        let conv_menu = build_conversion_menu_spec(FAMILIES);
        let item_10 = &conv_menu[0].items[9];
        assert_eq!(item_10.index, 9);
        assert_eq!(item_10.label, "km → nmi");

        let mut engine = Engine::new();
        engine.eval_line("1.852").unwrap();
        engine.apply(item_10.op).unwrap();
        let top = engine.top().unwrap();
        match top {
            Value::Real(v) => assert!((v - 1.0).abs() < 1e-12, "1.852 km == 1.0 nmi"),
            _ => panic!("atteso valore reale"),
        }

        // Se l'indice fosse sfalsato di uno verso il basso (8): nmi → km (* 1.852)
        let mut engine_under = Engine::new();
        engine_under.eval_line("1.852").unwrap();
        engine_under.apply(Op::Conv(8)).unwrap();
        match engine_under.top().unwrap() {
            Value::Real(v) => assert!((v - 3.429904).abs() < 1e-4),
            _ => panic!("atteso reale"),
        }

        // Se l'indice fosse sfalsato di uno verso l'alto (10): kg → lb (famiglia Massa)
        let mut engine_over = Engine::new();
        engine_over.eval_line("1.852").unwrap();
        engine_over.apply(Op::Conv(10)).unwrap();
        match engine_over.top().unwrap() {
            Value::Real(v) => assert!((v - 4.08296).abs() < 1e-4),
            _ => panic!("atteso reale"),
        }
    }

    #[test]
    fn test_win32_menu_divergence_fails_when_catalog_changes() {
        use rpn_core::rpn_catalog::{
            CONSTANTS, CONVERSIONS, Constant, Conversion, ConversionKind, FAMILIES, Family,
        };

        let extra_conv = Conversion {
            from: "anno luce",
            to: "chilometro",
            symbol_from: "ly",
            symbol_to: "km",
            kind: ConversionKind::Linear(9.4607304725808e12),
        };
        let extra_conversions: &'static [Conversion] =
            Box::leak(vec![extra_conv].into_boxed_slice());
        let extra_family = Family {
            name: "astronomia",
            conversions: extra_conversions,
        };

        let mut dynamic_families = FAMILIES.to_vec();
        dynamic_families.push(extra_family);

        let augmented_menu = build_conversion_menu_spec(&dynamic_families);
        assert_eq!(augmented_menu.len(), 11);
        assert_ne!(augmented_menu.len(), FAMILIES.len());

        let total_aug_items: usize = augmented_menu.iter().map(|f| f.items.len()).sum();
        assert_eq!(total_aug_items, CONVERSIONS.len() + 1);
        assert_ne!(total_aug_items, CONVERSIONS.len());

        let extra_const = Constant {
            symbol: "eps_0",
            name: "costante dielettrica del vuoto",
            value: 8.8541878128e-12,
            unit: "F/m",
        };
        let mut dynamic_constants = CONSTANTS.to_vec();
        dynamic_constants.push(extra_const);

        let augmented_constants = build_constant_menu_spec(&dynamic_constants);
        assert_eq!(augmented_constants.len(), 11);
        assert_ne!(augmented_constants.len(), CONSTANTS.len());
    }

    #[test]
    fn test_win32_action_independent_of_displayed_label() {
        // Verifica che l'azione eseguita sia determinata puramente dall'indice/command ID
        // e non dal testo visualizzato sull'etichetta del menu
        let mut fake_item = ConversionMenuItemSpec {
            label: "ETICHETTA_FALSA_WIN32".to_string(),
            index: 0,
            op: Op::Conv(0),
        };

        let mut engine = Engine::new();
        engine.eval_line("1.0").unwrap();
        engine.apply(fake_item.op).unwrap();
        // Indice 0 è m → ft: 1 metro -> 3.28084 ft a prescindere dall'etichetta
        match engine.top().unwrap() {
            Value::Real(v) => assert!((v - 3.280839895).abs() < 1e-6),
            _ => panic!("atteso reale"),
        }

        // Modifica solo dell'indice applicato
        fake_item.index = 1;
        fake_item.op = Op::Conv(1);
        // Indice 1 è ft → m: converte il valore precedente di nuovo a 1.0 m
        engine.apply(fake_item.op).unwrap();
        match engine.top().unwrap() {
            Value::Real(v) => assert!((v - 1.0).abs() < 1e-12),
            _ => panic!("atteso reale"),
        }
    }

    #[test]
    fn test_dpi_scaling_factors_and_window_dimensions() {
        // Provvedimento misurabile A.a:
        // dpi 96 -> fattore 1.0; 144 -> 1.5; 192 -> 2.0, con la dimensione risultante della finestra per ognuno.

        // 1. DPI 96 (fattore 1.0, 100% standard)
        assert_eq!(dpi_scale_factor(96), 1.0);
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Standard, 96),
            (528, 660),
            "96 DPI: Standard 528x660"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Scientific, 96),
            (528, 780),
            "96 DPI: Scientifica 528x780"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Programmer, 96),
            (528, 840),
            "96 DPI: Programmatore 528x840"
        );

        // 2. DPI 144 (fattore 1.5, 150% come display di Stefano)
        assert_eq!(dpi_scale_factor(144), 1.5);
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Standard, 144),
            (792, 990),
            "144 DPI (150%): Standard 792x990"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Scientific, 144),
            (792, 1170),
            "144 DPI (150%): Scientifica 792x1170"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Programmer, 144),
            (792, 1260),
            "144 DPI (150%): Programmatore 792x1260"
        );

        // 3. DPI 192 (fattore 2.0, 200% High-DPI / 4K)
        assert_eq!(dpi_scale_factor(192), 2.0);
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Standard, 192),
            (1056, 1320),
            "192 DPI (200%): Standard 1056x1320"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Scientific, 192),
            (1056, 1560),
            "192 DPI (200%): Scientifica 1056x1560"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Programmer, 192),
            (1056, 1680),
            "192 DPI (200%): Programmatore 1056x1680"
        );

        // Verifica che coordinate scalate conservino la proporzione esatta
        assert_eq!(to_win_x_dpi(16.0, 96), 16);
        assert_eq!(to_win_x_dpi(16.0, 144), 24);
        assert_eq!(to_win_x_dpi(16.0, 192), 32);

        // to_win_y_dpi per riga 0 (y=16, h=76) su altezza standard scalata:
        // 96 DPI: 696 - 16 - 76 = 604
        assert_eq!(to_win_y_dpi(696, 16.0, 76.0, 96), 604);
        // 144 DPI: 1044 - 24 - 114 = 906
        assert_eq!(to_win_y_dpi(1044, 16.0, 76.0, 144), 906);
        // 192 DPI: 1392 - 32 - 152 = 1208
        assert_eq!(to_win_y_dpi(1392, 16.0, 76.0, 192), 1208);
    }

    #[test]
    fn test_keyboard_mapping_table_cases() {
        let plain = KeyModifiers::default();
        let shift = KeyModifiers {
            is_shift: true,
            ..Default::default()
        };
        let alt = KeyModifiers {
            is_alt: true,
            ..Default::default()
        };

        // 1. Cifre 0-9
        for digit in '0'..='9' {
            let s = digit.to_string();
            assert_eq!(
                translate_char_to_action(digit, plain, ViewMode::Standard),
                Some(s.as_str())
            );
        }

        // 2. Separatore decimale (virgola e punto)
        assert_eq!(
            translate_char_to_action(',', plain, ViewMode::Standard),
            Some(",")
        );
        assert_eq!(
            translate_char_to_action('.', plain, ViewMode::Standard),
            Some(".")
        );

        // 3. Operatori aritmetici + - * /
        assert_eq!(
            translate_char_to_action('+', plain, ViewMode::Standard),
            Some("+")
        );
        assert_eq!(
            translate_char_to_action('-', plain, ViewMode::Standard),
            Some("−")
        );
        assert_eq!(
            translate_char_to_action('*', plain, ViewMode::Standard),
            Some("×")
        );
        assert_eq!(
            translate_char_to_action('/', plain, ViewMode::Standard),
            Some("÷")
        );

        // 4. Invio, Backspace, Esc o c per clear
        assert_eq!(
            translate_char_to_action('\r', plain, ViewMode::Standard),
            Some("Enter")
        );
        assert_eq!(
            translate_char_to_action('\n', plain, ViewMode::Standard),
            Some("Enter")
        );
        assert_eq!(
            translate_char_to_action('\u{8}', plain, ViewMode::Standard),
            Some("⌫")
        );
        assert_eq!(
            translate_char_to_action('\u{1b}', plain, ViewMode::Standard),
            Some("Clear")
        );
        assert_eq!(
            translate_char_to_action('c', plain, ViewMode::Standard),
            Some("Clear")
        );

        // 5. Simboli % e ! (che su molte tastiere richiedono Shift)
        assert_eq!(
            translate_char_to_action('%', shift, ViewMode::Standard),
            Some("%")
        );
        assert_eq!(
            translate_char_to_action('!', shift, ViewMode::Standard),
            Some("!")
        );

        // 6. Scorciatoie con Alt (seconda funzione come option_key_to_action)
        assert_eq!(
            translate_char_to_action('s', alt, ViewMode::Scientific),
            Some("sin")
        );
        assert_eq!(
            translate_char_to_action('c', alt, ViewMode::Scientific),
            Some("cos")
        );
        assert_eq!(
            translate_char_to_action('t', alt, ViewMode::Scientific),
            Some("tan")
        );
        assert_eq!(
            translate_char_to_action('q', alt, ViewMode::Scientific),
            Some("√x")
        );
        assert_eq!(
            translate_char_to_action('u', alt, ViewMode::Scientific),
            Some("x²")
        );
        assert_eq!(
            translate_char_to_action('3', alt, ViewMode::Scientific),
            Some("x³")
        );
        assert_eq!(
            translate_char_to_action('p', alt, ViewMode::Scientific),
            Some("π")
        );
        assert_eq!(
            translate_char_to_action('e', alt, ViewMode::Scientific),
            Some("e")
        );
        assert_eq!(
            translate_char_to_action('m', alt, ViewMode::Scientific),
            Some("STO")
        );
        assert_eq!(
            translate_char_to_action('r', alt, ViewMode::Scientific),
            Some("RCL")
        );
        assert_eq!(
            translate_char_to_action('2', alt, ViewMode::Scientific),
            Some("2º")
        );
        assert_eq!(
            translate_char_to_action('a', alt, ViewMode::Scientific),
            Some("deg_rad_toggle")
        );
        assert_eq!(
            translate_char_to_action('%', alt, ViewMode::Scientific),
            Some("Δ%")
        );
        assert_eq!(
            translate_char_to_action('f', alt, ViewMode::Scientific),
            Some("x!")
        );

        // 7. Vista Programmatore: cifre esadecimali A-F ('c' e 'C' inseriscono C_hex, non Clear)
        assert_eq!(
            translate_char_to_action('a', plain, ViewMode::Programmer),
            Some("A")
        );
        assert_eq!(
            translate_char_to_action('b', plain, ViewMode::Programmer),
            Some("B")
        );
        assert_eq!(
            translate_char_to_action('c', plain, ViewMode::Programmer),
            Some("C_hex")
        );
        assert_eq!(
            translate_char_to_action('C', plain, ViewMode::Programmer),
            Some("C_hex")
        );
        assert_eq!(
            translate_char_to_action('c', plain, ViewMode::Standard),
            Some("Clear")
        );
        assert_eq!(
            translate_char_to_action('c', plain, ViewMode::Scientific),
            Some("Clear")
        );
        assert_eq!(
            translate_char_to_action('d', plain, ViewMode::Programmer),
            Some("D")
        );
        assert_eq!(
            translate_char_to_action('e', plain, ViewMode::Programmer),
            Some("E")
        );
        assert_eq!(
            translate_char_to_action('f', plain, ViewMode::Programmer),
            Some("F")
        );

        // 8. Tasti non mappati restituiscono None (dichiarati esplicitamente come inerti/annullamento)
        assert_eq!(
            translate_char_to_action('@', plain, ViewMode::Standard),
            None
        );
        assert_eq!(
            translate_char_to_action('#', plain, ViewMode::Standard),
            None
        );
        assert_eq!(
            translate_char_to_action('$', plain, ViewMode::Standard),
            None
        );
    }

    #[test]
    fn test_zona_cliccabile_coincide_col_tasto_disegnato() {
        // La lista che risponde ai clic e quella che viene disegnata devono avere gli STESSI
        // rettangoli. Se divergono, il tasto si clicca dove non e' disegnato: e' successo l'8/12/2026
        // con le capsule del programmatore, che nella lista interattiva prendevano la riga della
        // scientifica (36 punti piu' in alto) e rubavano i clic ai bit.
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let disegnati = buttons_for_view(mode);
            let interattivi = interactive_keys_for_view(mode, AngleMode::Deg);
            assert_eq!(
                interattivi.len(),
                disegnati.len(),
                "in {mode:?} la lista interattiva ha {} voci e quella disegnata {}",
                interattivi.len(),
                disegnati.len()
            );
            for key in &interattivi {
                let trovato = disegnati.iter().any(|s| {
                    s.x == key.spec.x
                        && s.y == key.spec.y
                        && s.width == key.spec.width
                        && s.height == key.spec.height
                });
                assert!(
                    trovato,
                    "in {mode:?} la zona cliccabile di '{}' ({}, {}, {}, {}) non corrisponde a nessun tasto disegnato",
                    key.spec.title, key.spec.x, key.spec.y, key.spec.width, key.spec.height
                );
            }

            // Verifica esplicita che i quattro tasti di memoria (MS, MR, M+, M−) siano presenti
            // nella lista interattiva con gli stessi identici quattro numeri del disegno (x, y, w, h).
            // La x attesa viene DALLA TAVOLA, non scritta qui: in Standard e Scientifica la riga sta
            // a sinistra (184..328), nel Programmatore e' raggruppata a destra (328..472).
            let mem_expected = [
                ("MS", Action::MemoryStore),
                ("MR", Action::MemoryRecall),
                ("M+", Action::MemoryAdd),
                ("M\u{2212}", Action::MemorySub),
            ];
            let mem_specs = memory_button_specs_for_mode(mode);
            for (label, action) in mem_expected {
                let k = interattivi
                    .iter()
                    .find(|k| k.spec.title == label)
                    .unwrap_or_else(|| panic!("in {mode:?} manca il tasto interattivo '{label}'"));
                let dalla_tavola = mem_specs
                    .iter()
                    .find(|s| s.title == label)
                    .unwrap_or_else(|| panic!("in {mode:?} '{label}' non e' nella tavola"));
                assert_eq!(
                    k.spec.x, dalla_tavola.x,
                    "in {mode:?} x di '{label}' mismatch"
                );
                assert_eq!(
                    k.spec.y,
                    mode.memory_y(),
                    "in {mode:?} y di '{label}' mismatch"
                );
                assert_eq!(
                    k.spec.width, MEMORY_BUTTON_WIDTH,
                    "in {mode:?} width di '{label}' mismatch"
                );
                assert_eq!(
                    k.spec.height, 28.0,
                    "in {mode:?} height di '{label}' mismatch"
                );
                assert_eq!(
                    k.primary_action, action,
                    "in {mode:?} action di '{label}' mismatch"
                );
                assert_eq!(k.role, KeyRole::Capsule);
            }
        }
    }

    #[test]
    fn test_exhaustive_hit_testing_all_views_and_keys() {
        use rpn_core::AngleMode;

        // Verifica che ogni tasto di ogni vista (Standard: 37, Scientifica: 49, Programmatore: 115)
        // se colpito al suo centro esatto produca esattamente quell'azione e quel tasto.
        let views = [
            (ViewMode::Standard, 37usize, "Standard"),
            (ViewMode::Scientific, 49usize, "Scientifica"),
            (ViewMode::Programmer, 115usize, "Programmatore"),
        ];

        let mut total_tested = 0;

        for (mode, expected_count, mode_name) in views {
            let (_, win_h) = window_dimensions_for_view(mode);
            let keys = interactive_keys_for_view(mode, AngleMode::Deg);
            assert_eq!(
                keys.len(),
                expected_count,
                "Vista {mode_name}: attesi {expected_count} tasti, trovati {}",
                keys.len()
            );

            for (idx, key) in keys.iter().enumerate() {
                let (cx, cy) = key.center_win_dip(win_h as f64);
                let hit = hit_test_dip(mode, AngleMode::Deg, cx, cy);

                assert!(
                    hit.is_some(),
                    "Vista {mode_name}, tasto #{idx} ('{}', id '{}') al centro ({cx:.1}, {cy:.1}) non ha prodotto hit",
                    key.spec.title,
                    key.id
                );

                let hit_key = hit.unwrap();
                assert_eq!(
                    hit_key.id, key.id,
                    "Vista {mode_name}, tasto #{idx}: atteso id '{}', ottenuto '{}'",
                    key.id, hit_key.id
                );
                assert_eq!(
                    hit_key.primary_action, key.primary_action,
                    "Vista {mode_name}, tasto #{idx} ('{}'): l'azione primaria prodotta non coincide",
                    key.spec.title
                );

                // Verifica anche con hit_test_pixel a 96, 144 e 192 DPI
                for dpi in [96, 144, 192] {
                    let px_x = scale_dip(cx, dpi);
                    let px_y = scale_dip(cy, dpi);
                    let hit_px = hit_test_pixel(mode, AngleMode::Deg, px_x, px_y, dpi);
                    assert!(
                        hit_px.is_some(),
                        "Vista {mode_name}, tasto '{}' a DPI {dpi} al centro pixel ({px_x}, {px_y}) deve corrispondere",
                        key.spec.title
                    );
                    assert_eq!(
                        hit_px.unwrap().id,
                        key.id,
                        "Vista {mode_name}, tasto '{}' a DPI {dpi} deve avere id '{}'",
                        key.spec.title,
                        key.id
                    );
                }

                total_tested += 1;
            }
            println!(
                "Hit-testing OK: Vista {mode_name} -> {expected_count}/{expected_count} tasti verificati al centro"
            );
        }

        // Totale tasti verificati: 37 + 49 + 115 = 201 tasti
        assert_eq!(
            total_tested, 201,
            "L'hit testing esaustivo deve coprire tutti i 201 tasti totali delle 3 viste"
        );
        println!(
            "Totale hit-testing esaustivo completato: 201/201 tasti coperti con successo a 96, 144 e 192 DPI"
        );
    }

    #[test]
    fn test_colors_derived_from_roles() {
        use rpn_layout::design::{
            CORNER_RADIUS_BIT, CORNER_RADIUS_CAPSULE, CORNER_RADIUS_STANDARD, DARK_BUTTON_BG,
            DARK_BUTTON_TEXT, DUAL_LABEL_TOP_ACTIVE, DUAL_LABEL_TOP_DARK_REST, FONT_SIZE_CAPSULE,
            FONT_SIZE_KEYPAD_PRIMARY, KeyRole, KeyVisualState, LIGHT_BUTTON_BG_GTK,
            LIGHT_BUTTON_TEXT, LIGHT_SECOND_LABEL, ORANGE_OPERATOR_BG, SECOND_BUTTON_REST_BG,
            ThemeAppearance, corner_radius_for_role, display_colors, font_size_for_role,
            role_style,
        };

        for appearance in [ThemeAppearance::Light, ThemeAppearance::Dark] {
            // 1. Operatori: arancione con testo bianco, identico a macOS
            let op_style = role_style(KeyRole::Operator, appearance, KeyVisualState::Rest);
            assert_eq!(
                op_style.background, ORANGE_OPERATOR_BG,
                "Gli operatori devono usare lo sfondo arancione ORANGE_OPERATOR_BG"
            );
            assert_eq!(
                op_style.text,
                rpn_layout::design::COLOR_WHITE,
                "Gli operatori devono avere testo bianco sia in chiaro che in scuro"
            );
            assert_eq!(
                corner_radius_for_role(KeyRole::Operator),
                CORNER_RADIUS_STANDARD,
                "Gli operatori devono avere raggio angoli standard (12.0 pt)"
            );

            // 2. Etichette secondarie dei tasti scientifici: colore dedicato del ruolo
            let sci_style = role_style(KeyRole::Scientific, appearance, KeyVisualState::Rest);
            let expected_sec_color = match appearance {
                ThemeAppearance::Light => LIGHT_SECOND_LABEL,
                ThemeAppearance::Dark => DUAL_LABEL_TOP_DARK_REST,
            };
            assert_eq!(
                sci_style.secondary_text,
                Some(expected_sec_color),
                "Le etichette secondarie a riposo devono usare il colore secondario dedicato"
            );

            // Stato attivo di seconda funzione: colore vivace
            let sci_active = role_style(KeyRole::Scientific, appearance, KeyVisualState::Active);
            assert_eq!(
                sci_active.secondary_text,
                Some(DUAL_LABEL_TOP_ACTIVE),
                "Le etichette secondarie armate devono usare DUAL_LABEL_TOP_ACTIVE"
            );

            // Tasto 2º a riposo: colore giallo
            let second_style = role_style(KeyRole::Second, appearance, KeyVisualState::Rest);
            assert_eq!(
                second_style.background, SECOND_BUTTON_REST_BG,
                "Il tasto 2º a riposo deve usare SECOND_BUTTON_REST_BG"
            );

            // 3. Capsule distinte dai tasti normali per raggio e dimensione font
            let cap_style = role_style(KeyRole::Capsule, appearance, KeyVisualState::Rest);
            let expected_cap_bg = match appearance {
                ThemeAppearance::Light => LIGHT_BUTTON_BG_GTK,
                ThemeAppearance::Dark => DARK_BUTTON_BG,
            };
            let expected_cap_text = match appearance {
                ThemeAppearance::Light => LIGHT_BUTTON_TEXT,
                ThemeAppearance::Dark => DARK_BUTTON_TEXT,
            };
            assert_eq!(cap_style.background, expected_cap_bg);
            assert_eq!(cap_style.text, expected_cap_text);

            assert_eq!(
                corner_radius_for_role(KeyRole::Capsule),
                CORNER_RADIUS_CAPSULE,
                "Le capsule devono avere raggio 8.0 pt (CORNER_RADIUS_CAPSULE), distinto da 12.0 pt dei tasti normali"
            );
            assert_ne!(
                corner_radius_for_role(KeyRole::Capsule),
                corner_radius_for_role(KeyRole::Digit),
                "Le capsule devono essere geometricamente distinte dai tasti normali"
            );
            assert_eq!(
                font_size_for_role(KeyRole::Capsule),
                FONT_SIZE_CAPSULE,
                "Le capsule devono usare font_size_for_role(Capsule) = 12.0 pt"
            );
            assert_ne!(
                font_size_for_role(KeyRole::Capsule),
                font_size_for_role(KeyRole::Digit),
                "Le capsule devono avere corpo tipografico distinto dai tasti normali"
            );

            // 4. Cifre numeriche e tasti normali: testo ad alto contrasto
            let digit_style = role_style(KeyRole::Digit, appearance, KeyVisualState::Rest);
            let expected_digit_text = match appearance {
                ThemeAppearance::Light => LIGHT_BUTTON_TEXT,
                ThemeAppearance::Dark => DARK_BUTTON_TEXT,
            };
            assert_eq!(digit_style.text, expected_digit_text);
            assert_eq!(
                corner_radius_for_role(KeyRole::Digit),
                CORNER_RADIUS_STANDARD
            );
            assert_eq!(font_size_for_role(KeyRole::Digit), FONT_SIZE_KEYPAD_PRIMARY);

            // 5. Bit programmatore: raggio specifico
            assert_eq!(
                corner_radius_for_role(KeyRole::ProgrammerBit),
                CORNER_RADIUS_BIT
            );

            // 6. Colori display e finestra dalla tavolozza
            let disp = display_colors(appearance);
            assert_eq!(
                disp.window_background,
                match appearance {
                    ThemeAppearance::Light => rpn_layout::design::LIGHT_WINDOW_BG,
                    ThemeAppearance::Dark => rpn_layout::design::DARK_WINDOW_BG,
                }
            );

            println!(
                "Verifica colori dai ruoli OK: tema {appearance:?} rispetta tutti i ruoli e la tavolozza design"
            );
        }
    }

    #[test]
    fn test_backspace_and_clx_four_behavior_rows() {
        let mut ctrl = Win32Controller::default();

        // Riga 1: numero in corso con cifre ("12")
        // Caso A: backspace normale toglie l'ultima cifra
        ctrl.handle_action("1");
        ctrl.handle_action("2");
        assert_eq!(ctrl.buffer, "12");
        assert_eq!(ctrl.current_display_text(), "12");

        ctrl.handle_action("⌫");
        assert_eq!(ctrl.buffer, "1");
        assert_eq!(ctrl.current_display_text(), "1");

        // Caso B: con 2º armato (CLX) -> X = 0 e cancella il numero in corso
        ctrl.handle_action("2º");
        assert!(ctrl.is_second);
        ctrl.handle_action("⌫");
        assert!(ctrl.buffer.is_empty());
        assert_eq!(ctrl.current_display_text(), "0");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(0.0)));
        // Con 2º one-shot (Fase 9z3), 2º si disarma subito dopo l'azione
        assert!(
            !ctrl.is_second,
            "2º deve disarmarsi dopo un solo uso (Fase 9z3)"
        );

        // Riga 3: nessun numero in corso (buffer vuoto)
        // Caso C: tasto ⌫ normale su cima esistente (es. "42") -> X = 0 (ClearX), NON un drop
        ctrl.handle_action("C");
        ctrl.handle_action("4");
        ctrl.handle_action("2");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop"); // lascia solo un 42 nello stack
        assert_eq!(ctrl.engine.stack().len(), 1);
        assert_eq!(ctrl.current_display_text(), "42");
        assert!(ctrl.buffer.is_empty());

        ctrl.handle_action("⌫");
        assert!(ctrl.buffer.is_empty());
        assert_eq!(ctrl.current_display_text(), "0");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(0.0)));
        assert_eq!(
            ctrl.engine.stack().len(),
            1,
            "ClearX azzera X ma NON fa drop dell'elemento"
        );

        // Caso D: tasto ⌫ con 2º armato su cima esistente ("99") -> X = 0 (ClearX)
        ctrl.handle_action("C");
        ctrl.handle_action("9");
        ctrl.handle_action("9");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop");
        assert_eq!(ctrl.current_display_text(), "99");

        ctrl.handle_action("2º");
        ctrl.handle_action("⌫");
        assert_eq!(ctrl.current_display_text(), "0");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(0.0)));
        assert_eq!(ctrl.engine.stack().len(), 1);
        ctrl.handle_action("2º");

        // Caso E: azione diretta CLX con buffer in corso ("7") -> azzera e X = 0
        ctrl.handle_action("7");
        ctrl.handle_action("CLX");
        assert!(ctrl.buffer.is_empty());
        assert_eq!(ctrl.current_display_text(), "0");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(0.0)));

        // Caso F: regola del sollevamento dopo ClearX (CLI: 5 clx 7 -> [7])
        // Dopo ClearX lift_enabled e' disabilitato: il numero successivo sostituisce lo zero
        ctrl.handle_action("C");
        ctrl.handle_action("5");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop");
        ctrl.handle_action("CLX");
        assert_eq!(ctrl.engine.stack().len(), 1);
        assert_eq!(ctrl.engine.top(), Some(Value::Real(0.0)));
        assert!(!ctrl.engine.lift_enabled());

        ctrl.handle_action("7");
        assert_eq!(ctrl.push_number(), None);
        assert_eq!(
            ctrl.engine.stack().len(),
            1,
            "Dopo ClearX, il numero successivo sostituisce lo zero senza sollevare"
        );
        assert_eq!(ctrl.engine.top(), Some(Value::Real(7.0)));
    }

    #[test]
    fn test_enter_produces_op_enter_and_lift() {
        let mut ctrl = Win32Controller::default();

        // 1. Digitando '5' -> buffer "5", stack vuoto
        ctrl.handle_action("5");
        assert_eq!(ctrl.buffer, "5");
        assert_eq!(ctrl.current_display_text(), "5");
        assert_eq!(ctrl.engine.stack().len(), 0);

        // 2. ENTER -> stack [5, 5], lift disabilitato, buffer vuoto
        ctrl.handle_action("enter");
        let (x, y, z, t) = ctrl.display_rows();
        assert_eq!(x, "5");
        assert_eq!(y, "5");
        assert_eq!(z, "");
        assert_eq!(t, "");
        assert!(!ctrl.engine.lift_enabled());
        assert_eq!(ctrl.engine.stack().len(), 2);

        // 3. Digitando '3' -> X="3", Y="5" (sostituisce cima perche' lift disabilitato)
        ctrl.handle_action("3");
        let (x, y, z, t) = ctrl.display_rows();
        assert_eq!(x, "3");
        assert_eq!(y, "5");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // 4. Operazione '+' -> 5 + 3 = 8 (un solo elemento nello stack)
        ctrl.handle_action("+");
        let (x, y, z, t) = ctrl.display_rows();
        assert_eq!(x, "8");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");
        assert_eq!(ctrl.engine.stack(), &[Value::Real(8.0)]);
        assert!(ctrl.engine.lift_enabled());

        // Varianti Enter ("Enter", "ENTER↑")
        ctrl.handle_action("C");
        ctrl.handle_action("4");
        ctrl.handle_action("Enter");
        assert_eq!(ctrl.engine.stack().len(), 2);
        ctrl.handle_action("C");
        ctrl.handle_action("9");
        ctrl.handle_action("ENTER↑");
        assert_eq!(ctrl.engine.stack().len(), 2);
    }

    #[test]
    fn test_clear_single_stroke() {
        let mut ctrl = Win32Controller::default();

        // Buffer con cifre e stack popolato
        ctrl.handle_action("1");
        ctrl.handle_action("2");
        ctrl.handle_action("enter");
        ctrl.handle_action("3");
        ctrl.handle_action("4");
        assert_eq!(ctrl.buffer, "34");
        assert_eq!(ctrl.engine.stack().len(), 2);

        // 'C' in un colpo solo svuota cifre digitate e pila
        ctrl.handle_action("C");
        assert!(ctrl.buffer.is_empty());
        assert_eq!(ctrl.engine.stack().len(), 0);
        let (x, y, z, t) = ctrl.display_rows();
        assert_eq!(x, "0");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");
    }

    #[test]
    fn test_digits_decimal_separator_neg_and_arithmetic_ops() {
        let mut ctrl = Win32Controller::default();

        // Cifre e virgola/punto decimale
        ctrl.handle_action("1");
        ctrl.handle_action("2");
        ctrl.handle_action(".");
        ctrl.handle_action("5");
        assert_eq!(ctrl.buffer, "12.5");
        assert_eq!(ctrl.current_display_text(), "12.5");

        // Virgola ripetuta ignorata
        ctrl.handle_action(",");
        assert_eq!(ctrl.buffer, "12.5");

        // Inversione segno su buffer
        ctrl.handle_action("+/−");
        assert_eq!(ctrl.buffer, "-12.5");
        ctrl.handle_action("+/−");
        assert_eq!(ctrl.buffer, "12.5");

        // Impila 12.5
        ctrl.handle_action("enter");
        ctrl.handle_action("drop"); // lascia [12.5]
        assert_eq!(ctrl.engine.top(), Some(Value::Real(12.5)));

        // Inversione segno su stack (buffer vuoto)
        ctrl.handle_action("+/−");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(-12.5)));

        // Operazioni aritmetiche: 10 enter 2 / -> 5
        ctrl.handle_action("C");
        ctrl.handle_action("1");
        ctrl.handle_action("0");
        ctrl.handle_action("enter");
        ctrl.handle_action("2");
        ctrl.handle_action("÷");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(5.0)));

        // 5 enter 3 * -> 15
        ctrl.handle_action("enter");
        ctrl.handle_action("3");
        ctrl.handle_action("×");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(15.0)));

        // 15 enter 7 - -> 8
        ctrl.handle_action("enter");
        ctrl.handle_action("7");
        ctrl.handle_action("−");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(8.0)));

        // 8 enter 4 + -> 12
        ctrl.handle_action("enter");
        ctrl.handle_action("4");
        ctrl.handle_action("+");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(12.0)));
    }

    #[test]
    fn test_sto_rcl_pending_state_machine_and_out_of_bounds() {
        let mut ctrl = Win32Controller::default();

        // 1. Impila 42 e memorizza in R3
        ctrl.handle_action("4");
        ctrl.handle_action("2");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(42.0)));

        ctrl.handle_action("STO");
        assert_eq!(ctrl.pending, PendingState::Store);
        let (x, _, _, _) = ctrl.display_rows();
        assert_eq!(x, "STO _");

        // Cifra 3 completa la memorizzazione
        ctrl.handle_action("3");
        assert_eq!(ctrl.pending, PendingState::None);
        assert_eq!(ctrl.engine.top(), Some(Value::Real(42.0)));

        // Azzera stack e richiama R3
        ctrl.handle_action("C");
        assert_eq!(ctrl.engine.stack().len(), 0);

        ctrl.handle_action("RCL");
        assert_eq!(ctrl.pending, PendingState::Recall);
        let (x, _, _, _) = ctrl.display_rows();
        assert_eq!(x, "RCL _");

        ctrl.handle_action("3");
        assert_eq!(ctrl.pending, PendingState::None);
        assert_eq!(ctrl.engine.top(), Some(Value::Real(42.0)));

        // 2. Operazione aritmetica su registro: STO + 3 con 8 -> R3 = 42 + 8 = 50
        ctrl.handle_action("8");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop");
        ctrl.handle_action("STO");
        ctrl.handle_action("+");
        assert_eq!(ctrl.pending, PendingState::StoreOp(Op::Add));
        let (x, _, _, _) = ctrl.display_rows();
        assert_eq!(x, "STO + _");

        ctrl.handle_action("3");
        assert_eq!(ctrl.pending, PendingState::None);

        // Richiama R3 per verificare il valore 50
        ctrl.handle_action("RCL");
        ctrl.handle_action("3");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(50.0)));

        // 3. Tasto fuori intervallo / non valido durante attesa STO: annulla senza errore
        ctrl.handle_action("STO");
        assert_eq!(ctrl.pending, PendingState::Store);
        ctrl.handle_action("enter");
        assert_eq!(
            ctrl.pending,
            PendingState::None,
            "Tasto non valido annulla l'attesa"
        );

        // 4. 'C' durante attesa: CancelAndClear azzera tutto
        ctrl.handle_action("STO");
        assert_eq!(ctrl.pending, PendingState::Store);
        ctrl.handle_action("C");
        assert_eq!(ctrl.pending, PendingState::None);
        assert_eq!(ctrl.engine.stack().len(), 0);
    }

    #[test]
    fn test_scientific_twelve_inverse_pairs_actions_first_and_second_level() {
        // Verifica per ciascuno dei 12 slot scientifici sia il 1º sia il 2º livello
        for pair in INVERSE_PAIRS {
            let mut ctrl = Win32Controller::new(
                ViewMode::Scientific,
                AngleMode::Deg,
                Base::Dec,
                DisplayStyle::default(),
            );

            let sci_key_l1 = InteractiveKey {
                id: pair.direct_label,
                spec: ButtonSpec {
                    title: pair.direct_label,
                    tooltip: "",
                    shortcut: "",
                    is_orange: false,
                    font_size: 14.0,
                    x: 0.0,
                    y: 0.0,
                    width: 50.0,
                    height: 30.0,
                },
                role: KeyRole::Scientific,
                primary_action: pair.direct_action,
                secondary_label: Some(pair.inverse_label),
                secondary_action: Some(pair.inverse_action),
            };

            // Test 1º livello (a riposo)
            ctrl.handle_action("4");
            ctrl.handle_action("enter");
            ctrl.handle_action("drop");
            ctrl.execute_key(&sci_key_l1);
            assert!(
                ctrl.engine.top().is_some(),
                "Slot {} ({}) al 1º livello deve eseguire con successo",
                pair.slot,
                pair.direct_label
            );

            // Test 2º livello (con 2º attivo)
            let mut ctrl_l2 = Win32Controller::new(
                ViewMode::Scientific,
                AngleMode::Deg,
                Base::Dec,
                DisplayStyle::default(),
            );
            ctrl_l2.handle_action("4");
            ctrl_l2.handle_action("enter");
            ctrl_l2.handle_action("drop");
            ctrl_l2.handle_action("2º");
            assert!(ctrl_l2.is_second);
            ctrl_l2.execute_key(&sci_key_l1);
            assert!(
                ctrl_l2.engine.top().is_some(),
                "Slot {} ({}) al 2º livello deve eseguire con successo",
                pair.slot,
                pair.inverse_label
            );
        }

        // Verifica anche i tasti bivalenti 1 (π) e 2 (e)
        let mut ctrl = Win32Controller::default();
        ctrl.handle_action("1");
        assert_eq!(ctrl.buffer, "1");
        ctrl.handle_action("C");

        ctrl.handle_action("2º");
        ctrl.handle_action("1");
        assert_eq!(ctrl.buffer, "");
        if let Some(Value::Real(v)) = ctrl.engine.top() {
            assert!((v - std::f64::consts::PI).abs() < 1e-12);
        } else {
            panic!("Atteso Pi");
        }
        assert!(
            !ctrl.is_second,
            "2º deve disarmarsi dopo l'uso del tasto 1 (π)"
        );

        // Con 2º one-shot (Fase 9z3), per ottenere E dalla cifra 2 bisogna riarmare 2º
        ctrl.handle_action("2º");
        ctrl.handle_action("2");
        assert_eq!(ctrl.buffer, "");
        if let Some(Value::Real(v)) = ctrl.engine.top() {
            assert!((v - std::f64::consts::E).abs() < 1e-12);
        } else {
            panic!("Atteso E");
        }
        assert!(
            !ctrl.is_second,
            "2º deve disarmarsi dopo l'uso del tasto 2 (e)"
        );
    }

    #[test]
    fn test_programmer_bits_bases_and_bitwise_ops() {
        let mut ctrl = Win32Controller::new(
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Hex,
            DisplayStyle::default(),
        );

        // 1. Inserimento cifre esadecimali, inclusa C_hex
        ctrl.handle_action("1");
        ctrl.handle_action("A");
        ctrl.handle_action("2");
        ctrl.handle_action("B");
        ctrl.handle_action("C_hex");
        ctrl.handle_action("D");
        assert_eq!(ctrl.buffer, "1A2BCD");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop");
        assert_eq!(ctrl.engine.top(), Some(Value::Int(0x1A2BCD)));

        // 2. Cambio base con buffer: flush del buffer prima del cambio (in HEX "10" = 16 decimale)
        ctrl.handle_action("1");
        ctrl.handle_action("0");
        ctrl.set_base(Base::Dec);
        assert_eq!(ctrl.buffer, "");
        assert_eq!(ctrl.engine.base(), Base::Dec);
        assert_eq!(ctrl.engine.top(), Some(Value::Int(16)));

        // 3. Bit click: inverti bit 0 (16 è 0b10000 -> bit 0 diventa 1 -> 17)
        ctrl.toggle_bit(0);
        assert_eq!(ctrl.engine.top(), Some(Value::Int(17)));
        ctrl.toggle_bit(0);
        assert_eq!(ctrl.engine.top(), Some(Value::Int(16)));

        // 4. Operazioni bit a bit (AND, OR, XOR, NOT, shift)
        ctrl.handle_action("C");
        ctrl.handle_action("1");
        ctrl.handle_action("2"); // 12
        ctrl.handle_action("enter");
        ctrl.handle_action("1");
        ctrl.handle_action("0"); // 10
        ctrl.handle_action("AND"); // 12 & 10 = 8
        assert_eq!(ctrl.engine.top(), Some(Value::Int(8)));

        ctrl.handle_action("C");
        ctrl.handle_action("1");
        ctrl.handle_action("2");
        ctrl.handle_action("enter");
        ctrl.handle_action("1");
        ctrl.handle_action("0");
        ctrl.handle_action("OR"); // 12 | 10 = 14
        assert_eq!(ctrl.engine.top(), Some(Value::Int(14)));

        ctrl.handle_action("C");
        ctrl.handle_action("1");
        ctrl.handle_action("2");
        ctrl.handle_action("enter");
        ctrl.handle_action("1");
        ctrl.handle_action("0");
        ctrl.handle_action("XOR"); // 12 ^ 10 = 6
        assert_eq!(ctrl.engine.top(), Some(Value::Int(6)));

        ctrl.handle_action("C");
        ctrl.handle_action("0");
        ctrl.handle_action("enter");
        ctrl.handle_action("drop");
        ctrl.handle_action("NOT"); // ~0 = -1
        assert_eq!(ctrl.engine.top(), Some(Value::Int(-1)));

        // Shift: 1 << 3 = 8
        ctrl.handle_action("C");
        ctrl.handle_action("1");
        ctrl.handle_action("enter");
        ctrl.handle_action("3");
        ctrl.handle_action("<<");
        assert_eq!(ctrl.engine.top(), Some(Value::Int(8)));

        // Shift: 8 >> 2 = 2
        ctrl.handle_action("enter");
        ctrl.handle_action("2");
        ctrl.handle_action(">>");
        assert_eq!(ctrl.engine.top(), Some(Value::Int(2)));
    }

    #[test]
    fn test_programmer_bits_read_digitizing_buffer() {
        let mut ctrl = Win32Controller::new(
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        );

        // 1. In vista programmatore digita "5": pila vuota, bit_value deve dare Some(5)
        ctrl.handle_action("5");
        assert_eq!(
            ctrl.engine.stack().len(),
            0,
            "la pila deve essere vuota finché si digita"
        );
        assert_eq!(ctrl.buffer, "5");
        assert_eq!(
            bit_value_for_display(&ctrl),
            Some(5),
            "I bit devono leggere il numero che si sta digitando (5) anche a pila vuota"
        );

        // 2. Poi Enter: la pila ha il valore, il buffer è vuoto, il valore dei bit resta 5
        ctrl.handle_action("enter");
        assert_eq!(
            ctrl.engine.top(),
            Some(Value::Int(5)),
            "la pila contiene ora il valore 5"
        );
        assert!(
            ctrl.buffer.is_empty(),
            "il buffer deve essere vuoto dopo Enter"
        );
        assert_eq!(
            bit_value_for_display(&ctrl),
            Some(5),
            "Dopo Enter i bit devono ricadere sulla cima della pila (5)"
        );

        // 3. In base esadecimale digita "F": bit_value deve dare Some(15)
        ctrl.set_base(Base::Hex);
        ctrl.handle_action("F");
        assert_eq!(ctrl.buffer, "F");
        assert_eq!(
            bit_value_for_display(&ctrl),
            Some(15),
            "In HEX, digitando F i bit devono mostrare 15 prioritariamente rispetto alla pila"
        );

        // 4. Enter in HEX: la pila ha il valore e il buffer è vuoto, il bit resta 15
        ctrl.handle_action("enter");
        assert!(ctrl.buffer.is_empty());
        assert_eq!(
            bit_value_for_display(&ctrl),
            Some(15),
            "Dopo Enter in HEX il valore resta 15 dalla cima della pila"
        );
    }

    #[test]
    fn test_view_mode_switching_and_angle_mode_cycle() {
        let mut ctrl = Win32Controller::default();
        assert_eq!(ctrl.view_mode, ViewMode::Standard);
        assert_eq!(ctrl.engine.number_mode(), NumberMode::Real);

        // Arma 2º prima di cambiare vista
        ctrl.handle_action("2º");
        assert!(ctrl.is_second);

        // Commuta in Scientifica: 2º deve essere disarmato
        ctrl.switch_view(ViewMode::Scientific);
        assert_eq!(ctrl.view_mode, ViewMode::Scientific);
        assert!(!ctrl.is_second, "Cambio di vista deve disarmare 2º");
        assert_eq!(ctrl.engine.number_mode(), NumberMode::Real);

        // Commuta in Programmatore: number_mode deve diventare Integer
        ctrl.handle_action("2º");
        assert!(ctrl.is_second);
        ctrl.switch_view(ViewMode::Programmer);
        assert_eq!(ctrl.view_mode, ViewMode::Programmer);
        assert!(!ctrl.is_second, "Cambio di vista deve disarmare 2º");
        assert_eq!(
            ctrl.engine.number_mode(),
            NumberMode::Integer,
            "Entrando in vista Programmatore number_mode deve essere Integer"
        );

        // Torna a Standard: number_mode deve tornare Real
        ctrl.switch_view(ViewMode::Standard);
        assert_eq!(ctrl.view_mode, ViewMode::Standard);
        assert_eq!(
            ctrl.engine.number_mode(),
            NumberMode::Real,
            "Uscendo da vista Programmatore number_mode deve essere Real"
        );

        // Angolo: Deg -> Rad -> Grad -> Deg
        assert_eq!(ctrl.engine.angle_mode(), AngleMode::Deg);
        assert_eq!(ctrl.toggle_angle_mode(), AngleMode::Rad);
        assert_eq!(ctrl.engine.angle_mode(), AngleMode::Rad);
        assert_eq!(ctrl.toggle_angle_mode(), AngleMode::Grad);
        assert_eq!(ctrl.engine.angle_mode(), AngleMode::Grad);
        assert_eq!(ctrl.toggle_angle_mode(), AngleMode::Deg);
        assert_eq!(ctrl.engine.angle_mode(), AngleMode::Deg);
    }

    #[test]
    fn test_win32_second_function_one_shot_semantics() {
        let mut ctrl = Win32Controller::default();

        // 1. Arma 2º ed esegui un tasto con seconda funzione (⌫ → CLX):
        // (a) effetto della seconda funzione (CLX: azzera X a 0.0 e svuota buffer)
        // (b) 2º disarmato
        ctrl.handle_action("4");
        ctrl.handle_action("2");
        assert_eq!(ctrl.buffer, "42");
        ctrl.handle_action("2º");
        assert!(ctrl.is_second, "2º deve risultare armato");
        ctrl.handle_action("⌫");
        assert!(ctrl.buffer.is_empty(), "buffer svuotato da CLX");
        assert_eq!(
            ctrl.engine.top(),
            Some(Value::Real(0.0)),
            "CLX imposta il registro X a 0.0"
        );
        assert!(
            !ctrl.is_second,
            "2º deve disarmarsi dopo l'azione con seconda funzione"
        );

        // 2. Arma 2º ed esegui un tasto SENZA seconda funzione (+):
        // (a) effetto della funzione primaria (+: somma 3 e 4 dando 7)
        // (b) 2º disarmato
        ctrl.handle_action("C");
        ctrl.handle_action("3");
        ctrl.handle_action("enter");
        ctrl.handle_action("4");
        ctrl.handle_action("2º");
        assert!(ctrl.is_second, "2º deve risultare armato");
        ctrl.handle_action("+");
        assert_eq!(
            ctrl.engine.top(),
            Some(Value::Real(7.0)),
            "Il tasto '+' deve eseguire la funzione primaria"
        );
        assert!(!ctrl.is_second, "2º deve disarmarsi dopo un tasto primario");

        // 3. Premere 2º due volte non deve lasciare l'armamento acceso
        ctrl.handle_action("2º");
        assert!(ctrl.is_second, "primo clic arma 2º");
        ctrl.handle_action("2º");
        assert!(!ctrl.is_second, "secondo clic disarma 2º");

        // 4. Verifica tramite execute_key (interfaccia della superficie)
        let keys = interactive_keys_for_view(ViewMode::Standard, AngleMode::Deg);
        let bs_key = keys.iter().find(|k| k.spec.title == "⌫").expect("tasto ⌫");
        let plus_key = keys.iter().find(|k| k.spec.title == "+").expect("tasto +");

        ctrl.handle_action("9");
        ctrl.handle_action("2º");
        assert!(ctrl.is_second);
        ctrl.execute_key(bs_key);
        assert!(ctrl.buffer.is_empty());
        assert_eq!(ctrl.engine.top(), Some(Value::Real(0.0)));
        assert!(
            !ctrl.is_second,
            "execute_key con seconda funzione deve disarmare 2º"
        );

        ctrl.handle_action("2º");
        assert!(ctrl.is_second);
        ctrl.execute_key(plus_key);
        assert!(
            !ctrl.is_second,
            "execute_key con funzione primaria deve disarmare 2º"
        );

        // 5. Voci di menu non consumano l'armamento (→HMS / →H / undo)
        ctrl.handle_action("2º");
        assert!(ctrl.is_second);
        ctrl.handle_action("→HMS");
        assert!(
            ctrl.is_second,
            "Le conversioni/voci di menu non devono disarmare 2º"
        );
        ctrl.handle_action("C");
        assert!(!ctrl.is_second, "Il tasto C consuma l'armamento di 2º");

        // 6. Il tasto dell'ANGOLO non consuma l'armamento: e' un tasto di modalita', come il
        //    commutatore di vista, e su macOS e GTK e' cablato a `toggle_angle_mode` diretto,
        //    fuori dall'imbuto dei tasti. Le tre UI devono comportarsi allo stesso modo.
        let angle_key = keys
            .iter()
            .find(|k| k.role == rpn_layout::KeyRole::Angle)
            .expect("tasto dell'angolo in vista Standard");
        ctrl.handle_action("2º");
        assert!(ctrl.is_second, "2º armato prima del tasto angolo");
        ctrl.execute_key(angle_key);
        assert!(
            ctrl.is_second,
            "il tasto dell'angolo non deve consumare l'armamento del 2º"
        );
    }

    #[test]
    fn test_all_181_surface_keys_dispatch_without_error() {
        let mut total_keys_dispatched = 0;

        for view in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let keys = interactive_keys_for_view(view, AngleMode::Deg);
            for key in &keys {
                let mut ctrl =
                    Win32Controller::new(view, AngleMode::Deg, Base::Dec, DisplayStyle::default());

                // Esegui a riposo
                ctrl.execute_key(key);

                // Esegui con 2º armato
                let mut ctrl_2nd =
                    Win32Controller::new(view, AngleMode::Deg, Base::Dec, DisplayStyle::default());
                ctrl_2nd.is_second = true;
                ctrl_2nd.execute_key(key);

                total_keys_dispatched += 1;
            }
        }

        assert_eq!(
            total_keys_dispatched, 201,
            "Tutti i 201 tasti della superficie grafica devono essere verificati dal dispatch"
        );
    }

    #[test]
    fn test_memory_keys_headless_semantics_fase_9m2() {
        let mut ctrl = Win32Controller::default();

        // 1. MS con X=42 poi MR dà 42
        ctrl.handle_action("4");
        ctrl.handle_action("2");
        ctrl.handle_action("MS");
        assert_eq!(ctrl.engine.registers()[0], Value::Real(42.0));
        ctrl.handle_action("C");
        assert_eq!(ctrl.engine.stack().len(), 0);
        ctrl.handle_action("MR");
        assert_eq!(ctrl.engine.stack(), &[Value::Real(42.0)]);

        // 2. M+ due volte con X=5 lascia 10 nel registro 0
        ctrl.engine.clear();
        ctrl.handle_action("0");
        ctrl.handle_action("MS"); // M = 0
        ctrl.handle_action("5");
        ctrl.handle_action("M+"); // M = 5
        ctrl.handle_action("5");
        ctrl.handle_action("M+"); // M = 10
        assert_eq!(ctrl.engine.registers()[0], Value::Real(10.0));

        // 3. M− con X=5 su 10 lascia 5
        ctrl.handle_action("5");
        ctrl.handle_action("M\u{2212}"); // M = 10 - 5 = 5
        assert_eq!(ctrl.engine.registers()[0], Value::Real(5.0));

        // 4. MS sovrascrive senza sommare
        ctrl.handle_action("9");
        ctrl.handle_action("9");
        ctrl.handle_action("MS");
        assert_eq!(ctrl.engine.registers()[0], Value::Real(99.0));

        // 5. STO 0 seguito da MR restituisce la stessa cella (registro 0 e M sono la stessa cosa)
        ctrl.engine.clear();
        ctrl.handle_action("7");
        ctrl.handle_action("STO");
        ctrl.handle_action("0");
        assert_eq!(ctrl.engine.registers()[0], Value::Real(7.0));
        ctrl.handle_action("C");
        ctrl.handle_action("MR");
        assert_eq!(ctrl.engine.stack(), &[Value::Real(7.0)]);

        // 6. MR fa il lift come RCL: se digiti 10 e poi premi MR (con registro 0 a 7),
        // il buffer 10 viene consolidato e MR viene impilato sopra -> stack: [10, 7]
        ctrl.engine.clear();
        ctrl.handle_action("7");
        ctrl.handle_action("MS"); // M = 7
        ctrl.handle_action("C");
        ctrl.handle_action("1");
        ctrl.handle_action("0");
        ctrl.handle_action("MR"); // buffer "10" consolidato, poi MR richiamato -> [10, 7]
        assert_eq!(ctrl.engine.stack(), &[Value::Real(10.0), Value::Real(7.0)]);

        // Premendo nuovamente MR, un altro 7 viene impilato sopra -> [10, 7, 7]
        ctrl.handle_action("MR");
        assert_eq!(
            ctrl.engine.stack(),
            &[Value::Real(10.0), Value::Real(7.0), Value::Real(7.0)]
        );
    }

    #[test]
    fn test_win32_tutte_le_scorciatoie_accendono_il_lampo_in_tutte_le_viste() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let table_buttons = buttons_for_view(mode);
            let interactive_keys = interactive_keys_for_view(mode, AngleMode::Deg);

            for btn in &table_buttons {
                if btn.shortcut.is_empty() {
                    continue;
                }

                let action = match btn.title {
                    "2º" => "2º",
                    "Std" | "Sci" | "Prog" => "toggle_view",
                    "DEG" | "RAD" | "GRAD" => "deg_rad_toggle",
                    "C" if mode == ViewMode::Programmer => "C_hex",
                    _ if btn.shortcut.starts_with("bit ") => btn.shortcut,
                    title => title,
                };

                let expected_key = interactive_keys
                    .iter()
                    .find(|k| {
                        (k.spec.x - btn.x).abs() < 1e-3 && (k.spec.y - btn.y).abs() < 1e-3
                    })
                    .unwrap_or_else(|| {
                        panic!(
                            "In {mode:?}, non trovato il tasto interattivo per '{}' alle coordinate ({}, {})",
                            btn.title, btn.x, btn.y
                        )
                    });

                let found_id = key_id_for_action(mode, AngleMode::Deg, action);
                assert!(
                    found_id.is_some(),
                    "In {mode:?}, non trovato il lampo per '{}' (azione '{}', scorciatoia '{}')",
                    btn.title,
                    action,
                    btn.shortcut
                );
                assert_eq!(
                    found_id.unwrap(),
                    expected_key.id,
                    "In {mode:?}, il lampo dell'azione '{}' deve corrispondere al tasto '{}'",
                    action,
                    btn.title
                );
            }
        }
    }

    #[test]
    fn test_win32_programmatore_secondo_funzione_risponde_e_arma() {
        // 1. Programmatore: il tasto 2º ha il lampo e arma lo stato (fase 9m2f)
        let mut ctrl_prog = Win32Controller::new(
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        );
        let id_prog = key_id_for_action(ViewMode::Programmer, AngleMode::Deg, "2º");
        assert_eq!(
            id_prog,
            Some("second"),
            "nel programmatore il lampo del tasto 2º deve trovare il tasto"
        );
        ctrl_prog.handle_action("2º");
        assert!(
            ctrl_prog.is_second,
            "nel programmatore il tasto 2º deve armare lo stato"
        );

        // 2. Standard: il tasto 2º ha il lampo e arma lo stato
        let mut ctrl_std = Win32Controller::new(
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        );
        let id_std = key_id_for_action(ViewMode::Standard, AngleMode::Deg, "2º");
        assert_eq!(
            id_std,
            Some("second"),
            "nello standard il lampo del tasto 2º deve trovare il tasto"
        );
        ctrl_std.handle_action("2º");
        assert!(
            ctrl_std.is_second,
            "nello standard il tasto 2º deve armare lo stato"
        );

        // 3. Scientifica: il tasto 2º ha il lampo e arma lo stato
        let mut ctrl_sci = Win32Controller::new(
            ViewMode::Scientific,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        );
        let id_sci = key_id_for_action(ViewMode::Scientific, AngleMode::Deg, "2º");
        assert_eq!(
            id_sci,
            Some("second"),
            "nella scientifica il lampo del tasto 2º deve trovare il tasto"
        );
        ctrl_sci.handle_action("2º");
        assert!(
            ctrl_sci.is_second,
            "nella scientifica il tasto 2º deve armare lo stato"
        );
    }

    #[test]
    fn test_programmatore_cifre_esadecimali_fase_9m2f() {
        // Due difetti trovati da Stefano (10/12/2026) provando l'app:
        // - la E in base HEX deve inserire la cifra esadecimale 14, non il numero di Nepero;
        // - le lettere A..F, quando la base non e' HEX, non devono fare nulla.
        let mut ctrl = Win32Controller::new(
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Hex,
            DisplayStyle::default(),
        );

        // 1. Base HEX: la E e' la cifra 14, non Nepero
        ctrl.engine.set_base(Base::Hex);
        ctrl.engine.set_number_mode(NumberMode::Integer);
        ctrl.handle_action("E");
        assert_eq!(
            ctrl.buffer.as_str(),
            "E",
            "in base HEX la E deve finire nel buffer come cifra"
        );
        assert!(
            ctrl.engine.stack().is_empty(),
            "in base HEX la E non deve applicare Nepero: pila {:?}",
            ctrl.engine.stack()
        );

        // 1b. e con enter la E vale 14, non 2.71828
        ctrl.handle_action("Enter");
        assert_eq!(
            ctrl.engine.top(),
            Some(Value::Int(14)),
            "in base HEX la E impilata deve valere 14"
        );

        // 2. Base DEC: le lettere A..F non devono fare nulla
        ctrl.engine.set_base(Base::Dec);
        ctrl.handle_action("C");
        for lettera in ["A", "B", "C_hex", "D", "E", "F"] {
            ctrl.handle_action(lettera);
            assert!(
                ctrl.buffer.is_empty(),
                "in base DEC la lettera {lettera} non deve scrivere nel buffer: {:?}",
                ctrl.buffer.as_str()
            );
            assert!(
                ctrl.engine.stack().is_empty(),
                "in base DEC la lettera {lettera} non deve toccare la pila"
            );
        }
    }

    #[test]
    fn test_programmatore_seconda_funzione_fase_9m2f() {
        let mut ctrl = Win32Controller::new(
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        );
        ctrl.engine.set_number_mode(NumberMode::Integer);

        // 1. Digita 42 e premi Enter: stack X = 42
        ctrl.handle_action("4");
        ctrl.handle_action("2");
        ctrl.handle_action("Enter");
        assert_eq!(
            ctrl.engine.top(),
            Some(Value::Int(42)),
            "la cima della pila deve essere 42"
        );

        // 2. Arma 2º nel programmatore: deve risultare armato
        assert!(!ctrl.is_second);
        ctrl.handle_action("2º");
        assert!(
            ctrl.is_second,
            "nel programmatore il tasto 2º deve risultare armato"
        );

        // 3. Con 2º armato, ⌫ deve fare CLX (azzera X a 0) e disarmare 2º
        ctrl.handle_action("⌫");
        assert_eq!(
            ctrl.engine.top(),
            Some(Value::Int(0)),
            "con 2º armato il tasto ⌫ deve azzerare X (CLX)"
        );
        assert!(
            !ctrl.is_second,
            "il tasto ⌫ deve consumare l'armamento one-shot del 2º"
        );

        // 4. Arma 2º e premi un altro tasto (es. '5'): deve disarmarsi
        ctrl.handle_action("2º");
        assert!(ctrl.is_second);
        ctrl.handle_action("5");
        assert!(
            !ctrl.is_second,
            "qualsiasi tasto deve disarmare il 2º (one-shot D24)"
        );
        assert_eq!(ctrl.buffer.as_str(), "5");

        // 5. Senza 2º armato, ⌫ cancella l'ultima cifra dal buffer
        ctrl.handle_action("⌫");
        assert!(ctrl.buffer.is_empty());
    }

    #[test]
    fn test_fase_9m3_win32_memory_indicator_visibility_and_behavior() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let mut ctrl =
                Win32Controller::new(mode, AngleMode::Deg, Base::Dec, DisplayStyle::default());

            // 1. All'avvio registro 0 = 0 -> M non è visibile
            assert!(
                !ctrl.is_memory_indicator_visible(),
                "All'avvio M deve essere nascosto nella vista {mode:?}"
            );

            // 2. 42 MS -> registro 0 = 42 != 0 -> M visibile
            ctrl.handle_action("4");
            ctrl.handle_action("2");
            ctrl.handle_action("MS");
            assert!(
                ctrl.is_memory_indicator_visible(),
                "M deve essere visibile dopo MS con 42 nella vista {mode:?}"
            );

            // 3. Clear ('C') pulisce lo stack ma preserva i registri: M resta visibile
            ctrl.handle_action("C");
            assert!(
                ctrl.is_memory_indicator_visible(),
                "M deve rimanere visibile dopo Clear (C) nella vista {mode:?}"
            );

            // 4. Azzeramento del registro 0 (0 MS) -> M si nasconde
            ctrl.handle_action("0");
            ctrl.handle_action("MS");
            assert!(
                !ctrl.is_memory_indicator_visible(),
                "M deve tornare nascosto dopo azzeramento del registro 0 nella vista {mode:?}"
            );

            // 5. Verifica con Undo: salva 99 in MS, poi annulla
            ctrl.handle_action("9");
            ctrl.handle_action("9");
            ctrl.handle_action("MS");
            assert!(
                ctrl.is_memory_indicator_visible(),
                "M deve essere visibile dopo 99 MS nella vista {mode:?}"
            );
            assert!(ctrl.undo());
            assert!(
                !ctrl.is_memory_indicator_visible(),
                "M deve tornare nascosto dopo annullamento con Undo nella vista {mode:?}"
            );
        }
    }

    #[test]
    fn test_fase_9m3_win32_registers_persistence_roundtrip() {
        use crate::prefs::{load_preferences, with_injected_config_dir};
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(200);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_dir = PathBuf::from("target/dumps").join(format!("test_win32_pers_{n}"));
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            let mut ctrl = Win32Controller {
                auto_save_registers: true,
                ..Default::default()
            };

            // 1. MS con X = 42
            ctrl.handle_action("4");
            ctrl.handle_action("2");
            ctrl.handle_action("MS");

            // 2. STO 7 con X = 15
            ctrl.handle_action("1");
            ctrl.handle_action("5");
            ctrl.handle_action("STO");
            ctrl.handle_action("7");

            // Rilettura dalle preferenze salvate
            let loaded = load_preferences();
            assert_eq!(
                loaded.registers[0],
                Value::Real(42.0),
                "Registro 0 deve valere Real(42.0)"
            );
            assert_eq!(
                loaded.registers[7],
                Value::Real(15.0),
                "Registro 7 deve valere Real(15.0)"
            );
            for i in [1, 2, 3, 4, 5, 6, 8, 9] {
                assert_eq!(
                    loaded.registers[i],
                    Value::Real(0.0),
                    "Registro {i} deve valere Real(0.0)"
                );
            }

            // 3. Nuova istanza ripristinata con i registri caricati
            let mut ctrl2 = Win32Controller::default();
            ctrl2.engine.restore_registers(loaded.registers);
            assert!(
                ctrl2.is_memory_indicator_visible(),
                "All'avvio con registro 0 ripristinato a 42, M deve essere visibile"
            );

            // MR richiama 42
            ctrl2.handle_action("MR");
            assert_eq!(ctrl2.current_display_text(), "42");

            // RCL 7 richiama 15
            ctrl2.handle_action("RCL");
            ctrl2.handle_action("7");
            assert_eq!(ctrl2.current_display_text(), "15");
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_9n2_win32_esponente_ee_nelle_ui() {
        let mut ctrl = Win32Controller::new(
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            DisplayStyle::default(),
        );

        // 1. Digitando 1, ., 2, 3, EE, 5 il display mostra 1.23e5
        ctrl.handle_action("1");
        ctrl.handle_action(".");
        ctrl.handle_action("2");
        ctrl.handle_action("3");
        assert_eq!(ctrl.current_display_text(), "1.23");

        ctrl.handle_action("EE");
        assert_eq!(ctrl.current_display_text(), "1.23e");

        ctrl.handle_action("5");
        assert_eq!(ctrl.current_display_text(), "1.23e5");

        // 2. +/- dentro l'esponente mostra 1.23e-5
        ctrl.handle_action("+/−");
        assert_eq!(ctrl.current_display_text(), "1.23e-5");

        // 3. ⌫ nell'esponente torna alla mantissa
        ctrl.handle_action("⌫");
        assert_eq!(ctrl.current_display_text(), "1.23e-");
        ctrl.handle_action("⌫");
        assert_eq!(ctrl.current_display_text(), "1.23e");
        ctrl.handle_action("⌫");
        assert_eq!(ctrl.current_display_text(), "1.23");
        ctrl.handle_action("⌫");
        assert_eq!(ctrl.current_display_text(), "1.2");

        // 4. EE su campo vuoto non cambia niente
        ctrl.handle_action("Clear");
        assert_eq!(ctrl.current_display_text(), "0");
        assert!(ctrl.engine.stack().is_empty());
        ctrl.handle_action("EE");
        assert_eq!(ctrl.current_display_text(), "0");
        assert!(ctrl.engine.stack().is_empty());
        assert!(ctrl.engine.digit_entry().is_empty());

        // 5. Nello standard 1.23EE5 × 2 fa 246000
        ctrl.handle_action("1");
        ctrl.handle_action(".");
        ctrl.handle_action("2");
        ctrl.handle_action("3");
        ctrl.handle_action("EE");
        ctrl.handle_action("5");
        assert_eq!(ctrl.current_display_text(), "1.23e5");

        ctrl.handle_action("enter");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(123000.0)));

        ctrl.handle_action("2");
        assert_eq!(ctrl.current_display_text(), "2");

        ctrl.handle_action("×");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(246000.0)));
        assert_eq!(ctrl.current_display_text(), "246000");

        // 6. La nuova etichetta "Exp" funziona identicamente al token storico "EE"
        ctrl.handle_action("Clear");
        ctrl.handle_action("2");
        ctrl.handle_action("Exp");
        ctrl.handle_action("3");
        assert_eq!(ctrl.current_display_text(), "2e3");
        ctrl.handle_action("enter");
        assert_eq!(ctrl.engine.top(), Some(Value::Real(2000.0)));
    }

    #[test]
    fn test_fase_9e_error_message_in_fascia() {
        let mut ctrl = Win32Controller::default();

        // 1. Prima di qualunque errore la fascia mostra il formato e la pila come sempre
        assert_eq!(ctrl.error_message(), None);
        assert_eq!(ctrl.fascia_text(), "STACK: 0");

        // 2. "5", "Enter", "0", "÷" -> divisione per zero, pila intatta
        ctrl.handle_action("5");
        ctrl.handle_action("Enter");
        ctrl.handle_action("0");
        ctrl.handle_action("÷");

        assert_eq!(ctrl.error_message(), Some("divisione per zero"));
        assert_eq!(ctrl.fascia_text(), "divisione per zero");
        assert_eq!(
            ctrl.engine.stack(),
            &[Value::Real(5.0), Value::Real(0.0)],
            "La pila deve rimanere intatta con i due operandi (transazionale) dopo l'errore"
        );

        // 3. Dopo, "7" -> il messaggio è sparito e il 7 è entrato (il display lo mostra)
        ctrl.handle_action("7");
        assert_eq!(ctrl.error_message(), None);
        assert_eq!(ctrl.current_display_text(), "7");
        assert_eq!(ctrl.fascia_text(), "STACK: 2");

        // 4. Un secondo errore sostituisce il messaggio: "2 5 nCr" -> "errore di dominio"
        ctrl.handle_action("Clear");
        assert_eq!(ctrl.error_message(), None);
        assert_eq!(ctrl.fascia_text(), "STACK: 0");

        ctrl.handle_action("2");
        ctrl.handle_action("Enter");
        ctrl.handle_action("5");
        ctrl.handle_action("nCr");

        assert_eq!(ctrl.error_message(), Some("errore di dominio"));
        assert_eq!(ctrl.fascia_text(), "errore di dominio");

        // 5. Un tasto successivo rimuove l'errore
        ctrl.handle_action("9");
        assert_eq!(ctrl.error_message(), None);
        assert_eq!(ctrl.current_display_text(), "9");
    }

    #[test]
    fn test_fase_9e2_finalizzazione_errore_in_fascia_win32() {
        use rpn_core::RpnError;

        let mut ctrl = Win32Controller::default();

        let expected_err = RpnError::BadNumber {
            token: "1e400".to_string(),
        }
        .to_string();

        // 1. Digita 1, EE, 4, 0, 0 e poi π: la fascia mostra il messaggio d'errore di RpnError
        ctrl.handle_action("1");
        ctrl.handle_action("EE");
        ctrl.handle_action("4");
        ctrl.handle_action("0");
        ctrl.handle_action("0");
        assert_eq!(ctrl.current_display_text(), "1e400");
        assert_eq!(ctrl.error_message(), None);

        ctrl.handle_action("π");

        assert_eq!(ctrl.error_message(), Some(expected_err.as_str()));
        assert_eq!(ctrl.fascia_text(), expected_err);
        assert!(
            ctrl.engine.stack().is_empty(),
            "La pila non deve cambiare dopo l'errore di finalizzazione"
        );

        // 2. Il tasto dopo cancella il messaggio
        ctrl.handle_action("7");
        assert_eq!(ctrl.error_message(), None);
        assert_eq!(ctrl.current_display_text(), "7");
        assert_eq!(ctrl.fascia_text(), "STACK: 0");

        // 3. Caso in cui la finalizzazione riesce: 1 EE 2 poi π
        ctrl.handle_action("Clear");
        assert_eq!(ctrl.error_message(), None);
        assert!(ctrl.engine.stack().is_empty());

        ctrl.handle_action("1");
        ctrl.handle_action("EE");
        ctrl.handle_action("2");
        ctrl.handle_action("π");

        assert_eq!(ctrl.error_message(), None);
        assert_eq!(ctrl.engine.stack().len(), 2);
        assert_eq!(ctrl.engine.stack()[0], Value::Real(100.0));
        assert_eq!(ctrl.engine.stack()[1], Value::Real(std::f64::consts::PI));
        assert_eq!(ctrl.fascia_text(), "STACK: 2");

        // 4. Anche STO dopo 1 EE 400 mostra l'errore e non altera la pila
        ctrl.handle_action("Clear");
        ctrl.handle_action("1");
        ctrl.handle_action("EE");
        ctrl.handle_action("4");
        ctrl.handle_action("0");
        ctrl.handle_action("0");
        ctrl.handle_action("STO");

        assert_eq!(ctrl.error_message(), Some(expected_err.as_str()));
        assert_eq!(ctrl.fascia_text(), expected_err);
        assert!(ctrl.engine.stack().is_empty());

        // 5. Tasto dopo cancella il messaggio
        ctrl.handle_action("8");
        assert_eq!(ctrl.error_message(), None);
    }

    /// Fase 9e3: Le costanti di disegno del messaggio d'errore Win32 usano il nuovo corpo FONT_SIZE_ERROR_NOTICE
    /// (17 pt) e l'altezza del rettangolo di disegno (almeno 24 pt) senza numeri magici hardcoded.
    #[test]
    fn test_fase_9e3_win32_error_notice_drawing_constants() {
        const {
            assert!(
                WIN32_FONT_SIZE_ERROR_NOTICE == 17.0,
                "Il corpo del messaggio d'errore in Win32 deve essere 17 pt"
            );
            assert!(
                WIN32_FONT_SIZE_ERROR_NOTICE == FONT_SIZE_ERROR_NOTICE,
                "La costante Win32 deve coincidere con FONT_SIZE_ERROR_NOTICE di rpn-layout"
            );
            assert!(
                WIN32_ERROR_NOTICE_RECT_HEIGHT >= 24.0,
                "L'altezza del rettangolo di disegno dell'errore deve essere almeno 24 pt"
            );
            assert!(
                WIN32_ERROR_NOTICE_RECT_HEIGHT == ERROR_NOTICE_BOX_HEIGHT,
                "L'altezza del rettangolo deve coincidere con ERROR_NOTICE_BOX_HEIGHT di rpn-layout"
            );
        }
    }

    // =========================================================================
    // FASE 10b: SCALA, RIDIMENSIONAMENTO E HIT-TESTING PER WIN32
    // =========================================================================

    /// Fase 10b: a s = 1.0 (Scale::ONE), i rect dei tasti, le geometrie e le dimensioni
    /// coincidono esattamente con quelli della tavola 1x (nessuna regressione).
    #[test]
    fn test_fase_10b_scale_1_0_coincide_con_tavola_1x() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let orig_buttons = buttons_for_view(mode);
            let scaled_buttons = buttons_for_view_scaled(mode, Scale::ONE);
            assert_eq!(orig_buttons, scaled_buttons);

            let orig_keys = interactive_keys_for_view(mode, AngleMode::Deg);
            let scaled_keys = interactive_keys_for_view_scaled(mode, AngleMode::Deg, Scale::ONE);
            assert_eq!(orig_keys.len(), scaled_keys.len());

            for (orig, scaled) in orig_keys.iter().zip(scaled_keys.iter()) {
                assert_eq!(orig.id, scaled.id);
                assert_eq!(orig.spec, scaled.spec);
                assert_eq!(orig.rect(), scaled.rect());
                assert_eq!(orig.rect(), orig.spec.rect());
                assert_eq!(scaled.rect(), scaled.spec.rect());
            }

            // Dimensioni finestra e display a scala 1x
            let (w_1x, h_1x) = window_size_for_view(mode, Scale::ONE);
            assert_eq!(w_1x, mode.window_width());
            assert_eq!(h_1x, mode.window_height());
            assert_eq!(
                display_base_y_for_view(mode, Scale::ONE),
                mode.display_base_y()
            );

            let (dim_w, dim_h) = window_dimensions_for_view(mode);
            let (dim_scaled_w, dim_scaled_h) =
                scaled_window_dimensions_for_view_and_scale(mode, 96, Scale::ONE);
            assert_eq!(dim_w, dim_scaled_w);
            assert_eq!(dim_h, dim_scaled_h);

            // Hit-testing a scala 1.0 coincide con hit_test_dip standard
            for key in &orig_keys {
                let (cx, cy) = key.center_win_dip(mode.window_height());
                let hit_std = hit_test_dip(mode, AngleMode::Deg, cx, cy);
                let hit_s1 = hit_test_dip_scaled(mode, AngleMode::Deg, Scale::ONE, cx, cy);
                assert_eq!(hit_std.map(|k| k.id), Some(key.id));
                assert_eq!(hit_s1.map(|k| k.id), Some(key.id));
            }
        }
    }

    /// Fase 10b: a s = 1.5 e s = 0.75, i rect derivano dalla tavola scalata,
    /// il centro scalato di ogni tasto colpisce quel tasto e nessun altro
    /// (hit-testing coerente col disegno), e non vi è alcuna sovrapposizione tra tasti.
    #[test]
    fn test_fase_10b_scale_1_5_e_0_75_rect_hit_testing_e_nessuna_sovrapposizione() {
        let test_scales = [Scale::new(1.5), Scale::new(0.75)];

        for scale in test_scales {
            let s_factor = scale.factor();

            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let orig_keys = interactive_keys_for_view(mode, AngleMode::Deg);
                let scaled_keys = interactive_keys_for_view_scaled(mode, AngleMode::Deg, scale);
                assert_eq!(orig_keys.len(), scaled_keys.len());

                let win_h_scaled = window_height_for_view(mode, scale);

                // 1. Verifica proporzionalità dei rect
                for (orig, scaled) in orig_keys.iter().zip(scaled_keys.iter()) {
                    assert_eq!(orig.id, scaled.id);
                    assert!((scaled.spec.x - orig.spec.x * s_factor).abs() < 1e-9);
                    assert!((scaled.spec.y - orig.spec.y * s_factor).abs() < 1e-9);
                    assert!((scaled.spec.width - orig.spec.width * s_factor).abs() < 1e-9);
                    assert!((scaled.spec.height - orig.spec.height * s_factor).abs() < 1e-9);

                    assert_eq!(scaled.rect(), orig.rect().scaled(scale));
                }

                // 2. Verifica hit-testing logico DIP: ogni centro scalato colpisce quel tasto
                for key in &scaled_keys {
                    let (cx, cy) = key.center_win_dip(win_h_scaled);
                    let hit = hit_test_dip_scaled(mode, AngleMode::Deg, scale, cx, cy);
                    assert!(
                        hit.is_some(),
                        "Hit-testing fallito per tasto '{}' in {mode:?} a scala {s_factor} al centro ({cx}, {cy})",
                        key.id
                    );
                    let hit_key = hit.unwrap();
                    assert_eq!(
                        hit_key.id, key.id,
                        "Il centro di '{}' ha colpito un altro tasto: '{}'",
                        key.id, hit_key.id
                    );
                    assert_eq!(hit_key.spec.title, key.spec.title);
                }

                // 3. Verifica hit-testing fisico pixel a diversi valori DPI (96, 144, 192)
                for dpi in [96, 144, 192] {
                    let dpi_factor = dpi as f64 / 96.0;
                    for key in &scaled_keys {
                        let (cx, cy) = key.center_win_dip(win_h_scaled);
                        let px_x = (cx * dpi_factor).round() as i32;
                        let px_y = (cy * dpi_factor).round() as i32;
                        let hit_px =
                            hit_test_pixel_scaled(mode, AngleMode::Deg, scale, px_x, px_y, dpi);
                        assert!(
                            hit_px.is_some(),
                            "Hit-testing pixel fallito per '{}' a scala {s_factor}, DPI {dpi} at ({px_x}, {px_y})",
                            key.id
                        );
                        assert_eq!(hit_px.unwrap().id, key.id);
                    }
                }

                // 4. Verifica assenza di sovrapposizioni tra tasti scalati
                for i in 0..scaled_keys.len() {
                    let r_i = scaled_keys[i].win_rect_dip(win_h_scaled);
                    for j in (i + 1)..scaled_keys.len() {
                        let r_j = scaled_keys[j].win_rect_dip(win_h_scaled);
                        let overlap = r_i.x < r_j.x + r_j.width
                            && r_i.x + r_i.width > r_j.x
                            && r_i.y < r_j.y + r_j.height
                            && r_i.y + r_i.height > r_j.y;
                        assert!(
                            !overlap,
                            "Sovrapposizione rilevata in {mode:?} a scala {s_factor} tra '{}' ({:?}) e '{}' ({:?})",
                            scaled_keys[i].id, r_i, scaled_keys[j].id, r_j
                        );
                    }
                }
            }
        }
    }

    /// Fase 10b: dimensioni della finestra e base del display seguono
    /// window_size_for_view e display_base_y_for_view scalati.
    #[test]
    fn test_fase_10b_finestra_e_display_scalati() {
        for scale in [
            Scale::new(0.6),
            Scale::new(0.75),
            Scale::ONE,
            Scale::new(1.5),
            Scale::new(2.0),
            Scale::new(2.5),
        ] {
            let s = scale.factor();

            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let (w, h) = window_size_for_view(mode, scale);
                assert!((w - mode.window_width() * s).abs() < 1e-9);
                assert!((h - mode.window_height() * s).abs() < 1e-9);

                let base_y = display_base_y_for_view(mode, scale);
                assert!((base_y - mode.display_base_y() * s).abs() < 1e-9);

                let disp_h = display_height_for_view(mode, scale);
                let orig_disp_h = mode.window_height() - mode.display_base_y();
                assert!((disp_h - orig_disp_h * s).abs() < 1e-9);

                // Verifica conversioni in pixel per l'API Win32
                let (px_w, px_h) = scaled_window_dimensions_for_view_and_scale(mode, 96, scale);
                assert_eq!(px_w, (mode.window_width() * s).round() as i32);
                assert_eq!(px_h, (mode.window_height() * s).round() as i32);
            }
        }
    }

    /// Fase 10b: la dimensione del font di disegno per un tasto è font_size x scala.
    #[test]
    fn test_fase_10b_font_scalati_proporzionalmente() {
        for scale in [
            Scale::new(0.6),
            Scale::new(0.75),
            Scale::new(1.25),
            Scale::new(1.5),
            Scale::new(2.0),
            Scale::new(2.5),
        ] {
            let s = scale.factor();

            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let orig_keys = interactive_keys_for_view(mode, AngleMode::Deg);
                let scaled_keys = interactive_keys_for_view_scaled(mode, AngleMode::Deg, scale);

                for (orig, scaled) in orig_keys.iter().zip(scaled_keys.iter()) {
                    let expected_font = orig.spec.font_size * s;
                    assert!(
                        (scaled.spec.font_size - expected_font).abs() < 1e-9,
                        "Font size mismatch per tasto '{}' in {mode:?}: atteso {expected_font}, ottenuto {}",
                        orig.id,
                        scaled.spec.font_size
                    );
                }

                // Verifica delle costanti di font per etichette doppie e fasce
                assert!((scale.apply(13.0) - 13.0 * s).abs() < 1e-9);
                assert!((scale.apply(20.0) - 20.0 * s).abs() < 1e-9);
                assert!(
                    (scale.apply(WIN32_FONT_SIZE_ERROR_NOTICE as f64)
                        - (WIN32_FONT_SIZE_ERROR_NOTICE as f64) * s)
                        .abs()
                        < 1e-9
                );
            }
        }
    }

    /// Fase 10b: calcolo della scala dalla dimensione del cliente e aspetto bloccato (min tra cw e ch).
    #[test]
    fn test_fase_10b_calcolo_scala_da_dimensione_cliente_e_aspetto_bloccato() {
        // 1. A 96 DPI, dimensioni standard 528x660 producono esattamente scala 1.0
        let s_std = calculate_scale_from_client_size(ViewMode::Standard, 528, 660, 96);
        assert_eq!(s_std, Scale::ONE);
        assert_eq!(s_std.factor(), 1.0);

        // 2. A 144 DPI (150%), dimensioni fisiche scalate producono esattamente scala 1.0 (nessuna regressione)
        let s_150dpi = calculate_scale_from_client_size(ViewMode::Standard, 792, 990, 144);
        assert_eq!(s_150dpi, Scale::ONE);
        assert_eq!(s_150dpi.factor(), 1.0);

        // 3. Ridimensionamento proporzionale 1.5x e 0.75x a 96 DPI
        let s_1_5x = calculate_scale_from_client_size(ViewMode::Standard, 792, 990, 96);
        assert_eq!(s_1_5x, Scale::new(1.5));
        assert_eq!(s_1_5x.factor(), 1.5);

        let s_0_75x = calculate_scale_from_client_size(ViewMode::Standard, 396, 495, 96);
        assert_eq!(s_0_75x, Scale::new(0.75));
        assert_eq!(s_0_75x.factor(), 0.75);

        // 4. Aspetto bloccato: se la larghezza cresce più dell'altezza (es. 1000x660),
        // la scala è vincolata dall'altezza (min = 1.0)
        let s_locked_w = calculate_scale_from_client_size(ViewMode::Standard, 1000, 660, 96);
        assert_eq!(s_locked_w, Scale::ONE);

        // Se l'altezza cresce più della larghezza (es. 528x1200),
        // la scala è vincolata dalla larghezza (min = 1.0)
        let s_locked_h = calculate_scale_from_client_size(ViewMode::Standard, 528, 1200, 96);
        assert_eq!(s_locked_h, Scale::ONE);

        // 5. Clamping ai limiti Scale::MIN (0.6) e Scale::MAX (2.5)
        let s_min = calculate_scale_from_client_size(ViewMode::Standard, 100, 100, 96);
        assert_eq!(s_min.factor(), Scale::MIN);

        let s_max = calculate_scale_from_client_size(ViewMode::Standard, 5000, 5000, 96);
        assert_eq!(s_max.factor(), Scale::MAX);

        // 6. Vista Scientifica (528x780) e Programmatore (528x840)
        assert_eq!(
            calculate_scale_from_client_size(ViewMode::Scientific, 528, 780, 96),
            Scale::ONE
        );
        assert_eq!(
            calculate_scale_from_client_size(ViewMode::Programmer, 528, 840, 96),
            Scale::ONE
        );
    }

    #[test]
    fn test_fase_10e_win32_boot_reads_scale_preference() {
        use crate::prefs::{load_pref_scale, save_pref_scale, with_injected_config_dir};
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(300);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "test_win32_scale_boot_{}_{now}_{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            // 1. Senza preferenza esplicita, la scala iniziale è 1.0
            assert_eq!(load_pref_scale(), 1.0);

            // 2. Salvataggio della preferenza di scala a 1.5
            save_pref_scale(1.5);
            assert_eq!(load_pref_scale(), 1.5);

            // 3. Al boot, il controller nasce con la scala letta dalle preferenze (1.5 e non 1.0)
            let ctrl = Win32Controller::default();
            assert_eq!(
                ctrl.scale,
                Scale::new(1.5),
                "Al boot Win32Controller deve ripartire dalla scala 1.5 delle preferenze"
            );

            // 4. Verifica che le dimensioni della finestra non restino a 1x (528x660) ma siano scalate a 1.5x (792x990 a 96 DPI)
            let (target_w, target_h) =
                scaled_window_dimensions_for_view_and_scale(ViewMode::Standard, 96, ctrl.scale);
            let (orig_w, orig_h) = scaled_window_dimensions_for_view(ViewMode::Standard, 96);
            assert_eq!(orig_w, 528);
            assert_eq!(orig_h, 660);
            assert_eq!(target_w, 792);
            assert_eq!(target_h, 990);
            assert!(target_w > orig_w);
            assert!(target_h > orig_h);
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_10e_win32_corrupt_and_out_of_bounds_preference() {
        use crate::prefs::{
            load_pref_scale, load_preferences, save_pref_scale, with_injected_config_dir,
        };
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(400);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "test_win32_scale_corrupt_{}_{now}_{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            // 1. Scrittura manuale di un valore corrotto nel file INI
            let ini_path = temp_dir.join("prefs.ini");
            std::fs::write(
                &ini_path,
                "[preferences]\nview_mode = scientific\nscale = invalid_alien_float\n",
            )
            .expect("scrittura ini corrotto");

            assert_eq!(
                load_pref_scale(),
                1.0,
                "Una scala corrotta deve ripiegare su 1.0"
            );
            let ctrl = Win32Controller::default();
            assert_eq!(ctrl.scale, Scale::ONE);

            // Il resto delle preferenze sopravvive
            let prefs = load_preferences();
            assert_eq!(prefs.view_mode, ViewMode::Scientific);
            assert_eq!(prefs.scale, 1.0);

            // 2. Valore fuori dai limiti: sotto 0.6 viene clampato a Scale::MIN (0.6)
            save_pref_scale(0.2);
            assert_eq!(load_pref_scale(), Scale::MIN);

            // 3. Valore sopra 2.5 viene clampato a Scale::MAX (2.5)
            save_pref_scale(4.5);
            assert_eq!(load_pref_scale(), Scale::MAX);
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_10e_win32_save_on_exit_size_move() {
        use crate::prefs::{load_pref_scale, load_preferences, with_injected_config_dir};
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(500);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "test_win32_scale_save_{}_{now}_{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            let mut ctrl = Win32Controller::default();
            assert_eq!(load_pref_scale(), 1.0);

            // Simula ridimensionamento finestra a scala 1.75 e ricezione di WM_EXITSIZEMOVE
            ctrl.set_scale(Scale::new(1.75));
            assert_eq!(ctrl.scale, Scale::new(1.75));

            ctrl.handle_exit_size_move();
            assert_eq!(
                load_pref_scale(),
                1.75,
                "Su WM_EXITSIZEMOVE la nuova scala 1.75 deve essere salvata nelle preferenze"
            );
            assert_eq!(load_preferences().scale, 1.75);
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
