//! Specifiche dei controlli, geometrie e macchina a stati per la UI Win32.
//!
//! Questo modulo adotta le definizioni canoniche di `rpn-layout` ed è eseguibile
//! ed esaminabile in modalità headless in qualsiasi ambiente, inclusa la CI senza display.

pub use rpn_layout::*;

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
}
