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
    // Intercetta l'opzione --dump-png prima di passarla a GApplication,
    // oppure legge la variabile d'ambiente RPN_DUMP_PNG.
    let mut dump_arg = None;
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
        } else {
            filtered_args.push(arg);
        }
    }
    let dump_path_opt = dump_arg.or_else(|| std::env::var("RPN_DUMP_PNG").ok());

    let app = libadwaita::Application::builder()
        .application_id("it.credem.rpn.gtk")
        .build();

    app.connect_activate(move |app| {
        let window = ui::build_ui(app);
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

        // 4. I tasti scientifici non devono essere arancioni
        for sci in &scientific_button_specs() {
            assert!(
                !sci.is_orange,
                "Il tasto scientifico {} non deve essere arancione",
                sci.title
            );
        }

        // 5. Il commutatore non deve essere arancione
        assert!(
            !toggle_button_spec().is_orange,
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

        // 10 funzioni scientifiche
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));
        assert_eq!(action_to_op("e"), Some(Op::E));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("enter"), None);
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("STO"), None);
        assert_eq!(action_to_op("RCL"), None);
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

    #[test]
    fn test_option_key_mappings() {
        assert_eq!(option_key_to_action("q"), Some("√"));
        assert_eq!(option_key_to_action("Q"), Some("√"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("x"), Some("e^x"));
        assert_eq!(option_key_to_action("X"), Some("e^x"));
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));

        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("M"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("R"), Some("RCL"));

        assert_eq!(option_key_to_action("z"), None);
        assert_eq!(option_key_to_action("1"), None);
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
        assert!(!mode.is_scientific());
        assert_eq!(mode.window_width(), 360);
    }
}
