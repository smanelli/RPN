//! Specifiche dei pulsanti, geometrie e macchina a stati per la UI GTK.
//!
//! Questo modulo adotta le definizioni canoniche di `rpn-layout` ed è eseguibile
//! ed esaminabile in modalità headless in qualsiasi ambiente, inclusa la CI senza display.

pub use rpn_layout::*;

use rpn_core::{Command, Engine, Op, Value};

// Costanti geometriche convertite in i32 per uso nativo con GTK4
#[allow(dead_code)]
pub const WINDOW_WIDTH_STANDARD_I32: i32 = WINDOW_WIDTH_STANDARD as i32;
#[allow(dead_code)]
pub const WINDOW_WIDTH_SCIENTIFIC_I32: i32 = WINDOW_WIDTH_SCIENTIFIC as i32;
#[allow(dead_code)]
pub const WINDOW_WIDTH_PROGRAMMER_I32: i32 = WINDOW_WIDTH_PROGRAMMER as i32;
#[allow(dead_code)]
pub const WINDOW_HEIGHT_STANDARD_I32: i32 = WINDOW_HEIGHT_STANDARD as i32;
#[allow(dead_code)]
pub const WINDOW_HEIGHT_SCIENTIFIC_I32: i32 = WINDOW_HEIGHT_SCIENTIFIC as i32;
#[allow(dead_code)]
pub const WINDOW_HEIGHT_PROGRAMMER_I32: i32 = WINDOW_HEIGHT_PROGRAMMER as i32;
#[allow(dead_code)]
pub const WINDOW_HEIGHT_I32: i32 = WINDOW_HEIGHT as i32;

/// Prefissi identificativi delle 4 righe del display dall'alto in basso (T:, Z:, Y:, X:).
pub const DISPLAY_ROW_PREFIXES: [&str; 4] = ["T:", "Z:", "Y:", "X:"];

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

/// Calcola il testo delle 4 righe del display (X, Y, Z, T) a partire dallo stato dell'engine, del buffer e del pending state.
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

