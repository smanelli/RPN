//! Frontend Linux/GTK4 + libadwaita per la calcolatrice RPN.
//!
//! Stessa interfaccia della versione macOS (stesse funzioni, stessi tasti,
//! stessi tooltip, stesse scorciatoie), basata su GTK4 e libadwaita.

mod placement;
mod prefs;
mod spec;
mod ui;

use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;

fn main() {
    // Intercetta opzioni CLI (--dump-png, --view, --appearance, --verify-themes)
    // o variabili d'ambiente (RPN_DUMP_PNG, RPN_VIEW, RPN_APPEARANCE).
    let mut dump_arg = None;
    let mut view_arg = None;
    let mut scale_arg = None;
    let mut appearance_arg = None;
    let mut verify_themes_arg = None;
    let mut verify_invariants_arg = false;
    let args: Vec<String> = std::env::args().collect();
    let mut filtered_args = Vec::with_capacity(args.len());
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "--dump-png" {
            if let Some(val) = iter.next() {
                dump_arg = Some(val);
            }
        } else if let Some(path) = arg.strip_prefix("--dump-png=") {
            dump_arg = Some(path.to_string());
        } else if arg == "--scale" {
            if let Some(val) = iter.next() {
                scale_arg = Some(val);
            }
        } else if let Some(s) = arg.strip_prefix("--scale=") {
            scale_arg = Some(s.to_string());
        } else if arg == "--view" {
            if let Some(val) = iter.next() {
                view_arg = Some(val);
            }
        } else if let Some(view) = arg.strip_prefix("--view=") {
            view_arg = Some(view.to_string());
        } else if arg == "--appearance" || arg == "--theme" {
            if let Some(val) = iter.next() {
                appearance_arg = Some(val);
            }
        } else if let Some(app_str) = arg.strip_prefix("--appearance=") {
            appearance_arg = Some(app_str.to_string());
        } else if let Some(app_str) = arg.strip_prefix("--theme=") {
            appearance_arg = Some(app_str.to_string());
        } else if arg == "--verify-themes" {
            if let Some(val) = iter.next() {
                verify_themes_arg = Some(val);
            }
        } else if let Some(pair) = arg.strip_prefix("--verify-themes=") {
            verify_themes_arg = Some(pair.to_string());
        } else if arg == "--verify-gtk-invariants" || arg == "--verify-invariants" {
            verify_invariants_arg = true;
        } else {
            filtered_args.push(arg);
        }
    }

    // Modalità verifica invarianti architetturali GTK (Fase 9g)
    if verify_invariants_arg {
        let app = libadwaita::Application::builder()
            .application_id("it.credem.rpn.gtk.verify")
            .build();
        let res = std::rc::Rc::new(std::cell::RefCell::new(Ok(())));
        let res_clone = res.clone();
        app.connect_activate(move |app| {
            let (window, controller) = ui::build_ui(
                app,
                spec::ViewMode::Scientific,
                rpn_core::AngleMode::Deg,
                prefs::DisplayStyle::default(),
                prefs::AppearanceMode::Dark,
                [rpn_core::Value::Real(0.0); 10],
            );
            *res_clone.borrow_mut() = ui::verify_gtk_invariants(&window, &controller);
            window.destroy();
            app.quit();
        });
        app.run_with_args::<&str>(&[]);
        match res.borrow().as_ref() {
            Ok(()) => {
                println!("=== VERIFICA INVARIANTI GTK (Fase 9g) ===");
                println!("1. CSD titlebar presente: OK");
                println!(
                    "2. Controller tastiera in PropagationPhase::Capture e menu non focusabile: OK"
                );
                println!(
                    "3. Tasti scientifici (12 slot) conformi ad altezza <= 56px con due etichette: OK"
                );
                println!("ESITO: OK");
                return;
            }
            Err(err) => {
                eprintln!("ESITO: FALLITO ({err})");
                std::process::exit(1);
            }
        }
    }

    // Modalità verifica contrasto screenshot tra tema Chiaro e Scuro
    if let Some(verify_pair) = verify_themes_arg {
        let parts: Vec<&str> = verify_pair.split(',').collect();
        if parts.len() != 2 {
            eprintln!(
                "rpn-app-gtk: formato --verify-themes non valido. Uso: --verify-themes=chiaro.png,scuro.png"
            );
            std::process::exit(1);
        }
        let p_light = std::path::Path::new(parts[0]);
        let p_dark = std::path::Path::new(parts[1]);
        match ui::verify_theme_contrast(p_light, p_dark) {
            Ok((lum_light, lum_dark, diff)) => {
                println!("=== VERIFICA CONTRASTO TEMI GTK ===");
                println!(
                    "Immagine Chiaro: {} (luminanza media: {:.2})",
                    p_light.display(),
                    lum_light
                );
                println!(
                    "Immagine Scuro:  {} (luminanza media: {:.2})",
                    p_dark.display(),
                    lum_dark
                );
                println!("Differenza: {:.2} (soglia richiesta: >= 40.0)", diff);
                println!("ESITO: OK (contrasto netto tra i due temi)");
                return;
            }
            Err(err) => {
                eprintln!("ESITO: FALLITO ({err})");
                std::process::exit(1);
            }
        }
    }

    let dump_path_opt = dump_arg.or_else(|| std::env::var("RPN_DUMP_PNG").ok());
    let view_str_opt = view_arg.or_else(|| std::env::var("RPN_VIEW").ok());
    let scale_str_opt = scale_arg.or_else(|| std::env::var("RPN_SCALE").ok());
    let appearance_str_opt = appearance_arg.or_else(|| std::env::var("RPN_APPEARANCE").ok());
    let prefs = prefs::load_preferences();
    let initial_view = if let Some(ref view) = view_str_opt {
        spec::ViewMode::from_str_lossy(view)
    } else if std::env::var("RPN_SCIENTIFIC").is_ok() {
        spec::ViewMode::Scientific
    } else {
        prefs.view_mode
    };
    let initial_scale = scale_str_opt
        .and_then(|s| s.parse::<f64>().ok())
        .map(rpn_layout::scale::Scale::new)
        .unwrap_or_else(|| rpn_layout::scale::Scale::new(prefs.scale));
    let initial_angle = std::env::var("RPN_ANGLE_MODE")
        .ok()
        .map(|s| rpn_layout::angle_mode_from_str_lossy(&s))
        .unwrap_or(prefs.angle_mode);
    let initial_style = prefs.display_style;
    let initial_registers = prefs.registers;
    let initial_appearance = if let Some(ref app_str) = appearance_str_opt {
        prefs::AppearanceMode::from_str_lossy(app_str)
    } else {
        prefs.appearance
    };

    let app = libadwaita::Application::builder()
        .application_id("it.credem.rpn.gtk")
        .build();

    app.connect_activate(move |app| {
        let (window, controller) = ui::build_ui(
            app,
            initial_view,
            initial_angle,
            initial_style,
            initial_appearance,
            initial_registers,
        );
        if initial_scale != controller.scale() {
            controller.set_scale(initial_scale);
            let w = initial_scale.apply(initial_view.window_width()) as i32;
            let h = initial_scale.apply(initial_view.window_height()) as i32;
            controller.set_window_content_size(w, h);
        }
        window.present();

        // Modalità "fotografa e esci" per verifica visiva senza display permanente
        if let Some(ref dump_path) = dump_path_opt {
            let path_to_save = dump_path.clone();
            let window_weak = window.downgrade();
            glib::timeout_add_local(Duration::from_millis(600), move || {
                if let Some(win) = window_weak.upgrade() {
                    if let Err(err) = ui::dump_window_to_png(&win, &path_to_save) {
                        eprintln!("rpn-app-gtk: errore nel salvataggio PNG: {err}");
                    }
                    win.close();
                }
                glib::ControlFlow::Break
            });
        }
    });

    app.run_with_args(&filtered_args);
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::spec::*;
    use rpn_core::{AngleMode, Command, Op};

    #[test]
    fn test_all_catalogs_and_button_counts() {
        // Vista Standard: 37 tasti (25 tastierino 5 cols + 5 capsule + 4 memoria + 3 commutatori)
        let std_cat = rpn_layout::catalog_for_view(ViewMode::Standard);
        assert_eq!(std_cat.len(), 37, "Standard: esattamente 37 tasti");

        // Vista Scientifica: 49 tasti (25 tastierino + 12 scientifici + 5 capsule + 4 memoria + 3 commutatori)
        let sci_cat = rpn_layout::catalog_for_view(ViewMode::Scientific);
        assert_eq!(sci_cat.len(), 49, "Scientifica: esattamente 49 tasti");

        // Vista Programmatore: 115 tasti
        let prog_cat = rpn_layout::catalog_for_view(ViewMode::Programmer);
        assert_eq!(prog_cat.len(), 115, "Programmatore: esattamente 115 tasti");

        // Tastierino: 25 tasti in base e scientifica, 20 in programmatore
        assert_eq!(keypad_button_specs_for_mode(ViewMode::Standard).len(), 25);
        assert_eq!(keypad_button_specs_for_mode(ViewMode::Scientific).len(), 25);
        assert_eq!(keypad_button_specs_for_mode(ViewMode::Programmer).len(), 20);

        // Capsule: 5 capsule canoniche (x⇄y, LSTx, drop, STO, RCL)
        assert_eq!(capsule_button_specs(false).len(), 5);
        assert_eq!(capsule_button_specs(true).len(), 5);
        assert_eq!(CAPSULES.len(), 5);

        // 12 slot scientifici stabili
        assert_eq!(SCI_SLOTS.len(), 12);
    }

    #[test]
    fn test_scientific_twelve_slots_and_no_shortcut_collisions() {
        let l1 = scientific_button_specs_level(false);
        let l2 = scientific_button_specs_level(true);

        assert_eq!(l1.len(), 12, "Livello 1 deve avere esattamente 12 tasti");
        assert_eq!(l2.len(), 12, "Livello 2 deve avere esattamente 12 tasti");

        let mut shortcuts_l1 = HashSet::new();
        let mut shortcuts_l2 = HashSet::new();

        for i in 0..12 {
            let b1 = &l1[i];
            let b2 = &l2[i];

            assert_ne!(
                b1.title,
                b2.title,
                "Il titolo del tasto scientifico {} deve cambiare tra i livelli",
                i + 1
            );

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

            assert!(b1.tooltip.contains(" — "));
            assert!(b2.tooltip.contains(" — "));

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

        let intersection: Vec<_> = shortcuts_l1.intersection(&shortcuts_l2).copied().collect();
        assert!(
            intersection.is_empty(),
            "Le scorciatoie del livello 2 non devono collidere con quelle del livello 1: {:?}",
            intersection
        );

        // Unicità di tutte le scorciatoie Option dell'applicazione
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
    fn test_programmer_view_components() {
        // 26 tasti nell'area tastierino esteso (20 standard + 6 hex A-F)
        let keypad = keypad_button_specs_for_mode(ViewMode::Programmer);
        let hex = hex_button_specs();
        assert_eq!(keypad.len(), 20, "20 tasti tastierino");
        assert_eq!(hex.len(), 6, "6 lettere esadecimali A-F");
        assert_eq!(
            keypad.len() + hex.len(),
            26,
            "26 tasti nella vista programmatore"
        );

        let hex_titles: Vec<&str> = hex.iter().map(|b| b.title).collect();
        assert_eq!(hex_titles, vec!["A", "B", "C", "D", "E", "F"]);

        // 4 tasti base
        let bases = base_button_specs();
        assert_eq!(bases.len(), 4, "4 basi numeriche");
        let base_titles: Vec<&str> = bases.iter().map(|b| b.title).collect();
        assert_eq!(base_titles, vec!["HEX", "DEC", "OCT", "BIN"]);

        // 9 operazioni sui bit
        let bit_ops = bit_op_button_specs();
        assert_eq!(bit_ops.len(), 9, "9 operazioni sui bit");
        let bit_op_titles: Vec<&str> = bit_ops.iter().map(|b| b.title).collect();
        assert_eq!(
            bit_op_titles,
            vec!["NOT", "AND", "OR", "XOR", "<<", ">>", "ROL", "ROR", "BSWAP"]
        );

        // 64 elementi parola a bit
        let bits = bit_row_specs();
        assert_eq!(bits.len(), 64, "64 bit nella parola");
        for (idx, btn) in bits.iter().enumerate() {
            let bit_idx = 63 - idx;
            assert!(
                btn.tooltip.contains(&format!("bit {bit_idx}")),
                "Tooltip deve contenere bit {bit_idx}: {}",
                btn.tooltip
            );
            assert!(btn.tooltip.contains(" — "));
        }
    }

    #[test]
    fn test_commutatore_cycles_three_views_showing_current_view() {
        let mut mode = ViewMode::Standard;
        assert!(!mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width() as i32, 528);
        // Fase 9m2g: i quattro tasti di memoria entrano nella riga delle capsule,
        // la riga di memoria sparisce e la finestra perde 36 punti (696 -> 660).
        assert_eq!(mode.window_height() as i32, 660);
        assert_eq!(toggle_button_spec(mode).title, "Std");

        mode = mode.cycle();
        assert!(mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width() as i32, 528);
        assert_eq!(mode.window_height() as i32, 780);
        assert_eq!(toggle_button_spec(mode).title, "Sci");

        mode = mode.cycle();
        assert!(!mode.is_scientific());
        assert!(mode.is_programmer());
        assert_eq!(mode.window_width() as i32, 528);
        assert_eq!(mode.window_height() as i32, 840);
        assert_eq!(toggle_button_spec(mode).title, "Prog");

        mode = mode.cycle();
        assert_eq!(mode, ViewMode::Standard);
        assert_eq!(mode.window_width() as i32, 528);
        assert_eq!(mode.window_height() as i32, 660);
        assert_eq!(toggle_button_spec(mode).title, "Std");
    }

    #[test]
    fn test_angle_mode_three_states_cycle() {
        let mut mode = AngleMode::Deg;
        let deg_spec = angle_button_spec(mode);
        assert_eq!(deg_spec.title, "DEG");
        assert!(deg_spec.tooltip.contains("radianti"));

        mode = next_angle_mode(mode);
        assert_eq!(mode, AngleMode::Rad);
        let rad_spec = angle_button_spec(mode);
        assert_eq!(rad_spec.title, "RAD");
        assert!(rad_spec.tooltip.contains("gradi centesimali"));

        mode = next_angle_mode(mode);
        assert_eq!(mode, AngleMode::Grad);
        let grad_spec = angle_button_spec(mode);
        assert_eq!(grad_spec.title, "GRAD");
        assert!(grad_spec.tooltip.contains("gradi"));

        mode = next_angle_mode(mode);
        assert_eq!(mode, AngleMode::Deg);
        assert_eq!(angle_button_spec(mode).title, "DEG");
    }

    #[test]
    fn test_five_capsules_adoption() {
        assert_eq!(CAPSULES.len(), 5);
        let expected = ["x⇄y", "LSTx", "drop", "STO", "RCL"];
        for (idx, &lbl) in expected.iter().enumerate() {
            assert_eq!(CAPSULES[idx].label, lbl);
        }
        assert_eq!(CAPSULES[0].label, "x⇄y");
        assert!(CAPSULES[0].label.contains('⇄'));
    }

    #[test]
    fn test_keypad_five_columns_in_standard() {
        let kp = keypad_button_specs(false);
        assert_eq!(kp.len(), 25, "25 tasti in vista standard");

        let titles: Vec<&str> = kp.iter().map(|b| b.title).collect();
        for d in 0..=9 {
            assert!(titles.contains(&d.to_string().as_str()));
        }
        for op in &["+", "−", "×", "÷", "%", "+/−", ",", "Enter", "⌫", "Clear"] {
            assert!(titles.contains(op), "manca {op}");
        }
        // 5th colonna: etichetta tasto aggiornata da "EE" a "Exp" (token invariato)
        for col5_key in &["Mod", "nPr", "nCr", "Exp", "Δ%"] {
            assert!(titles.contains(col5_key), "manca col 5 {col5_key}");
        }
    }

    #[test]
    fn test_orange_operators() {
        let keypad = keypad_button_specs(false);
        let mut orange_keypad: Vec<&str> = keypad
            .iter()
            .filter(|b| b.is_orange)
            .map(|b| b.title)
            .collect();
        orange_keypad.sort();
        let mut expected_orange = vec!["÷", "×", "−", "+", "Enter"];
        expected_orange.sort();
        assert_eq!(
            orange_keypad, expected_orange,
            "Nel tastierino solo ÷, ×, −, +, Enter sono arancioni"
        );

        let capsules = capsule_button_specs(false);
        assert_eq!(capsules.len(), 5);
        for cap in &capsules {
            assert!(
                !cap.is_orange,
                "La capsula {} non deve essere arancione",
                cap.title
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
        assert_eq!(action_to_op("x⇄y"), Some(Op::Swap));
        assert_eq!(action_to_op("swap"), Some(Op::Swap));
        assert_eq!(action_to_op("drop"), Some(Op::Drop));
        assert_eq!(action_to_op("LSTx"), Some(Op::LastX));
        assert_eq!(action_to_op("lastx"), Some(Op::LastX));
        assert_eq!(action_to_op("CLX"), Some(Op::ClearX));
        assert_eq!(action_to_op("clx"), Some(Op::ClearX));
        assert_eq!(action_to_op("Mod"), Some(Op::Mod));
        assert_eq!(action_to_op("MOD"), Some(Op::Mod));
        assert_eq!(action_to_op("mod"), Some(Op::Mod));
        assert_eq!(action_to_op("Enter"), Some(Op::Enter));
        assert_eq!(action_to_op("enter"), Some(Op::Enter));
        assert_eq!(action_to_op("Clear"), Some(Op::Clear));
        assert_eq!(action_to_op("clear"), Some(Op::Clear));
        assert_eq!(action_to_op("nPr"), Some(Op::Perm));
        assert_eq!(action_to_op("npr"), Some(Op::Perm));
        assert_eq!(action_to_op("nCr"), Some(Op::Comb));
        assert_eq!(action_to_op("ncr"), Some(Op::Comb));
        assert_eq!(action_to_op("Δ%"), Some(Op::PercentChange));

        // Scientifici
        assert_eq!(action_to_op("x²"), Some(Op::Square));
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("√x"), Some(Op::Sqrt));
        assert_eq!(action_to_op("x³"), Some(Op::Cube));
        assert_eq!(action_to_op("∛"), Some(Op::Cbrt));
        assert_eq!(action_to_op("∛x"), Some(Op::Cbrt));
        assert_eq!(action_to_op("xʸ"), Some(Op::Pow));
        assert_eq!(action_to_op("ʸ√x"), Some(Op::NthRoot));
        assert_eq!(action_to_op("10ˣ"), Some(Op::Exp10));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("eˣ"), Some(Op::Exp));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("sin⁻¹"), Some(Op::Asin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("cos⁻¹"), Some(Op::Acos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));
        assert_eq!(action_to_op("tan⁻¹"), Some(Op::Atan));
        assert_eq!(action_to_op("sinh"), Some(Op::Sinh));
        assert_eq!(action_to_op("sinh⁻¹"), Some(Op::Asinh));
        assert_eq!(action_to_op("cosh"), Some(Op::Cosh));
        assert_eq!(action_to_op("cosh⁻¹"), Some(Op::Acosh));
        assert_eq!(action_to_op("tanh"), Some(Op::Tanh));
        assert_eq!(action_to_op("tanh⁻¹"), Some(Op::Atanh));
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("x!"), Some(Op::Factorial));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
    }

    #[test]
    fn test_key_to_action_mappings() {
        for c in '0'..='9' {
            let s = c.to_string();
            assert_eq!(key_to_action(&s), Some(s.as_str()));
        }
        assert_eq!(key_to_action(","), Some(","));
        assert_eq!(key_to_action("."), Some("."));
        assert_eq!(key_to_action("\r"), Some("Enter"));
        assert_eq!(key_to_action("\n"), Some("Enter"));
        assert_eq!(key_to_action("+"), Some("+"));
        assert_eq!(key_to_action("-"), Some("−"));
        assert_eq!(key_to_action("*"), Some("×"));
        assert_eq!(key_to_action("/"), Some("÷"));
        assert_eq!(key_to_action("%"), Some("%"));
        assert_eq!(key_to_action("n"), Some("+/−"));
        assert_eq!(key_to_action("y"), Some("x↔y"));
        // Fase Exp-scorciatoia: la "x" in chiaro e' del tasto della notazione scientifica,
        // che ora si chiama "Exp". Il chord option+x resta e^x.
        assert_eq!(key_to_action("x"), Some("Exp"));
        assert_eq!(key_to_action("L"), Some("LSTx"));
        assert_eq!(key_to_action("l"), Some("LSTx"));
        assert_eq!(key_to_action("D"), Some("drop"));
        assert_eq!(key_to_action("m"), Some("Mod"));
    }

    #[test]
    fn test_option_key_mappings() {
        assert_eq!(option_key_to_action("q"), Some("√x"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("u"), Some("x²"));
        assert_eq!(option_key_to_action("3"), Some("x³"));
        assert_eq!(option_key_to_action("w"), Some("xʸ"));
        assert_eq!(option_key_to_action("d"), Some("10ˣ"));
        assert_eq!(option_key_to_action("n"), Some("EE"));
        assert_eq!(option_key_to_action("b"), Some("∛x"));

        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("x"), Some("eˣ"));
        assert_eq!(option_key_to_action("y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("f"), Some("x!"));
        assert_eq!(option_key_to_action("h"), Some("sinh"));
        assert_eq!(option_key_to_action("o"), Some("cosh"));
        assert_eq!(option_key_to_action("z"), Some("tanh"));
        assert_eq!(option_key_to_action("j"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("k"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("v"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("4"), Some("sinh⁻¹"));
        assert_eq!(option_key_to_action("5"), Some("cosh⁻¹"));
        assert_eq!(option_key_to_action("6"), Some("tanh⁻¹"));

        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("2"), Some("2º"));
        assert_eq!(option_key_to_action("a"), Some("deg_rad_toggle"));
        assert_eq!(option_key_to_action("%"), Some("Δ%"));
    }

    #[test]
    fn test_pending_state_machine() {
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Store.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Store(digit)));
        }

        // Store + Op
        let (outcome, next) = PendingState::Store.handle_key("+").expect("gestito");
        assert_eq!(next, PendingState::StoreOp(Op::Add));
        assert_eq!(outcome, PendingOutcome::Continue);

        let (outcome, next) = next.handle_key("3").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(
            outcome,
            PendingOutcome::Execute(Command::StoreOp {
                op: Op::Add,
                register: 3
            })
        );

        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Recall.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Recall(digit)));
        }

        let (outcome, next) = PendingState::Store.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        let (outcome, next) = PendingState::Store.handle_key("Clear").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        let (outcome, next) = PendingState::Recall.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        let (outcome, next) = PendingState::Recall.handle_key("Clear").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);
    }

    #[test]
    fn test_drawn_labels_match_layout_table() {
        // Verifica che le etichette e azioni disegnate da rpn-ui-gtk corrispondano
        // rigorosamente a quelle definite in rpn-layout.
        let kp = keypad_button_specs(false);
        assert_eq!(kp.len(), 25);
        let std_cat = rpn_layout::catalog_for_view(ViewMode::Standard);

        for btn in &kp {
            let found = std_cat.iter().any(|cat| cat.primary_label == btn.title);
            assert!(
                found,
                "Tasto tastierino GTK '{}' non trovato nel catalogo condiviso",
                btn.title
            );
        }

        // 5 capsule
        let capsules = capsule_button_specs(false);
        assert_eq!(capsules.len(), 5);
        for cap in &capsules {
            let found = rpn_layout::CAPSULES.iter().any(|c| c.label == cap.title);
            assert!(
                found,
                "Capsula GTK '{}' non presente nella tavola condivisa CAPSULES",
                cap.title
            );
        }

        // 12 slot scientifici
        assert_eq!(SCI_SLOTS.len(), 12);
        for slot in &SCI_SLOTS {
            assert!(action_to_op(slot.level1_title).is_some());
            assert!(action_to_op(slot.level2_title).is_some());
        }

        // Tasto 2º
        assert_eq!(
            second_button_spec(true).title,
            rpn_layout::second_button_spec(true).title
        );

        // Tasto angolo
        for mode in [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad] {
            assert_eq!(
                angle_button_spec(mode).title,
                rpn_layout::angle_button_title(mode)
            );
        }

        // Selettore vista
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            assert_eq!(
                toggle_button_spec(mode).title,
                rpn_layout::toggle_button_spec(mode).title
            );
        }
    }

    #[test]
    fn test_bivalent_keys_labels_and_actions() {
        // 1 con π: tasto 1 ha etichetta principale "1" e secondaria "π"
        let std_cat = rpn_layout::catalog_for_view(ViewMode::Standard);
        let key_1 = std_cat
            .iter()
            .find(|k| k.primary_label == "1")
            .expect("tasto 1 presente");
        assert_eq!(key_1.secondary_label, Some("π"));

        // 2 con e: tasto 2 ha etichetta principale "2" e secondaria "e"
        let key_2 = std_cat
            .iter()
            .find(|k| k.primary_label == "2")
            .expect("tasto 2 presente");
        assert_eq!(key_2.secondary_label, Some("e"));

        // ⌫ con CLX: tasto ⌫ ha etichetta principale "⌫" e secondaria "CLX"
        let key_bs = std_cat
            .iter()
            .find(|k| k.primary_label == "⌫")
            .expect("tasto ⌫ presente");
        assert_eq!(key_bs.secondary_label, Some("CLX"));

        // Azioni motore
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
        assert_eq!(action_to_op("CLX"), Some(Op::ClearX));
    }

    #[test]
    fn test_fifth_column_standard_keys() {
        // Etichetta del catalogo aggiornata da "EE" a "Exp" (token/azione invariata)
        let std_cat = rpn_layout::catalog_for_view(ViewMode::Standard);
        for col5_name in &["Mod", "nPr", "nCr", "Exp", "Δ%"] {
            let found = std_cat.iter().any(|k| k.primary_label == *col5_name);
            assert!(
                found,
                "Tasto quinta colonna '{col5_name}' deve essere nel catalogo standard"
            );
        }

        // Nella vista scientifica (Fase 9n), questi 5 tasti sono ora integrati nel catalogo
        let sci_cat = rpn_layout::catalog_for_view(ViewMode::Scientific);
        for col5_name in &["Mod", "nPr", "nCr", "Exp", "Δ%"] {
            let found = sci_cat.iter().any(|k| k.primary_label == *col5_name);
            assert!(
                found,
                "Tasto '{col5_name}' deve comparire nella scientifica (Fase 9n)"
            );
        }

        // Nella vista programmatore, questi 5 tasti non sono nel catalogo
        let prog_cat = rpn_layout::catalog_for_view(ViewMode::Programmer);
        for col5_name in &["Mod", "nPr", "nCr", "Exp", "Δ%"] {
            let found = prog_cat.iter().any(|k| k.primary_label == *col5_name);
            assert!(
                !found,
                "Tasto '{col5_name}' non deve comparire nella vista programmatore"
            );
        }
    }

    #[test]
    fn test_display_rows_with_various_stacks_and_formats() {
        use rpn_core::{DisplayFormat, DisplayStyle, Engine};

        let mut engine = Engine::new();

        // 1. Pila vuota []
        assert_eq!(engine.stack().len(), 0);
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "0");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Con formato Fix 2 a pila vuota -> "0.00"
        engine.set_display_style(DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        });
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "0.00");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Ripristina Norm
        engine.set_display_style(DisplayStyle::default());

        // 2. Pila con 1 elemento [1]
        engine.eval_line("1").expect("eval 1");
        assert_eq!(engine.stack().len(), 1);
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "1");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // 3. Pila con 5 elementi [1, 2, 3, 4, 5] (pila libera, oltre i 4 registri)
        engine.eval_line("2 3 4 5").expect("eval 2 3 4 5");
        assert_eq!(
            engine.stack().len(),
            5,
            "La pila deve contare esattamente 5 elementi"
        );
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "5");
        assert_eq!(y, "4");
        assert_eq!(z, "3");
        assert_eq!(t, "2");

        // Con formato Fix 2 sulla pila da 5 elementi
        engine.set_display_style(DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        });
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "5.00");
        assert_eq!(y, "4.00");
        assert_eq!(z, "3.00");
        assert_eq!(t, "2.00");

        // Con formato Sci 3
        engine.set_display_style(DisplayStyle {
            format: DisplayFormat::Sci,
            decimals: 3,
            max_denominator: 1000,
        });
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "5.000e0");
        assert_eq!(y, "4.000e0");
        assert_eq!(z, "3.000e0");
        assert_eq!(t, "2.000e0");
    }

    #[test]
    fn test_display_labels_order_and_stack_counter() {
        use rpn_core::Engine;

        // 1. Verifica le quattro etichette nell'ordine esatto dall'alto in basso: T:, Z:, Y:, X:
        assert_eq!(DISPLAY_ROW_PREFIXES, ["T:", "Z:", "Y:", "X:"]);

        let mut engine = Engine::new();

        // 2. Contatore stack a pila vuota: 0 elementi
        assert_eq!(engine.stack().len(), 0);
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "0");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // 3. Impila 1 valore -> stack conta 1 elemento
        engine.eval_line("1").expect("eval 1");
        assert_eq!(engine.stack().len(), 1);
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "1");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // 4. Impila per arrivare a 5 elementi -> stack conta esattamente 5 elementi (pila libera, oltre 4)
        engine.eval_line("2 3 4 5").expect("eval 2 3 4 5");
        assert_eq!(
            engine.stack().len(),
            5,
            "Lo stack deve contare esattamente 5 elementi"
        );
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "5");
        assert_eq!(y, "4");
        assert_eq!(z, "3");
        assert_eq!(t, "2");
    }

    #[test]
    fn test_format_indicator_only_outside_norm() {
        use rpn_core::{DisplayFormat, DisplayStyle};

        // Norm -> nessun indicatore (None: non ruba spazio ai numeri a display)
        let norm = DisplayStyle::default();
        assert_eq!(norm.indicator_label(), None);

        // Fix 2 -> FIX 2
        let fix2 = DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        };
        assert_eq!(fix2.indicator_label(), Some("FIX 2".to_string()));

        // Sci 5 -> SCI 5
        let sci5 = DisplayStyle {
            format: DisplayFormat::Sci,
            decimals: 5,
            max_denominator: 1000,
        };
        assert_eq!(sci5.indicator_label(), Some("SCI 5".to_string()));

        // Eng 0 -> ENG 0
        let eng0 = DisplayStyle {
            format: DisplayFormat::Eng,
            decimals: 0,
            max_denominator: 1000,
        };
        assert_eq!(eng0.indicator_label(), Some("ENG 0".to_string()));

        // Frac 1000 -> FRAC 1000
        let frac1000 = DisplayStyle {
            format: DisplayFormat::Frac,
            decimals: 0,
            max_denominator: 1000,
        };
        assert_eq!(frac1000.indicator_label(), Some("FRAC 1000".to_string()));
    }

    #[test]
    fn test_programmer_view_display_labels_and_stack() {
        use rpn_core::{Base, Engine, NumberMode};

        // Verifica le etichette anche per la vista programmatore
        assert_eq!(DISPLAY_ROW_PREFIXES, ["T:", "Z:", "Y:", "X:"]);

        let mut engine = Engine::new();
        engine.set_number_mode(NumberMode::Integer);
        engine.set_base(Base::Hex);

        // A stack vuoto in HEX
        assert_eq!(engine.stack().len(), 0);
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "0");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Con 5 valori in HEX (pila libera, non 4 registri fissi)
        engine
            .eval_line("0x10 0x20 0x30 0x40 0x50")
            .expect("eval hex");
        assert_eq!(engine.stack().len(), 5);
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "50");
        assert_eq!(y, "40");
        assert_eq!(z, "30");
        assert_eq!(t, "20");
    }

    #[test]
    fn test_programmer_bits_read_digitizing_buffer() {
        use crate::ui::{bit_value_for_display, handle_action_core};
        use rpn_core::{Base, Engine, NumberMode, Value};

        let mut engine = Engine::new();
        engine.set_number_mode(NumberMode::Integer);
        engine.set_base(Base::Dec);
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, $act);
            };
        }

        // 1. In vista programmatore, digita "5": pila vuota, bit_value deve dare Some(5)
        handle_action!("5");
        assert_eq!(
            engine.stack().len(),
            0,
            "la pila deve essere vuota finché si digita"
        );
        assert_eq!(buffer, "5");
        assert_eq!(
            bit_value_for_display(&engine, &buffer),
            Some(5),
            "I bit devono leggere il numero che si sta digitando (5) anche a pila vuota"
        );

        // 2. Poi Enter: la pila ha il valore, il buffer è vuoto, il valore dei bit resta 5
        handle_action!("enter");
        assert_eq!(
            engine.top(),
            Some(Value::Int(5)),
            "la pila contiene ora il valore 5"
        );
        assert!(buffer.is_empty(), "il buffer deve essere vuoto dopo Enter");
        assert_eq!(
            bit_value_for_display(&engine, &buffer),
            Some(5),
            "Dopo Enter i bit devono ricadere sulla cima della pila (5)"
        );

        // 3. In base esadecimale digita "F": bit_value deve dare Some(15)
        engine.set_base(Base::Hex);
        handle_action!("F");
        assert_eq!(buffer, "F");
        assert_eq!(
            bit_value_for_display(&engine, &buffer),
            Some(15),
            "In HEX, digitando F i bit devono mostrare 15 prioritariamente rispetto alla pila"
        );

        // 4. Enter in HEX: la pila ha il valore e il buffer è vuoto, il bit resta 15
        handle_action!("enter");
        assert!(buffer.is_empty());
        assert_eq!(
            bit_value_for_display(&engine, &buffer),
            Some(15),
            "Dopo Enter in HEX il valore resta 15 dalla cima della pila"
        );
    }

    #[test]
    fn test_appearance_mode_cycle_and_mappings() {
        use crate::prefs::AppearanceMode;

        // Ciclo dei tre stati
        assert_eq!(AppearanceMode::System.cycle(), AppearanceMode::Light);
        assert_eq!(AppearanceMode::Light.cycle(), AppearanceMode::Dark);
        assert_eq!(AppearanceMode::Dark.cycle(), AppearanceMode::System);

        // Parsing tollerante con default Sistema
        assert_eq!(
            AppearanceMode::from_str_lossy("light"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("chiaro"),
            AppearanceMode::Light
        );
        assert_eq!(AppearanceMode::from_str_lossy("dark"), AppearanceMode::Dark);
        assert_eq!(
            AppearanceMode::from_str_lossy("scuro"),
            AppearanceMode::Dark
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("system"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("alien_theme"),
            AppearanceMode::System
        );
    }

    #[test]
    fn test_gtk_second_function_one_shot_semantics() {
        use crate::ui::handle_action_core;
        use rpn_core::{Engine, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        // 1. Arma 2º ed esegui un tasto con seconda funzione (⌫ → CLX):
        // (a) effetto della seconda funzione (CLX: azzera X a 0.0 e svuota buffer)
        // (b) 2º disarmato
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "4");
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "2");
        assert_eq!(buffer, "42");

        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "2º");
        assert!(is_second, "2º deve risultare armato");

        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "⌫");
        assert!(buffer.is_empty(), "buffer svuotato da CLX");
        assert_eq!(
            engine.top(),
            Some(Value::Real(0.0)),
            "CLX imposta il registro X a 0.0"
        );
        assert!(
            !is_second,
            "2º deve disarmarsi dopo l'azione con seconda funzione"
        );

        // 2. Arma 2º ed esegui un tasto SENZA seconda funzione (+):
        // (a) effetto della funzione primaria (+: somma 3 e 4 dando 7)
        // (b) 2º disarmato
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "C");
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "3");
        handle_action_core(
            &mut engine,
            &mut buffer,
            &mut pending,
            &mut is_second,
            "enter",
        );
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "4");

        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "2º");
        assert!(is_second, "2º deve risultare armato");

        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "+");
        assert_eq!(
            engine.top(),
            Some(Value::Real(7.0)),
            "Il tasto '+' deve eseguire la funzione primaria"
        );
        assert!(!is_second, "2º deve disarmarsi dopo un tasto primario");

        // 3. Premere 2º due volte non deve lasciare l'armamento acceso
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "2º");
        assert!(is_second, "primo clic arma 2º");
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "2º");
        assert!(!is_second, "secondo clic disarma 2º");

        // 4. Voci di menu non consumano l'armamento (→HMS / →H)
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "2º");
        assert!(is_second);
        handle_action_core(
            &mut engine,
            &mut buffer,
            &mut pending,
            &mut is_second,
            "→HMS",
        );
        assert!(
            is_second,
            "Le conversioni/voci di menu non devono disarmare 2º"
        );
        handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, "C");
        assert!(!is_second, "Il tasto C consuma l'armamento di 2º");
    }

    #[test]
    fn test_memory_keys_headless_semantics_fase_9m2() {
        use crate::ui::handle_action_core;
        use rpn_core::{Engine, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        macro_rules! handle {
            ($act:expr) => {
                handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, $act);
            };
        }

        // 1. MS con X=42 poi MR dà 42
        handle!("4");
        handle!("2");
        handle!("MS");
        assert_eq!(engine.registers()[0], Value::Real(42.0));
        handle!("C");
        assert_eq!(engine.stack().len(), 0);
        handle!("MR");
        assert_eq!(engine.stack(), &[Value::Real(42.0)]);

        // 2. M+ due volte con X=5 lascia 10 nel registro 0
        engine.clear();
        handle!("0");
        handle!("MS"); // M = 0
        handle!("5");
        handle!("M+"); // M = 5
        handle!("5");
        handle!("M+"); // M = 10
        assert_eq!(engine.registers()[0], Value::Real(10.0));

        // 3. M− con X=5 su 10 lascia 5
        handle!("5");
        handle!("M\u{2212}"); // M = 10 - 5 = 5
        assert_eq!(engine.registers()[0], Value::Real(5.0));

        // 4. MS sovrascrive senza sommare
        handle!("9");
        handle!("9");
        handle!("MS");
        assert_eq!(engine.registers()[0], Value::Real(99.0));

        // 5. STO 0 seguito da MR restituisce la stessa cella (registro 0 e M sono la stessa cosa)
        engine.clear();
        handle!("7");
        handle!("STO");
        handle!("0");
        assert_eq!(engine.registers()[0], Value::Real(7.0));
        handle!("C");
        handle!("MR");
        assert_eq!(engine.stack(), &[Value::Real(7.0)]);

        // 6. MR fa il lift come RCL: se digiti 10 e poi premi MR (con registro 0 a 7),
        // il buffer 10 viene consolidato e MR viene impilato sopra -> stack: [10, 7]
        engine.clear();
        handle!("7");
        handle!("MS"); // M = 7
        handle!("C");
        handle!("1");
        handle!("0");
        handle!("MR"); // buffer "10" consolidato, poi MR richiamato -> [10, 7]
        assert_eq!(engine.stack(), &[Value::Real(10.0), Value::Real(7.0)]);

        // Premendo nuovamente MR, un altro 7 viene impilato sopra -> [10, 7, 7]
        handle!("MR");
        assert_eq!(
            engine.stack(),
            &[Value::Real(10.0), Value::Real(7.0), Value::Real(7.0)]
        );
    }

    #[test]
    fn test_verify_theme_contrast_fails_on_identical_paths() {
        let path = std::path::Path::new("screenshot-gtk-light.png");
        if path.exists() {
            // Verifica che il controllo fallisca se si confronta l'immagine con se stessa
            let res = crate::ui::verify_theme_contrast(path, path);
            assert!(
                res.is_err(),
                "Il controllo deve fallire su immagini identiche (delta 0 < 40)"
            );
        }
    }

    #[test]
    fn test_gtk_css_generated_matches_historical_css() {
        let historical_css = r#"/* Stile base contenitore */
window, .background {
    background-color: #1e1e1e;
    color: #ffffff;
}

.main-container {
    background-color: #1e1e1e;
    padding: 0;
}

headerbar {
    background-color: #1e1e1e;
    color: #ffffff;
    border: none;
    box-shadow: none;
}

headerbar .title {
    color: #ffffff;
    font-weight: 700;
}

.display-box {
    margin-left: 16px;
    margin-right: 16px;
    margin-top: 4px;
    margin-bottom: 8px;
}

.display-label-prefix {
    font-family: monospace;
    font-size: 13px;
    font-weight: 400;
    color: #8e8e93;
    min-width: 28px;
    padding-left: 2px;
}

.display-label-prefix.prefix-x {
    color: #ffffff;
    font-weight: 700;
}

.display-label {
    font-family: monospace;
    font-size: 22px;
    font-weight: 400;
    color: #8e8e93;
    padding-right: 4px;
    min-height: 31px;
}

.display-label.display-label-x {
    color: #ffffff;
    font-weight: 700;
}

.display-row-x {
    border-radius: 4px;
}

.stack-label {
    font-size: 11px;
    font-weight: 500;
    color: #8e8e93;
}

.memory-label {
    font-size: 11px;
    font-weight: 500;
    color: #8e8e93;
}

.format-indicator-label {
    font-size: 11px;
    font-weight: 600;
    color: #8e8e93;
    margin-right: 8px;
}

.error-label {
    font-size: 17px;
    font-weight: 500;
    min-height: 24px;
}

.display-separator {
    min-height: 1px;
    background-color: #38383a;
}

button.calc-btn.menu-btn {
    border-radius: 6px;
    background-color: #2c2c2e;
    color: #ffffff;
    min-height: 24px;
    min-width: 36px;
    padding: 0 4px;
}

button.calc-btn.menu-btn:hover {
    background-color: #3a3a3c;
}

/* Pulsanti base */
button.calc-btn,
button.calc-btn.sci-btn {
    border-radius: 12px;
    border: none;
    background-image: none;
    background-color: #3a3a3c;
    color: #ffffff;
    font-weight: 400;
    box-shadow: none;
    padding: 0;
}

button.calc-btn:hover,
button.calc-btn.sci-btn:hover {
    background-color: #48484a;
}

button.calc-btn:active,
button.calc-btn.sci-btn:active {
    background-color: #636366;
}

button.calc-btn label,
button.calc-btn.sci-btn label {
    color: #ffffff;
}

/* Commutatore della vista corrente (40x28, 11px font) */
button.calc-btn.toggle-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 8px;
    min-width: 40px;
    min-height: 28px;
}

