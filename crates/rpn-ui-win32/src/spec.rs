//! Specifiche dei controlli, geometrie e macchina a stati per la UI Win32.
//!
//! Questo modulo adotta le definizioni canoniche di `rpn-layout` ed è eseguibile
//! ed esaminabile in modalità headless in qualsiasi ambiente, inclusa la CI senza display.

#![allow(dead_code)]

pub use rpn_layout::*;

use rpn_core::{Command, Engine, Op, Value};

// Costanti geometriche convertite in i32 per uso nativo con l'API Win32
pub const WINDOW_WIDTH_STANDARD_I32: i32 = WINDOW_WIDTH_STANDARD as i32;
pub const WINDOW_WIDTH_SCIENTIFIC_I32: i32 = WINDOW_WIDTH_SCIENTIFIC as i32;
pub const WINDOW_WIDTH_PROGRAMMER_I32: i32 = WINDOW_WIDTH_PROGRAMMER as i32;
pub const WINDOW_HEIGHT_STANDARD_I32: i32 = WINDOW_HEIGHT_STANDARD as i32;
pub const WINDOW_HEIGHT_SCIENTIFIC_I32: i32 = WINDOW_HEIGHT_SCIENTIFIC as i32;
pub const WINDOW_HEIGHT_PROGRAMMER_I32: i32 = WINDOW_HEIGHT_PROGRAMMER as i32;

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
/// per una determinata modalità di visualizzazione e un valore DPI.
#[must_use]
pub fn scaled_window_dimensions_for_view(mode: ViewMode, dpi: u32) -> (i32, i32) {
    let (w, h) = match mode {
        ViewMode::Standard => (WINDOW_WIDTH_STANDARD, WINDOW_HEIGHT_STANDARD),
        ViewMode::Scientific => (WINDOW_WIDTH_SCIENTIFIC, WINDOW_HEIGHT_SCIENTIFIC),
        ViewMode::Programmer => (WINDOW_WIDTH_PROGRAMMER, WINDOW_HEIGHT_PROGRAMMER),
    };
    (scale_dip(w, dpi), scale_dip(h, dpi))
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
            'c' | 'C' => return Some("C"),
            'd' | 'D' => return Some("D"),
            'e' | 'E' => return Some("E"),
            'f' | 'F' => return Some("F"),
            _ => {}
        }
    }

    // 3. Tasti di controllo, clear, fattoriale e mappatura standard
    match ch {
        '\r' | '\n' | '\u{3}' | '=' => Some("enter"),
        '\u{8}' | '\u{7f}' => Some("⌫"),
        '\u{1b}' => Some("C"),
        'c' => Some("C"), // 'c' minuscolo pulisce (clear) in Standard/Scientifica
        '!' => Some("!"), // Fattoriale (con Shift su tastiera italiana: Shift+1)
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
                "C" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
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
            if !buffer.is_empty() {
                let x = buffer.to_string();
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
    fn test_coordinate_conversion_to_win_y() {
        // Standard window: height = 660
        // Keypad row 0: y = 16, height = 76 => win_y = 660 - 16 - 76 = 568
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 16.0, 76.0), 568);

        // Keypad row 4: y = 352, height = 76 => win_y = 660 - 352 - 76 = 232
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 352.0, 76.0), 232);

        // Capsules: y = 440, height = 28 => win_y = 660 - 440 - 28 = 192
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 440.0, 28.0), 192);

        // Scientific window: height = 744
        // Capsules: y = 524, height = 28 => win_y = 744 - 524 - 28 = 192
        assert_eq!(to_win_y(WINDOW_HEIGHT_SCIENTIFIC, 524.0, 28.0), 192);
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
            (444, 660),
            "96 DPI: Standard 444x660"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Scientific, 96),
            (528, 744),
            "96 DPI: Scientifica 528x744"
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
            (666, 990),
            "144 DPI (150%): Standard 666x990"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Scientific, 144),
            (792, 1116),
            "144 DPI (150%): Scientifica 792x1116"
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
            (888, 1320),
            "192 DPI (200%): Standard 888x1320"
        );
        assert_eq!(
            scaled_window_dimensions_for_view(ViewMode::Scientific, 192),
            (1056, 1488),
            "192 DPI (200%): Scientifica 1056x1488"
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
        // 96 DPI: 660 - 16 - 76 = 568
        assert_eq!(to_win_y_dpi(660, 16.0, 76.0, 96), 568);
        // 144 DPI: 990 - 24 - 114 = 852
        assert_eq!(to_win_y_dpi(990, 16.0, 76.0, 144), 852);
        // 192 DPI: 1320 - 32 - 152 = 1136
        assert_eq!(to_win_y_dpi(1320, 16.0, 76.0, 192), 1136);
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
            Some("enter")
        );
        assert_eq!(
            translate_char_to_action('\n', plain, ViewMode::Standard),
            Some("enter")
        );
        assert_eq!(
            translate_char_to_action('\u{8}', plain, ViewMode::Standard),
            Some("⌫")
        );
        assert_eq!(
            translate_char_to_action('\u{1b}', plain, ViewMode::Standard),
            Some("C")
        );
        assert_eq!(
            translate_char_to_action('c', plain, ViewMode::Standard),
            Some("C")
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

        // 7. Vista Programmatore: cifre esadecimali A-F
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
            Some("C")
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
}
