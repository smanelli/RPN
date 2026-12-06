//! Frontend Linux/GTK4 + libadwaita per la calcolatrice RPN.
//!
//! Stessa interfaccia della versione macOS (stesse funzioni, stessi tasti,
//! stessi tooltip, stesse scorciatoie), basata su GTK4 e libadwaita.

mod spec;
mod ui;

use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;

fn main() {
    // Intercetta le opzioni --dump-png e --view prima di passarle a GApplication,
    // oppure legge le variabili d'ambiente RPN_DUMP_PNG e RPN_VIEW.
    let mut dump_arg = None;
    let mut view_arg = None;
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
        } else if arg == "--view" {
            if let Some(val) = iter.next() {
                view_arg = Some(val);
            }
        } else if let Some(view) = arg.strip_prefix("--view=") {
            view_arg = Some(view.to_string());
        } else {
            filtered_args.push(arg);
        }
    }
    let dump_path_opt = dump_arg.or_else(|| std::env::var("RPN_DUMP_PNG").ok());
    let view_str_opt = view_arg.or_else(|| std::env::var("RPN_VIEW").ok());
    let initial_view = match view_str_opt.as_deref() {
        Some("scientific") => spec::ViewMode::Scientific,
        Some("programmer") => spec::ViewMode::Programmer,
        _ => {
            if std::env::var("RPN_SCIENTIFIC").is_ok() {
                spec::ViewMode::Scientific
            } else {
                spec::ViewMode::Standard
            }
        }
    };

    let app = libadwaita::Application::builder()
        .application_id("it.credem.rpn.gtk")
        .build();

    app.connect_activate(move |app| {
        let (window, _controller) = ui::build_ui(app, initial_view);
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
    use rpn_core::{Command, Op};

    #[test]
    fn test_all_38_buttons_present() {
        let buttons = all_button_specs();
        assert_eq!(
            buttons.len(),
            38,
            "Ci devono essere esattamente 38 pulsanti (20 tastierino + 7 capsule + 10 scientifici + 1 commutatore)"
        );

        assert_eq!(keypad_button_specs().len(), 20, "20 tasti tastierino");
        assert_eq!(capsule_button_specs().len(), 7, "7 tasti capsule");
        assert_eq!(scientific_button_specs().len(), 10, "10 tasti scientifici");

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
    fn test_scientific_two_levels_and_no_shortcut_collisions() {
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
        let keypad = keypad_button_specs();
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
    fn test_commutatore_cycles_three_views() {
        let mut mode = ViewMode::Standard;
        assert!(!mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 360);
        assert_eq!(mode.window_height(), 660);
        assert_eq!(toggle_button_spec(mode).title, "sci");

        mode = mode.cycle();
        assert!(mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 528);
        assert_eq!(mode.window_height(), 744);
        assert_eq!(toggle_button_spec(mode).title, "prog");

        mode = mode.cycle();
        assert!(!mode.is_scientific());
        assert!(mode.is_programmer());
        assert_eq!(mode.window_width(), 528);
        assert_eq!(mode.window_height(), 840);
        assert_eq!(toggle_button_spec(mode).title, "base");

        mode = mode.cycle();
        assert_eq!(mode, ViewMode::Standard);
        assert_eq!(mode.window_width(), 360);
        assert_eq!(mode.window_height(), 660);
        assert_eq!(toggle_button_spec(mode).title, "sci");
    }

    #[test]
    fn test_every_button_has_tooltip_with_emdash() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            for btn in buttons_for_view(mode) {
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
            }
        }
    }

    #[test]
    fn test_angle_button_spec() {
        let deg = angle_button_spec(true);
        assert_eq!(deg.title, "Deg");
        assert!(deg.tooltip.contains("unità degli angoli: gradi — ⌥A"));
        assert_eq!(deg.shortcut, "⌥A");

        let rad = angle_button_spec(false);
        assert_eq!(rad.title, "Rad");
        assert!(rad.tooltip.contains("unità degli angoli: radianti — ⌥A"));
        assert_eq!(rad.shortcut, "⌥A");
    }

    #[test]
    fn test_second_button_spec() {
        let sec = second_button_spec(false);
        assert_eq!(sec.title, "2º");
        assert!(
            sec.tooltip
                .contains("seconda funzione: inverte i tasti scientifici — ⌥2")
        );
        assert_eq!(sec.shortcut, "⌥2");
    }

    #[test]
    fn test_keypad_digits_and_operators() {
        let keypad = keypad_button_specs();
        let titles: Vec<&str> = keypad.iter().map(|b| b.title).collect();

        for digit in 0..=9 {
            let s = digit.to_string();
            assert!(
                titles.contains(&s.as_str()),
                "Cifra {s} presente nel tastierino"
            );
        }

        assert!(titles.contains(&"÷"), "÷ presente");
        assert!(titles.contains(&"×"), "× presente");
        assert!(titles.contains(&"−"), "− presente");
        assert!(titles.contains(&"+"), "+ presente");
        assert!(titles.contains(&"enter"), "enter presente");
    }

    #[test]
    fn test_orange_operators_and_capsules() {
        let buttons = all_button_specs();

        // 1. Operatori e invio del tastierino
        let keypad = keypad_button_specs();
        let orange_keypad: Vec<&str> = keypad
            .iter()
            .filter(|b| b.is_orange)
            .map(|b| b.title)
            .collect();
        assert_eq!(
            orange_keypad,
            vec!["÷", "×", "−", "+", "enter"],
            "Nel tastierino solo ÷, ×, −, +, enter sono arancioni"
        );

        // 2. Le cifre non devono essere arancioni
        for b in &keypad {
            if b.title.len() == 1 && b.title.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                assert!(
                    !b.is_orange,
                    "La cifra {} non deve essere arancione",
                    b.title
                );
            }
        }

        // 3. Tutte le 7 capsule devono essere arancioni
        let capsules = capsule_button_specs();
        for cap in &capsules {
            assert!(
                cap.is_orange,
                "La capsula {} deve essere arancione",
                cap.title
            );
        }

        // 4. I tasti scientifici storici non devono essere arancioni
        for sci in &scientific_button_specs() {
            assert!(
                !sci.is_orange,
                "Il tasto scientifico {} non deve essere arancione",
                sci.title
            );
        }

        // 5. Il commutatore non deve essere arancione
        assert!(
            !toggle_button_spec_default().is_orange,
            "Il commutatore non deve essere arancione"
        );

        // Totale arancioni: 5 da tastierino + 7 capsule = 12
        let total_orange = buttons.iter().filter(|b| b.is_orange).count();
        assert_eq!(total_orange, 12, "In totale esattamente 12 tasti arancioni");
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

        // Funzioni scientifiche Livello 1
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));
        assert_eq!(action_to_op("x²"), Some(Op::Square));
        assert_eq!(action_to_op("sq"), Some(Op::Square));
        assert_eq!(action_to_op("x³"), Some(Op::Cube));
        assert_eq!(action_to_op("cube"), Some(Op::Cube));
        assert_eq!(action_to_op("xʸ"), Some(Op::Pow));
        assert_eq!(action_to_op("pow"), Some(Op::Pow));
        assert_eq!(action_to_op("10ˣ"), Some(Op::Exp10));
        assert_eq!(action_to_op("exp10"), Some(Op::Exp10));
        assert_eq!(action_to_op("EE"), Some(Op::Ee));
        assert_eq!(action_to_op("ee"), Some(Op::Ee));
        assert_eq!(action_to_op("∛"), Some(Op::Cbrt));
        assert_eq!(action_to_op("cbrt"), Some(Op::Cbrt));

        // Funzioni scientifiche Livello 2
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("ʸ√x"), Some(Op::NthRoot));
        assert_eq!(action_to_op("yroot"), Some(Op::NthRoot));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
        assert_eq!(action_to_op("x!"), Some(Op::Factorial));
        assert_eq!(action_to_op("fact"), Some(Op::Factorial));
        assert_eq!(action_to_op("!"), Some(Op::Factorial));
        assert_eq!(action_to_op("sinh"), Some(Op::Sinh));
        assert_eq!(action_to_op("cosh"), Some(Op::Cosh));
        assert_eq!(action_to_op("tanh"), Some(Op::Tanh));
        assert_eq!(action_to_op("sin⁻¹"), Some(Op::Asin));
        assert_eq!(action_to_op("asin"), Some(Op::Asin));
        assert_eq!(action_to_op("cos⁻¹"), Some(Op::Acos));
        assert_eq!(action_to_op("acos"), Some(Op::Acos));
        assert_eq!(action_to_op("tan⁻¹"), Some(Op::Atan));
        assert_eq!(action_to_op("atan"), Some(Op::Atan));

        // 9 Operazioni sui bit
        assert_eq!(action_to_op("NOT"), Some(Op::BitNot));
        assert_eq!(action_to_op("not"), Some(Op::BitNot));
        assert_eq!(action_to_op("~"), Some(Op::BitNot));
        assert_eq!(action_to_op("AND"), Some(Op::BitAnd));
        assert_eq!(action_to_op("and"), Some(Op::BitAnd));
        assert_eq!(action_to_op("&"), Some(Op::BitAnd));
        assert_eq!(action_to_op("OR"), Some(Op::BitOr));
        assert_eq!(action_to_op("or"), Some(Op::BitOr));
        assert_eq!(action_to_op("|"), Some(Op::BitOr));
        assert_eq!(action_to_op("XOR"), Some(Op::BitXor));
        assert_eq!(action_to_op("xor"), Some(Op::BitXor));
        assert_eq!(action_to_op("^"), Some(Op::BitXor));
        assert_eq!(action_to_op("<<"), Some(Op::Shl));
        assert_eq!(action_to_op("shl"), Some(Op::Shl));
        assert_eq!(action_to_op(">>"), Some(Op::Shr));
        assert_eq!(action_to_op("shr"), Some(Op::Shr));
        assert_eq!(action_to_op("ROL"), Some(Op::RotateLeft));
        assert_eq!(action_to_op("rol"), Some(Op::RotateLeft));
        assert_eq!(action_to_op("ROR"), Some(Op::RotateRight));
        assert_eq!(action_to_op("ror"), Some(Op::RotateRight));
        assert_eq!(action_to_op("BSWAP"), Some(Op::ByteFlip));
        assert_eq!(action_to_op("bswap"), Some(Op::ByteFlip));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("enter"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("STO"), None);
        assert_eq!(action_to_op("RCL"), None);
        assert_eq!(action_to_op("2º"), None);
        assert_eq!(action_to_op("deg_rad_toggle"), None);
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
        assert_eq!(key_to_action("&"), Some("AND"));
        assert_eq!(key_to_action("|"), Some("OR"));
        assert_eq!(key_to_action("^"), Some("XOR"));
        assert_eq!(key_to_action("~"), Some("NOT"));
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
        // Funzioni scientifiche Livello 1
        assert_eq!(option_key_to_action("q"), Some("√"));
        assert_eq!(option_key_to_action("Q"), Some("√"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("u"), Some("x²"));
        assert_eq!(option_key_to_action("U"), Some("x²"));
        assert_eq!(option_key_to_action("3"), Some("x³"));
        assert_eq!(option_key_to_action("w"), Some("xʸ"));
        assert_eq!(option_key_to_action("W"), Some("xʸ"));
        assert_eq!(option_key_to_action("d"), Some("10ˣ"));
        assert_eq!(option_key_to_action("D"), Some("10ˣ"));
        assert_eq!(option_key_to_action("n"), Some("EE"));
        assert_eq!(option_key_to_action("N"), Some("EE"));
        assert_eq!(option_key_to_action("b"), Some("∛"));
        assert_eq!(option_key_to_action("B"), Some("∛"));

        // Funzioni scientifiche Livello 2
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));
        assert_eq!(option_key_to_action("x"), Some("e^x"));
        assert_eq!(option_key_to_action("X"), Some("e^x"));
        assert_eq!(option_key_to_action("y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("Y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));
        assert_eq!(option_key_to_action("f"), Some("x!"));
        assert_eq!(option_key_to_action("F"), Some("x!"));
        assert_eq!(option_key_to_action("h"), Some("sinh"));
        assert_eq!(option_key_to_action("H"), Some("sinh"));
        assert_eq!(option_key_to_action("o"), Some("cosh"));
        assert_eq!(option_key_to_action("O"), Some("cosh"));
        assert_eq!(option_key_to_action("z"), Some("tanh"));
        assert_eq!(option_key_to_action("Z"), Some("tanh"));
        assert_eq!(option_key_to_action("j"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("J"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("k"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("K"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("v"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("V"), Some("tan⁻¹"));

        // 2 comandi di registro
        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("M"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("R"), Some("RCL"));

        // Tasto 2º
        assert_eq!(option_key_to_action("2"), Some("2º"));

        // Commutatore gradi/radianti
        assert_eq!(option_key_to_action("a"), Some("deg_rad_toggle"));
        assert_eq!(option_key_to_action("A"), Some("deg_rad_toggle"));

        // Non mappati
        assert_eq!(option_key_to_action("1"), None);
        assert_eq!(option_key_to_action("4"), None);
    }

    #[test]
    fn test_pending_state_machine() {
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Store.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Store(digit)));
        }

        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Recall.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Recall(digit)));
        }

        let (outcome, next) = PendingState::Store.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        let (outcome, next) = PendingState::Recall.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
            let (outcome, next) = PendingState::Store.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }

        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
            let (outcome, next) = PendingState::Recall.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }
    }

    #[test]
    fn test_view_mode_toggle() {
        let mut mode = ViewMode::Standard;
        assert!(!mode.is_scientific());
        assert_eq!(mode.window_width(), 360);

        mode = mode.toggle();
        assert!(mode.is_scientific());
        assert_eq!(mode.window_width(), 528);

        mode = mode.toggle();
        assert!(mode.is_programmer());
        assert_eq!(mode.window_width(), 528);

        mode = mode.toggle();
        assert_eq!(mode, ViewMode::Standard);
        assert_eq!(mode.window_width(), 360);
    }

    #[test]
    fn test_drawn_labels_match_layout_table() {
        // Verifica che le etichette disegnate dalla UI GTK corrispondano a quelle definite
        // nella tavola condivisa rpn-layout. Questo test impedisce che GTK e rpn-layout divergano.

        // 1. I 20 tasti del tastierino base GTK devono tutti corrispondere al catalogo condiviso
        let keypad = keypad_button_specs();
        let std_cat = rpn_layout::catalog_for_view(rpn_layout::ViewMode::Standard);
        assert_eq!(keypad.len(), 20);

        for btn in &keypad {
            let found = std_cat.iter().any(|cat| cat.primary_label == btn.title);
            assert!(
                found,
                "Tasto tastierino GTK '{}' non trovato nel catalogo condiviso",
                btn.title
            );
        }

        // 2. I 6 tasti esadecimali A-F devono corrispondere esattamente alla tavola
        let hex_btns = hex_button_specs();
        let layout_hex = rpn_layout::hex_button_specs();
        assert_eq!(hex_btns.len(), 6);
        for (i, btn) in hex_btns.iter().enumerate() {
            assert_eq!(
                btn.title, layout_hex[i].title,
                "Tasto hex GTK [{i}] '{}' != layout '{}'",
                btn.title, layout_hex[i].title
            );
        }

        // 3. I 9 tasti bit op devono corrispondere esattamente alla tavola
        let bit_btns = bit_op_button_specs();
        let layout_bit = rpn_layout::bit_op_button_specs();
        assert_eq!(bit_btns.len(), 9);
        for (i, btn) in bit_btns.iter().enumerate() {
            assert_eq!(
                btn.title, layout_bit[i].title,
                "Tasto bit GTK [{i}] '{}' != layout '{}'",
                btn.title, layout_bit[i].title
            );
        }

        // 4. I 4 tasti base devono corrispondere esattamente alla tavola
        let base_btns = base_button_specs();
        let layout_base = rpn_layout::base_button_specs();
        assert_eq!(base_btns.len(), 4);
        for (i, btn) in base_btns.iter().enumerate() {
            assert_eq!(
                btn.title, layout_base[i].title,
                "Tasto base GTK [{i}] '{}' != layout '{}'",
                btn.title, layout_base[i].title
            );
        }

        // 5. Tasto 2º
        let sec = second_button_spec(true);
        assert_eq!(sec.title, rpn_layout::second_button_spec(true).title);

        // 6. Tasto angolo Deg / Rad
        let angle_deg = angle_button_spec(true);
        assert_eq!(
            angle_deg.title,
            rpn_layout::angle_mode_label(rpn_core::AngleMode::Deg)
        );
        let angle_rad = angle_button_spec(false);
        assert_eq!(
            angle_rad.title,
            rpn_layout::angle_mode_label(rpn_core::AngleMode::Rad)
        );

        // 7. Capsule comuni (drop, STO, RCL)
        let capsules = capsule_button_specs();
        for shared_name in &["drop", "STO", "RCL"] {
            let in_gtk = capsules.iter().any(|c| c.title == *shared_name);
            let in_layout = rpn_layout::CAPSULES.iter().any(|c| c.label == *shared_name);
            assert!(
                in_gtk && in_layout,
                "Capsula '{shared_name}' deve essere presente in entrambe"
            );
        }
    }
}