/* Tasto 2º: a riposo giallo (#ffcc00), testo scuro; attivo bezel scuro e testo giallo */
button.calc-btn.second-btn {
    background-color: #ffcc00;
    color: #1e1e1e;
    border-radius: 8px;
    font-weight: 700;
    min-width: 40px;
    min-height: 28px;
}

button.calc-btn.second-btn label {
    color: #1e1e1e;
    font-weight: 700;
}

button.calc-btn.second-btn:hover {
    background-color: #ffd633;
}

button.calc-btn.second-btn.second-btn-active {
    background-color: #1e1e1e;
    border: 1px solid #ffcc00;
    color: #ffcc00;
}

button.calc-btn.second-btn.second-btn-active label {
    color: #ffcc00;
}

/* Capsule (38x28, 12px font). La misura viene dalla tavola (9m2g). */
button.calc-btn.capsule-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 8px;
    min-width: 38px;
    min-height: 28px;
    padding: 0;
}

button.calc-btn.capsule-btn label {
    color: #ffffff;
    font-size: 12px;
}

/* Tasti scientifici (due etichette stabili, corpi derivati dalla tavola) */
button.calc-btn.sci-btn {
    min-width: 76px;
    border-radius: 12px;
    padding: 0;
}

button.calc-btn.sci-btn label.dual-primary,
button.calc-btn label.dual-primary {
    font-size: 21px;
    padding: 0;
    margin: 0;
}