/// Risolve l'elenco delle azioni con cui un pulsante della tavola deve poter lampeggiare in GTK.
#[cfg_attr(not(test), allow(dead_code))]
#[must_use]
pub fn registered_actions_for_spec(spec: &ButtonSpec, view: ViewMode) -> Vec<&'static str> {
    match spec.title {
        "2º" => vec!["2º"],
        "Std" | "Sci" | "Prog" => vec!["toggle_view", "view_toggle"],
        "DEG" | "RAD" | "GRAD" => vec!["deg_rad_toggle"],
        "C" if view == ViewMode::Programmer => vec!["C_hex"],
        "⌫" => vec!["⌫", "CLX"],
        "1" => vec!["1", "π"],
        "2" => vec!["2", "e"],
        _ if spec.shortcut.starts_with("bit ") => vec![spec.shortcut],
        title => {
            if let Some(slot) = rpn_layout::SCI_SLOTS
                .iter()
                .find(|s| s.level1_title == title)
            {
                vec![slot.level1_title, slot.level2_title]
            } else if matches!(title, "HEX" | "DEC" | "OCT" | "BIN") {
                vec![title, spec.shortcut]
            } else {
                vec![title]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rpn_core::rpn_catalog::{
        CONSTANTS, CONVERSIONS, Constant, Conversion, ConversionKind, FAMILIES, Family,
    };
    use rpn_layout::{ViewMode, buttons_for_view, second_button_spec_for_mode};

    #[test]
    fn test_gtk_menu_counts_and_labels_match_catalog() {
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
    fn test_gtk_conversion_index_not_off_by_one() {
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
    fn test_gtk_menu_divergence_fails_when_catalog_changes() {
        // Aggiungiamo temporaneamente una voce in memoria nel catalogo di prova
        let extra_conv = Conversion {
            from: "parsec",
            to: "anno luce",
            symbol_from: "pc",
            symbol_to: "ly",
            kind: ConversionKind::Linear(3.26156),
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
        // Dimostra che l'elenco costruito cambia di conseguenza (11 famiglie invece di 10)
        assert_eq!(augmented_menu.len(), 11);
        assert_ne!(augmented_menu.len(), FAMILIES.len());

        let total_aug_items: usize = augmented_menu.iter().map(|f| f.items.len()).sum();
        assert_eq!(total_aug_items, CONVERSIONS.len() + 1);
        assert_ne!(total_aug_items, CONVERSIONS.len());

        // Costanti con voce aggiuntiva in memoria
        let extra_const = Constant {
            symbol: "mu_0",
            name: "permeabilità magnetica del vuoto",
            value: 1.25663706212e-6,
            unit: "N/A²",
        };
        let mut dynamic_constants = CONSTANTS.to_vec();
        dynamic_constants.push(extra_const);

        let augmented_constants = build_constant_menu_spec(&dynamic_constants);
        assert_eq!(augmented_constants.len(), 11);
        assert_ne!(augmented_constants.len(), CONSTANTS.len());
    }

    #[test]
    fn test_gtk_action_independent_of_displayed_label() {
        // Verifica che l'azione eseguita sia determinata puramente dall'indice (parametro numerico)
        // e non dal testo visualizzato sull'etichetta
        let mut fake_item = ConversionMenuItemSpec {
            label: "ETICHETTA_FALSA_COMPLETAMENTE_ALTERATA".to_string(),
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
    fn test_gtk_tutte_le_scorciatoie_accendono_il_lampo_in_tutte_le_viste() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let table_buttons = buttons_for_view(mode);

            for btn in &table_buttons {
                if btn.shortcut.is_empty() {
                    continue;
                }

                let actions = registered_actions_for_spec(btn, mode);
                assert!(
                    !actions.is_empty(),
                    "In {mode:?}, il tasto '{}' con scorciatoia '{}' deve avere azioni registrate per il lampo",
                    btn.title,
                    btn.shortcut
                );
            }
        }
    }

    #[test]
    fn test_gtk_programmatore_secondo_funzione_risponde_e_arma() {
        use crate::ui::handle_action_core;
        use rpn_core::Engine;

        // 1. Programmatore: il tasto 2º arma lo stato (fase 9m2f)
        let sec_prog = second_button_spec_for_mode(ViewMode::Programmer);
        let actions_prog = registered_actions_for_spec(&sec_prog, ViewMode::Programmer);
        assert!(
            actions_prog.contains(&"2º"),
            "il tasto 2º deve registrare l'azione '2º' per il lampo"
        );

        let mut engine_prog = Engine::new();
        let mut buffer_prog = String::new();
        let mut pending_prog = PendingState::None;
        let mut is_second_prog = false;
        handle_action_core(
            &mut engine_prog,
            &mut buffer_prog,
            &mut pending_prog,
            &mut is_second_prog,
            "2º",
        );
        assert!(
            is_second_prog,
            "nel programmatore il tasto 2º deve armare lo stato"
        );

        // 2. Standard: il tasto 2º ha il lampo e arma lo stato
        let sec_std = second_button_spec_for_mode(ViewMode::Standard);
        let actions_std = registered_actions_for_spec(&sec_std, ViewMode::Standard);
        assert!(actions_std.contains(&"2º"));

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second_std = false;
        handle_action_core(
            &mut engine,
            &mut buffer,
            &mut pending,
            &mut is_second_std,
            "2º",
        );
        assert!(
            is_second_std,
            "nello standard il tasto 2º deve armare lo stato"
        );

        // 3. Scientifica: il tasto 2º ha il lampo e arma lo stato
        let sec_sci = second_button_spec_for_mode(ViewMode::Scientific);
        let actions_sci = registered_actions_for_spec(&sec_sci, ViewMode::Scientific);
        assert!(actions_sci.contains(&"2º"));

        let mut is_second_sci = false;
        handle_action_core(
            &mut engine,
            &mut buffer,
            &mut pending,
            &mut is_second_sci,
            "2º",
        );
        assert!(
            is_second_sci,
            "nella scientifica il tasto 2º deve armare lo stato"
        );
    }
}