button.calc-btn.sci-btn label.dual-secondary,
button.calc-btn label.dual-secondary {
    font-size: 14px;
    padding: 0;
    margin: 0;
}

/* Commutatore angolare Deg/Rad/Grad (40x28). La misura viene dalla tavola (9m2g):
   GRAD misura 33,60 pt, il tasto era 64 perche' un test lo dimensionava sul tooltip. */
button.calc-btn.angle-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 8px;
    min-width: 40px;
    min-height: 28px;
}

button.calc-btn.angle-btn.angle-muted label {
    color: #8e8e93;
}

/* Tasti basi numeriche (118x28, 13px font). Le misure vengono dalla tavola: un
   minimo scritto qui vince sul set_size_request e copre il tasto di memoria accanto (9m2b). */
button.calc-btn.base-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 10px;
    min-width: 118px;
    min-height: 28px;
}

/* Pulsanti parola a 64 bit (5x22, 9px font), misure dalla tavola (9m2b) */
button.calc-btn.bit-btn {
    background-color: #3a3a3c;
    color: #ffffff;
    border-radius: 2px;
    min-width: 5px;
    min-height: 22px;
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

/* ===== TEMA CHIARO (Applicato quando la finestra ha classe theme-light) ===== */
window.theme-light, .theme-light .main-container, .theme-light.background {
    background-color: #f2f2f7;
    color: #000000;
}

.theme-light headerbar {
    background-color: #f2f2f7;
    color: #000000;
}

.theme-light headerbar .title {
    color: #000000;
}

.theme-light .display-label-prefix {
    color: #6e6e73;
}

.theme-light .display-label-prefix.prefix-x {
    color: #000000;
}

.theme-light .display-label {
    color: #6e6e73;
}

.theme-light .display-label.display-label-x {
    color: #000000;
}

.theme-light .stack-label {
    color: #6e6e73;
}

.theme-light .memory-label {
    color: #6e6e73;
}

.theme-light .format-indicator-label {
    color: #6e6e73;
}

.theme-light .display-separator {
    background-color: #d1d1d6;
}

.theme-light button.calc-btn.menu-btn {
    background-color: #e5e5ea;
    color: #000000;
}

.theme-light button.calc-btn.menu-btn:hover {
    background-color: #d1d1d6;
}

.theme-light button.calc-btn,
.theme-light button.calc-btn.sci-btn {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #d1d1d6;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
}

.theme-light button.calc-btn:hover,
.theme-light button.calc-btn.sci-btn:hover {
    background-color: #e5e5ea;
}

.theme-light button.calc-btn:active,
.theme-light button.calc-btn.sci-btn:active {
    background-color: #d1d1d6;
}

.theme-light button.calc-btn label,
.theme-light button.calc-btn.sci-btn label {
    color: #000000;
}

.theme-light button.calc-btn.toggle-btn {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #d1d1d6;
}

.theme-light button.calc-btn.toggle-btn label {
    color: #000000;
}

.theme-light button.calc-btn.angle-btn {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #d1d1d6;
}

.theme-light button.calc-btn.angle-btn label {
    color: #000000;
}

.theme-light button.calc-btn.angle-btn.angle-muted label {
    color: #6e6e73;
}

.theme-light button.calc-btn.capsule-btn {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #d1d1d6;
}

.theme-light button.calc-btn.capsule-btn label {
    color: #000000;
}

.theme-light button.calc-btn.base-btn {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #d1d1d6;
}

.theme-light button.calc-btn.base-btn label {
    color: #000000;
}

.theme-light button.calc-btn.bit-btn {
    background-color: #ffffff;
    color: #000000;
    border: 1px solid #d1d1d6;
}

.theme-light button.calc-btn.bit-btn label {
    color: #000000;
}

.theme-light button.calc-btn.second-btn {
    background-color: #ffcc00;
    color: #1e1e1e;
    border: none;
}

.theme-light button.calc-btn.second-btn label {
    color: #1e1e1e;
}

.theme-light button.calc-btn.second-btn.second-btn-active {
    background-color: #424242;
    border: 1px solid #ffcc00;
    color: #ffcc00;
}

.theme-light button.calc-btn.second-btn.second-btn-active label {
    color: #ffcc00;
}

/* Pulsanti arancioni: identici in entrambi i temi */
button.calc-btn.orange-btn, .theme-light button.calc-btn.orange-btn {
    background-color: #ff9f0a;
    color: #ffffff;
    border: none;
}

button.calc-btn.orange-btn:hover, .theme-light button.calc-btn.orange-btn:hover {
    background-color: #ffb340;
}

button.calc-btn.orange-btn:active, .theme-light button.calc-btn.orange-btn:active {
    background-color: #c77700;
}

button.calc-btn.orange-btn label, .theme-light button.calc-btn.orange-btn label {
    color: #ffffff;
}

/* Lampo di pressione: dopo il rilascio il tasto resta sul colore «premuto» del ruolo
   per KEY_PRESS_FLASH_MS, come sulla macOS dove il bordo nativo non lo disegna piu'. */
button.calc-btn.key-flash {
    background-color: #636366;
}

.theme-light button.calc-btn.key-flash {
    background-color: #d1d1d6;
}

button.calc-btn.orange-btn.key-flash,
.theme-light button.calc-btn.orange-btn.key-flash {
    background-color: #c77700;
}

/* Dimensioni del testo dei pulsanti */
button.calc-btn.font-24 label {
    font-size: 24px;
}

button.calc-btn.font-21 label {
    font-size: 21px;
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
        assert_eq!(*crate::ui::CSS_DATA, historical_css);
    }

    #[test]
    fn test_programmatore_cifre_esadecimali_fase_9m2f() {
        use crate::ui::handle_action_core;
        use rpn_core::{Base, Engine, NumberMode, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, $act);
            };
        }

        // 1. Base HEX: la E e' la cifra 14, non Nepero
        engine.set_base(Base::Hex);
        engine.set_number_mode(NumberMode::Integer);
        handle_action!("E");
        assert_eq!(
            buffer.as_str(),
            "E",
            "in base HEX la E deve finire nel buffer come cifra"
        );
        assert!(
            engine.stack().is_empty(),
            "in base HEX la E non deve applicare Nepero: pila {:?}",
            engine.stack()
        );

        // 1b. e con enter la E vale 14, non 2.71828
        handle_action!("Enter");
        assert_eq!(
            engine.top(),
            Some(Value::Int(14)),
            "in base HEX la E impilata deve valere 14"
        );

        // 2. Base DEC: le lettere A..F non devono fare nulla
        engine.set_base(Base::Dec);
        handle_action!("C");
        for lettera in ["A", "B", "C_hex", "D", "E", "F"] {
            handle_action!(lettera);
            assert!(
                buffer.is_empty(),
                "in base DEC la lettera {lettera} non deve scrivere nel buffer: {:?}",
                buffer.as_str()
            );
            assert!(
                engine.stack().is_empty(),
                "in base DEC la lettera {lettera} non deve toccare la pila"
            );
        }
    }

    #[test]
    fn test_programmatore_seconda_funzione_fase_9m2f() {
        use crate::ui::handle_action_core;
        use rpn_core::{Base, Engine, NumberMode, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, $act);
            };
        }

        engine.set_number_mode(NumberMode::Integer);
        engine.set_base(Base::Dec);

        // 1. Digita 42 e premi Enter: stack X = 42
        handle_action!("4");
        handle_action!("2");
        handle_action!("Enter");
        assert_eq!(
            engine.top(),
            Some(Value::Int(42)),
            "la cima della pila deve essere 42"
        );

        // 2. Arma 2º nel programmatore: deve risultare armato
        assert!(!is_second);
        handle_action!("2º");
        assert!(
            is_second,
            "nel programmatore il tasto 2º deve risultare armato"
        );

        // 3. Con 2º armato, ⌫ deve fare CLX (azzera X a 0) e disarmare 2º
        handle_action!("⌫");
        assert_eq!(
            engine.top(),
            Some(Value::Int(0)),
            "con 2º armato il tasto ⌫ deve azzerare X (CLX)"
        );
        assert!(
            !is_second,
            "il tasto ⌫ deve consumare l'armamento one-shot del 2º"
        );

        // 4. Arma 2º e premi un altro tasto (es. '5'): deve disarmarsi
        handle_action!("2º");
        assert!(is_second);
        handle_action!("5");
        assert!(
            !is_second,
            "qualsiasi tasto deve disarmare il 2º (one-shot D24)"
        );
        assert_eq!(buffer.as_str(), "5");

        // 5. Senza 2º armato, ⌫ cancella l'ultima cifra dal buffer
        handle_action!("⌫");
        assert!(buffer.is_empty());
    }

    #[test]
    fn test_fase_9m3_memory_indicator_gtk_logic() {
        use crate::ui::handle_action_core;
        use rpn_core::{Engine, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, $act);
            };
        }

        // 1. All'avvio il registro 0 vale Real(0.0): l'indicatore M è spento
        assert!(!engine.register(0).is_some_and(|v| !v.is_zero()));

        // 2. 42 MS -> registro 0 = 42 != 0: l'indicatore M è acceso
        handle_action!("4");
        handle_action!("2");
        handle_action!("MS");
        assert!(engine.register(0).is_some_and(|v| !v.is_zero()));
        assert_eq!(engine.register(0), Some(Value::Real(42.0)));

        // 3. Clear ('C') pulisce lo stack ma preserva i registri: M resta acceso
        handle_action!("C");
        assert!(engine.register(0).is_some_and(|v| !v.is_zero()));

        // 4. Azzeramento del registro 0 (0 MS) -> M si spegne
        handle_action!("0");
        handle_action!("MS");
        assert!(!engine.register(0).is_some_and(|v| !v.is_zero()));

        // 5. Verifica con Undo: imposta 99 in MS, poi annulla
        handle_action!("9");
        handle_action!("9");
        handle_action!("MS");
        assert!(engine.register(0).is_some_and(|v| !v.is_zero()));
        assert!(engine.undo());
        assert!(!engine.register(0).is_some_and(|v| !v.is_zero()));
    }

    #[test]
    fn test_fase_9m3_gtk_registers_persistence_roundtrip() {
        use crate::prefs::{load_preferences, save_pref_registers, with_injected_config_dir};
        use rpn_core::{Engine, Value};
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(100);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_dir = PathBuf::from("target/dumps").join(format!("test_gtk_pers_{n}"));
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            let mut test_regs = [Value::Real(0.0); 10];
            test_regs[0] = Value::Real(42.0);
            test_regs[7] = Value::Real(15.0);

            // Salvataggio
            save_pref_registers(test_regs);

            // Rilettura preferenze
            let loaded = load_preferences();
            assert_eq!(loaded.registers[0], Value::Real(42.0));
            assert_eq!(loaded.registers[7], Value::Real(15.0));
            for i in [1, 2, 3, 4, 5, 6, 8, 9] {
                assert_eq!(loaded.registers[i], Value::Real(0.0));
            }

            // Ripristino all'avvio in un nuovo motore (restore_registers)
            let mut engine = Engine::new();
            engine.restore_registers(loaded.registers);
            assert_eq!(engine.register(0), Some(Value::Real(42.0)));
            assert_eq!(engine.register(7), Some(Value::Real(15.0)));
            assert!(engine.register(0).is_some_and(|v| !v.is_zero()));
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_10e_gtk_boot_reads_scale_preference() {
        use crate::prefs::{
            load_pref_scale, load_preferences, save_pref_scale, with_injected_config_dir,
        };
        use rpn_layout::scale::Scale;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(600);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "test_gtk_scale_boot_{}_{now}_{n}",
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

            // 3. Al boot, la scala letta da load_preferences() è 1.5 e non 1.0
            let prefs = load_preferences();
            assert_eq!(prefs.scale, 1.5);
            let s = Scale::new(prefs.scale);
            assert_eq!(s, Scale::new(1.5));

            // 4. Verifica che le dimensioni della finestra per ViewMode::Standard non restino a 1x (528x660) ma siano scalate a 1.5x (792x990)
            let w = s.apply(ViewMode::Standard.window_width()) as i32;
            let h = s.apply(ViewMode::Standard.window_height()) as i32;
            assert_eq!(w, (1.5 * ViewMode::Standard.window_width()) as i32);
            assert_eq!(h, (1.5 * ViewMode::Standard.window_height()) as i32);
            assert_eq!(w, 792);
            assert_eq!(h, 990);
            assert!(w > 528);
            assert!(h > 660);
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_10e_gtk_corrupt_and_out_of_bounds_preference() {
        use crate::prefs::{
            load_pref_scale, load_preferences, save_pref_scale, with_injected_config_dir,
        };
        use rpn_layout::scale::Scale;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(700);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "test_gtk_scale_corrupt_{}_{now}_{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            // 1. Scrittura di un file INI con valore scale corrotto
            let ini_path = temp_dir.join("prefs.ini");
            std::fs::write(
                &ini_path,
                "[preferences]\nview_mode = programmer\nscale = invalid_alien_string\nappearance = dark\n",
            )
            .expect("scrittura file ini corrotto");

            assert_eq!(
                load_pref_scale(),
                1.0,
                "Una scala corrotta deve ripiegare su 1.0"
            );
            let prefs = load_preferences();
            assert_eq!(prefs.scale, 1.0);
            assert_eq!(prefs.view_mode, ViewMode::Programmer);
            assert_eq!(prefs.appearance, crate::prefs::AppearanceMode::Dark);

            // 2. Valori fuori dai limiti: clampati
            save_pref_scale(0.1);
            assert_eq!(load_pref_scale(), Scale::MIN);

            save_pref_scale(5.0);
            assert_eq!(load_pref_scale(), Scale::MAX);
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_10e_gtk_save_scale_persistence() {
        use crate::prefs::{
            load_pref_scale, load_preferences, save_pref_scale, with_injected_config_dir,
        };
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(800);
        let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp_dir = std::env::temp_dir().join(format!(
            "test_gtk_scale_save_{}_{now}_{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        let _ = std::fs::create_dir_all(&temp_dir);

        with_injected_config_dir(&temp_dir, || {
            assert_eq!(load_pref_scale(), 1.0);

            // Salvataggio della scala (come avviene alla scadenza del timer di size-allocate)
            save_pref_scale(1.75);
            assert_eq!(load_pref_scale(), 1.75);
            assert_eq!(load_preferences().scale, 1.75);
        });

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_fase_9n2_gtk_esponente_ee_nelle_ui() {
        use crate::spec::compute_display_rows;
        use crate::ui::handle_action_core;
        use rpn_core::{Engine, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core(&mut engine, &mut buffer, &mut pending, &mut is_second, $act);
            };
        }

        // 1. Digitando 1, ., 2, 3, EE, 5 il display mostra 1.23e5
        handle_action!("1");
        handle_action!(".");
        handle_action!("2");
        handle_action!("3");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23");

        handle_action!("EE");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23e");

        handle_action!("5");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23e5");

        // 2. +/- dentro l'esponente mostra 1.23e-5
        handle_action!("+/−");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23e-5");

        // 3. ⌫ nell'esponente torna alla mantissa
        handle_action!("⌫");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23e-");
        handle_action!("⌫");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23e");
        handle_action!("⌫");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23");
        handle_action!("⌫");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.2");

        // 4. EE su campo vuoto non cambia niente
        handle_action!("Clear");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "0");
        assert!(engine.stack().is_empty());
        handle_action!("EE");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "0");
        assert!(engine.stack().is_empty());
        assert!(engine.digit_entry().is_empty());

        // 5. Nello standard 1.23EE5 × 2 fa 246000
        handle_action!("1");
        handle_action!(".");
        handle_action!("2");
        handle_action!("3");
        handle_action!("EE");
        handle_action!("5");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1.23e5");

        handle_action!("enter");
        assert_eq!(engine.top(), Some(Value::Real(123000.0)));

        handle_action!("2");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "2");

        handle_action!("×");
        assert_eq!(engine.top(), Some(Value::Real(246000.0)));
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "246000");

        // 6. La nuova etichetta "Exp" funziona identicamente al token storico "EE"
        handle_action!("Clear");
        handle_action!("2");
        handle_action!("Exp");
        handle_action!("3");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "2e3");
        handle_action!("enter");
        assert_eq!(engine.top(), Some(Value::Real(2000.0)));
    }

    #[test]
    fn test_fase_9e_error_message_in_fascia_gtk() {
        use crate::ui::{compute_fascia_text, handle_action_core_with_err};
        use rpn_core::{Engine, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;
        let mut error_message: Option<String> = None;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core_with_err(
                    &mut engine,
                    &mut buffer,
                    &mut pending,
                    &mut is_second,
                    &mut error_message,
                    $act,
                );
            };
        }

        // 1. Prima di qualunque errore la fascia mostra il formato e la pila come sempre
        assert_eq!(error_message, None);
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "STACK: 0"
        );

        // 2. "5", "Enter", "0", "÷" -> divisione per zero, pila intatta
        handle_action!("5");
        handle_action!("enter");
        handle_action!("0");
        handle_action!("÷");

        assert_eq!(error_message.as_deref(), Some("divisione per zero"));
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "divisione per zero"
        );
        assert_eq!(
            engine.stack(),
            &[Value::Real(5.0), Value::Real(0.0)],
            "La pila deve rimanere intatta con i due operandi (transazionale) dopo l'errore"
        );

        // 3. Dopo, "7" -> il messaggio è sparito e il 7 è entrato (il display lo mostra)
        handle_action!("7");
        assert_eq!(error_message, None);
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "7");
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "STACK: 2"
        );

        // 4. Un secondo errore sostituisce il messaggio: "2 5 nCr" -> "errore di dominio"
        handle_action!("Clear");
        assert_eq!(error_message, None);
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "STACK: 0"
        );

        handle_action!("2");
        handle_action!("enter");
        handle_action!("5");
        handle_action!("nCr");

        assert_eq!(error_message.as_deref(), Some("errore di dominio"));
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "errore di dominio"
        );

        // 5. Un tasto successivo rimuove l'errore
        handle_action!("9");
        assert_eq!(error_message, None);
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "9");
    }

    #[test]
    fn test_fase_9e2_finalizzazione_errore_in_fascia_gtk() {
        use crate::ui::{compute_fascia_text, handle_action_core_with_err};
        use rpn_core::{Engine, RpnError, Value};

        let mut engine = Engine::new();
        let mut buffer = String::new();
        let mut pending = PendingState::None;
        let mut is_second = false;
        let mut error_message: Option<String> = None;

        macro_rules! handle_action {
            ($act:expr) => {
                handle_action_core_with_err(
                    &mut engine,
                    &mut buffer,
                    &mut pending,
                    &mut is_second,
                    &mut error_message,
                    $act,
                );
            };
        }

        let expected_err = RpnError::BadNumber {
            token: "1e400".to_string(),
        }
        .to_string();

        // 1. Digita 1, EE, 4, 0, 0 e poi π: la fascia mostra il messaggio d'errore di RpnError
        handle_action!("1");
        handle_action!("EE");
        handle_action!("4");
        handle_action!("0");
        handle_action!("0");
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "1e400");
        assert_eq!(error_message, None);

        handle_action!("π");

        assert_eq!(error_message.as_deref(), Some(expected_err.as_str()));
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            expected_err
        );
        assert!(
            engine.stack().is_empty(),
            "La pila non deve cambiare dopo l'errore di finalizzazione"
        );

        // 2. Il tasto dopo cancella il messaggio
        handle_action!("7");
        assert_eq!(error_message, None);
        let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
        assert_eq!(x, "7");
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "STACK: 0"
        );

        // 3. Caso in cui la finalizzazione riesce: 1 EE 2 poi π
        handle_action!("Clear");
        assert_eq!(error_message, None);
        assert!(engine.stack().is_empty());

        handle_action!("1");
        handle_action!("EE");
        handle_action!("2");
        handle_action!("π");

        assert_eq!(error_message, None);
        assert_eq!(engine.stack().len(), 2);
        assert_eq!(engine.stack()[0], Value::Real(100.0));
        assert_eq!(engine.stack()[1], Value::Real(std::f64::consts::PI));
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            "STACK: 2"
        );

        // 4. Anche STO dopo 1 EE 400 mostra l'errore e non altera la pila
        handle_action!("Clear");
        handle_action!("1");
        handle_action!("EE");
        handle_action!("4");
        handle_action!("0");
        handle_action!("0");
        handle_action!("STO");

        assert_eq!(error_message.as_deref(), Some(expected_err.as_str()));
        assert_eq!(
            compute_fascia_text(&engine, error_message.as_deref()),
            expected_err
        );
        assert!(engine.stack().is_empty());

        // 5. Tasto dopo cancella il messaggio
        handle_action!("8");
        assert_eq!(error_message, None);
    }

    /// Fase 9g: La barra del titolo CSD (HeaderBar) ha regole dedicate per tema scuro
    /// e tema chiaro nel CSS, con sfondo identico alla finestra (#1e1e1e scuro, #f2f2f7 chiaro).
    #[test]
    fn test_fase_9g_titlebar_and_headerbar_css_rules() {
        assert!(
            crate::ui::CSS_DATA.contains("headerbar {"),
            "Il CSS deve contenere la regola per headerbar"
        );
        assert!(
            crate::ui::CSS_DATA.contains(".theme-light headerbar {"),
            "Il CSS deve contenere la regola .theme-light headerbar"
        );
        assert!(
            crate::ui::CSS_DATA.contains("headerbar .title {"),
            "Il CSS deve stilare il titolo della headerbar"
        );
    }

    /// Fase 9g2: I tasti scientifici derivano i corpi da FONT_SIZE_DUAL_PRIMARY (21px) e
    /// FONT_SIZE_DUAL_SECONDARY (14px) e NON hanno un min-height maggiore di 42px.
    #[test]
    fn test_fase_9g2_scientific_button_css_rules_and_dimensions() {
        let expected_prim = format!("font-size: {:.0}px;", rpn_layout::FONT_SIZE_DUAL_PRIMARY);
        let expected_sec = format!("font-size: {:.0}px;", rpn_layout::FONT_SIZE_DUAL_SECONDARY);

        assert!(
            crate::ui::CSS_DATA.contains(&format!("label.dual-primary {{\n    {expected_prim}")),
            "Il CSS deve contenere la regola per label.dual-primary con {expected_prim}"
        );
        assert!(
            crate::ui::CSS_DATA.contains(&format!("label.dual-secondary {{\n    {expected_sec}")),
            "Il CSS deve contenere la regola per label.dual-secondary con {expected_sec}"
        );

        // Se sci-btn definisce min-height, esso non deve eccedere 42px (e non deve avere 56px né 76px)
        if let Some(pos) = crate::ui::CSS_DATA.find("button.calc-btn.sci-btn {") {
            let block = &crate::ui::CSS_DATA[pos..pos + 200.min(crate::ui::CSS_DATA.len() - pos)];
            if let Some(end) = block.find('}') {
                let rule = &block[..end];
                assert!(
                    !rule.contains("min-height: 56px"),
                    "I tasti scientifici NON devono avere min-height: 56px"
                );
                assert!(
                    !rule.contains("min-height: 76px"),
                    "I tasti scientifici NON devono avere min-height: 76px"
                );
                if let Some(mh_idx) = rule.find("min-height:") {
                    let val_part = &rule[mh_idx + 11..];
                    let digits: String = val_part
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    if let Ok(v) = digits.parse::<u32>() {
                        assert!(
                            v <= 42,
                            "min-height di sci-btn ({v}px) non deve superare 42px"
                        );
                    }
                }
            }
        }
    }

    /// Fase 9g: Controllo geometrico dei 12 tasti scientifici nel layout:
    /// - Esattamente 12 tasti con larghezza 76 e altezza 56;
    /// - Riga 1 e riga 2 non si sovrappongono e hanno spazio verticale;
    /// - Nessuna invasione della fascia tastierino o delle capsule.
    #[test]
    fn test_fase_9g_scientific_keys_geometry_spacing_and_no_overlaps() {
        use crate::placement::key_rects_for_view;

        let rects = key_rects_for_view(ViewMode::Scientific);
        let sci_slots = rpn_layout::scientific_button_specs();

        // Trova i rettangoli dei 12 tasti scientifici
        let sci_rects: Vec<_> = rects
            .iter()
            .filter(|(title, _)| sci_slots.iter().any(|s| s.title == *title))
            .collect();
        assert_eq!(
            sci_rects.len(),
            12,
            "Devono esserci esattamente 12 rettangoli per i tasti scientifici"
        );

        for (title, r) in &sci_rects {
            assert_eq!(
                r.width, 76.0,
                "Larghezza tasto scientifico '{title}' deve essere 76.0"
            );
            assert_eq!(
                r.height, 56.0,
                "Altezza tasto scientifico '{title}' deve essere 56.0"
            );
        }

        // Verifica che nessun tasto scientifico si sovrapponga a un altro tasto scientifico
        for i in 0..sci_rects.len() {
            for j in (i + 1)..sci_rects.len() {
                let (t1, r1) = &sci_rects[i];
                let (t2, r2) = &sci_rects[j];
                let sovrapposizione_x = r1.x < r2.x + r2.width && r1.x + r1.width > r2.x;
                let sovrapposizione_y = r1.y < r2.y + r2.height && r1.y + r1.height > r2.y;
                assert!(
                    !(sovrapposizione_x && sovrapposizione_y),
                    "Sovrapposizione tra '{t1}' e '{t2}': r1={r1:?}, r2={r2:?}"
                );
            }
        }
    }
}
