//! Tavola condivisa della tastiera, geometrie e catalogo dei tasti per RPN.
//!
//! Questo crate fornisce l'unica fonte di verità semantica e geometrica per
//! le interfacce utente (macOS, GTK e future UI come Windows). Non contiene
//! alcuna dipendenza da toolkit grafici (niente AppKit, niente GTK/GDK).

pub mod action;
pub mod capsule;
pub mod catalog;
pub mod cycle;
pub mod design;
pub mod genre;
pub mod geometry;
pub mod inverse;
pub mod scale;
pub mod spec;

pub use action::{Action, action_to_op, key_to_action, option_key_to_action};
pub use capsule::{CAPSULES, CapsuleDef};
pub use catalog::{
    CATALOG_PROGRAMMER, CATALOG_SCIENTIFIC, CATALOG_STANDARD, KeyCatalogEntry, catalog_for_view,
};
pub use cycle::{
    ViewMode, angle_mode_as_str, angle_mode_from_str_lossy, angle_mode_label, base_as_str,
    base_from_str_lossy, next_angle_mode,
};
pub use design::*;
pub use genre::KeyGenre;
pub use geometry::*;
pub use inverse::{INVERSE_PAIRS, InversePair};
pub use scale::*;
pub use spec::*;

#[cfg(test)]
mod tests {
    use super::*;
    use rpn_core::{AngleMode, Op};

    #[test]
    fn test_twelve_inverse_pairs_actions() {
        assert_eq!(
            INVERSE_PAIRS.len(),
            12,
            "devono esserci esattamente 12 coppie inverse"
        );

        let expected_ops = [
            (Op::Square, Op::Sqrt),
            (Op::Cube, Op::Cbrt),
            (Op::Pow, Op::NthRoot),
            (Op::Exp10, Op::Log10),
            (Op::Exp, Op::Ln),
            (Op::Sin, Op::Asin),
            (Op::Cos, Op::Acos),
            (Op::Tan, Op::Atan),
            (Op::Sinh, Op::Asinh),
            (Op::Cosh, Op::Acosh),
            (Op::Tanh, Op::Atanh),
            (Op::Inv, Op::Factorial),
        ];

        for (idx, &(expected_direct, expected_inverse)) in expected_ops.iter().enumerate() {
            let pair = &INVERSE_PAIRS[idx];
            assert_eq!(pair.slot, idx, "slot mismatch per indice {idx}");
            assert_eq!(
                pair.direct_op(),
                Some(expected_direct),
                "operazione diretta inattesa per slot {idx} ({})",
                pair.direct_label
            );
            assert_eq!(
                pair.inverse_op(),
                Some(expected_inverse),
                "operazione inversa inattesa per slot {idx} ({})",
                pair.inverse_label
            );
            assert_eq!(
                pair.ops(),
                Some((expected_direct, expected_inverse)),
                "coppia ops mismatch per slot {idx}"
            );
        }
    }

    #[test]
    fn test_catalog_complete_and_genres() {
        // Vista Standard: 37 tasti (25 tastierino + 5 capsule + 4 memoria + 3 commutatori)
        let std_cat = catalog_for_view(ViewMode::Standard);
        assert_eq!(std_cat.len(), 37, "la vista standard deve avere 37 tasti");

        let std_numbers = std_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Number)
            .count();
        let std_operators = std_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Operator)
            .count();
        let std_commands = std_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Command)
            .count();
        let std_capsules = std_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Capsule)
            .count();
        let std_toggles = std_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Toggle)
            .count();

        assert_eq!(std_numbers, 12, "standard: 10 cifre + virgola + EE");
        assert_eq!(
            std_operators, 10,
            "standard: +/−, +, −, ×, ÷, %, MOD, nPr, nCr, Δ%"
        );
        assert_eq!(std_commands, 3, "standard: enter, ⌫, C");
        assert_eq!(std_capsules, 9, "standard: 5 capsule + 4 tasti memoria");
        assert_eq!(
            std_toggles, 3,
            "standard: commutatore vista, tasto 2º e commutatore Deg/Rad/Grad"
        );
        assert_eq!(
            std_numbers + std_operators + std_commands + std_capsules + std_toggles,
            37
        );

        // Vista Scientifica: 49 tasti (25 tastierino + 5 capsule + 4 memoria + 12 scientifici + 3 commutatori)
        let sci_cat = catalog_for_view(ViewMode::Scientific);
        assert_eq!(
            sci_cat.len(),
            49,
            "la vista scientifica deve avere 49 tasti"
        );

        let sci_numbers = sci_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Number)
            .count();
        let sci_operators = sci_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Operator)
            .count();
        let sci_commands = sci_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Command)
            .count();
        let sci_capsules = sci_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Capsule)
            .count();
        let sci_toggles = sci_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Toggle)
            .count();

        assert_eq!(sci_numbers, 12, "scientifica: 10 cifre + virgola + EE");
        assert_eq!(
            sci_operators, 22,
            "scientifica: 10 base (+/−, +, −, ×, ÷, %, MOD, nPr, nCr, Δ%) + 12 scientifici"
        );
        assert_eq!(sci_commands, 3, "scientifica: enter, ⌫, C");
        assert_eq!(sci_capsules, 9, "scientifica: 5 capsule + 4 tasti memoria");
        assert_eq!(
            sci_toggles, 3,
            "scientifica: commutatore vista, tasto 2º, commutatore Deg/Rad/Grad"
        );
        assert_eq!(
            sci_numbers + sci_operators + sci_commands + sci_capsules + sci_toggles,
            49
        );

        // Vista Programmatore: 115 tasti (20 tastierino + 5 capsule + 4 memoria + 6 hex + 9 bit op + 4 basi + 64 bit word + 3 commutatori)
        let prog_cat = catalog_for_view(ViewMode::Programmer);
        assert_eq!(
            prog_cat.len(),
            115,
            "la vista programmatore deve avere 115 tasti"
        );

        let prog_numbers = prog_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Number)
            .count();
        let prog_operators = prog_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Operator)
            .count();
        let prog_commands = prog_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Command)
            .count();
        let prog_capsules = prog_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Capsule)
            .count();
        let prog_toggles = prog_cat
            .iter()
            .filter(|k| k.genre == KeyGenre::Toggle)
            .count();

        assert_eq!(
            prog_numbers, 17,
            "programmatore: 10 cifre + virgola + 6 hex A-F"
        );
        assert_eq!(prog_operators, 15, "programmatore: 6 base + 9 bit op");
        assert_eq!(
            prog_commands, 71,
            "programmatore: enter, ⌫, C + 4 basi + 64 bit word"
        );
        assert_eq!(
            prog_capsules, 9,
            "programmatore: 5 capsule + 4 tasti memoria"
        );
        assert_eq!(
            prog_toggles, 3,
            "programmatore: commutatore vista, tasto 2º e commutatore Deg/Rad/Grad"
        );
        assert_eq!(
            prog_numbers + prog_operators + prog_commands + prog_capsules + prog_toggles,
            115
        );
    }

    #[test]
    fn test_angle_and_view_cycles() {
        // Ciclo delle viste: Standard → Scientific → Programmer → Standard
        assert_eq!(ViewMode::Standard.cycle(), ViewMode::Scientific);
        assert_eq!(ViewMode::Scientific.cycle(), ViewMode::Programmer);
        assert_eq!(ViewMode::Programmer.cycle(), ViewMode::Standard);

        // Etichette viste
        assert_eq!(ViewMode::Standard.label(), "Std");
        assert_eq!(ViewMode::Scientific.label(), "Sci");
        assert_eq!(ViewMode::Programmer.label(), "Prog");

        // Stringhe viste
        assert_eq!(ViewMode::Standard.as_str(), "standard");
        assert_eq!(ViewMode::Scientific.as_str(), "scientific");
        assert_eq!(ViewMode::Programmer.as_str(), "programmer");

        // Parsing tollerante viste
        assert_eq!(ViewMode::from_str_lossy("standard"), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy("sci"), ViewMode::Scientific);
        assert_eq!(ViewMode::from_str_lossy("PROG"), ViewMode::Programmer);
        assert_eq!(ViewMode::from_str_lossy("unknown"), ViewMode::Standard);

        // Ciclo degli angoli: Deg → Rad → Grad → Deg
        assert_eq!(next_angle_mode(AngleMode::Deg), AngleMode::Rad);
        assert_eq!(next_angle_mode(AngleMode::Rad), AngleMode::Grad);
        assert_eq!(next_angle_mode(AngleMode::Grad), AngleMode::Deg);

        // Etichette angoli
        assert_eq!(angle_mode_label(AngleMode::Deg), "Deg");
        assert_eq!(angle_mode_label(AngleMode::Rad), "Rad");
        assert_eq!(angle_mode_label(AngleMode::Grad), "Grad");

        // Stringhe angoli
        assert_eq!(angle_mode_as_str(AngleMode::Deg), "deg");
        assert_eq!(angle_mode_as_str(AngleMode::Rad), "rad");
        assert_eq!(angle_mode_as_str(AngleMode::Grad), "grad");

        // Parsing tollerante angoli
        assert_eq!(angle_mode_from_str_lossy("deg"), AngleMode::Deg);
        assert_eq!(angle_mode_from_str_lossy("radianti"), AngleMode::Rad);
        assert_eq!(angle_mode_from_str_lossy("GRAD"), AngleMode::Grad);
        assert_eq!(angle_mode_from_str_lossy("altro"), AngleMode::Deg);
    }

    #[test]
    fn test_target_geometry_exact_values() {
        // Fase 9t: cinque colonne da 92 che coprono 16..512 (5*92 + 4*9 = 496).
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 117.0, 218.0, 319.0, 420.0]);
        assert_eq!(KEYPAD_COLS_SCIENTIFIC, [16.0, 117.0, 218.0, 319.0, 420.0]);
        assert_eq!(KEYPAD_BUTTON_WIDTH, 92.0);
        // La fascia scientifica resta a sei colonne da 76, stessa larghezza totale.
        assert_eq!(SCI_COLS, [16.0, 100.0, 184.0, 268.0, 352.0, 436.0]);
        assert_eq!(SCI_BUTTON_HEIGHT, 56.0);
        // La riga in basso del tastierino: quattro celle da 76 piu' l'enter da due.
        assert_eq!(KEYPAD_BOTTOM_COLS, [16.0, 100.0, 184.0, 268.0]);
        assert_eq!(KEYPAD_BOTTOM_ENTER_X, 352.0);
        assert_eq!(KEYPAD_BOTTOM_ENTER_X + SCI_ENTER_BUTTON_WIDTH, 512.0);
        // Fase 9m2g: il commutatore angolare scende a 40 pt (GRAD misura 33,60 pt, margine 6,40 pt)
        assert_eq!(ANGLE_BUTTON_WIDTH, 40.0);
        assert_eq!(ANGLE_BUTTON_FONT_SIZE, 12.0);

        assert_eq!(WINDOW_WIDTH_STANDARD, 528.0);
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC, 528.0);
        assert_eq!(WINDOW_WIDTH_PROGRAMMER, 528.0);

        // Fase 9m2g: la riga memoria a parte sparisce; le altezze finestra scendono a 660 e 780
        assert_eq!(WINDOW_HEIGHT_STANDARD, 660.0);
        assert_eq!(WINDOW_HEIGHT_SCIENTIFIC, 780.0);
        assert_eq!(WINDOW_HEIGHT_PROGRAMMER, 840.0);

        assert_eq!(TOGGLE_WIDTH, 40.0);
        assert_eq!(TOGGLE_HEIGHT, 28.0);
        assert_eq!(TOGGLE_SIZE, (40.0, 28.0));
        assert_eq!(TOGGLE_BUTTON_X, 62.0);

        // 5 Capsule (Fase 9m2g: larghezza 38 pt, passo 6 pt, inizio a 154 pt)
        assert_eq!(CAPSULES.len(), 5);
        assert_eq!(CAPSULES[0].label, "x⇄y");
        assert_eq!(CAPSULES[1].label, "LSTx");
        assert_eq!(CAPSULES[2].label, "drop");
        assert_eq!(CAPSULES[3].label, "STO");
        assert_eq!(CAPSULES[4].label, "RCL");

        assert_eq!(CAPSULE_WIDTH, 38.0);
        assert_eq!(CAPSULE_HEIGHT, 28.0);
        assert_eq!(CAPSULE_SPACING, 6.0);
        assert_eq!(CAPSULE_Y_STANDARD, 440.0);
        assert_eq!(DISPLAY_BASE_Y_STANDARD, 480.0);
        assert_eq!(DISPLAY_BASE_Y_SCIENTIFIC, 600.0);
        assert_eq!(DISPLAY_BASE_Y_PROGRAMMER, 660.0);
        assert_eq!(CAPSULE_START_X_STANDARD, 154.0);
        assert_eq!(CAPSULE_START_X_SCIENTIFIC, 154.0);

        // 4 Tasti di memoria (MS, MR, M+, M−) (Fase 9m2g: larghezza 30 pt, sulla riga delle capsule, 374..512)
        assert_eq!(MEMORY_BUTTON_WIDTH, 30.0);
        assert_eq!(MEMORY_BUTTON_HEIGHT, 28.0);
        assert_eq!(MEMORY_BUTTON_Y_STANDARD, 440.0);
        assert_eq!(MEMORY_BUTTON_Y_SCIENTIFIC, 560.0);
        assert_eq!(MEMORY_BUTTON_Y_PROGRAMMER, 524.0);
        assert_eq!(MEMORY_BUTTON_COLS, [374.0, 410.0, 446.0, 482.0]);
        assert_eq!(MEMORY_BUTTON_COLS_PROGRAMMER, [374.0, 410.0, 446.0, 482.0]);

        // 2º come primo tasto a sinistra (x = 16.0, larghezza 40.0, altezza 28.0)
        assert_eq!(SECOND_BUTTON_X, 16.0);
        assert_eq!(SECOND_BUTTON_Y, 560.0);
        assert_eq!(SECOND_BUTTON_WIDTH, 40.0);
        assert_eq!(SECOND_BUTTON_HEIGHT, 28.0);
        assert_eq!(BASE_SECOND_BUTTON_X, 16.0);
        assert_eq!(BASE_SECOND_BUTTON_Y, 440.0);
        assert_eq!(BASE_SECOND_BUTTON_WIDTH, 40.0);
        assert_eq!(BASE_SECOND_BUTTON_HEIGHT, 28.0);

        // Tasto dell'angolo (x = 108.0, larghezza 40.0, altezza 28.0, Fase 9m2g)
        assert_eq!(ANGLE_BUTTON_X, 108.0);
        assert_eq!(ANGLE_BUTTON_Y, 524.0);
        assert_eq!(ANGLE_BUTTON_WIDTH, 40.0);
        assert_eq!(ANGLE_BUTTON_HEIGHT, 28.0);
    }

    #[test]
    fn test_top_row_identical_across_all_views() {
        use rpn_core::AngleMode;

        let modes = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];
        for mode in modes {
            let sec = second_button_spec_for_mode(mode);
            let tog = toggle_button_spec(mode);
            let ang = angle_button_spec_for_mode(mode, AngleMode::Deg);

            // Verifica posizioni X, larghezze e altezze identiche in tutte le modalità
            assert_eq!(sec.x, 16.0, "2º x non coerente in {:?}", mode);
            assert_eq!(sec.width, 40.0, "2º width non coerente in {:?}", mode);
            assert_eq!(sec.height, 28.0, "2º height non coerente in {:?}", mode);

            assert_eq!(tog.x, 62.0, "commutatore x non coerente in {:?}", mode);
            assert_eq!(
                tog.width, 40.0,
                "commutatore width non coerente in {:?}",
                mode
            );
            assert_eq!(
                tog.height, 28.0,
                "commutatore height non coerente in {:?}",
                mode
            );

            assert_eq!(ang.x, 108.0, "angolo x non coerente in {:?}", mode);
            assert_eq!(ang.width, 40.0, "angolo width non coerente in {:?}", mode);
            assert_eq!(ang.height, 28.0, "angolo height non coerente in {:?}", mode);

            // Verifica che stiano tutti sulla stessa riga delle capsule della rispettiva vista
            assert_eq!(sec.y, mode.capsule_y(), "2º y != capsule_y in {:?}", mode);
            assert_eq!(
                tog.y,
                mode.capsule_y(),
                "commutatore y != capsule_y in {:?}",
                mode
            );
            assert_eq!(
                ang.y,
                mode.capsule_y(),
                "angolo y != capsule_y in {:?}",
                mode
            );

            // Verifica ordine da sinistra a destra e spaziature esatte di 6.0 pt (Fase 9m2g)
            assert_eq!(sec.x + sec.width + 6.0, tog.x);
            assert_eq!(tog.x + tog.width + 6.0, ang.x);
            assert_eq!(ang.x + ang.width + 6.0, CAPSULE_START_X_SCIENTIFIC);
        }

        // Confronto diretto tra viste
        let std_sec = second_button_spec_for_mode(ViewMode::Standard);
        let sci_sec = second_button_spec_for_mode(ViewMode::Scientific);
        let prog_sec = second_button_spec_for_mode(ViewMode::Programmer);
        assert_eq!(
            (std_sec.x, std_sec.width, std_sec.height),
            (sci_sec.x, sci_sec.width, sci_sec.height)
        );
        assert_eq!(
            (sci_sec.x, sci_sec.width, sci_sec.height),
            (prog_sec.x, prog_sec.width, prog_sec.height)
        );

        let std_tog = toggle_button_spec(ViewMode::Standard);
        let sci_tog = toggle_button_spec(ViewMode::Scientific);
        let prog_tog = toggle_button_spec(ViewMode::Programmer);
        assert_eq!(
            (std_tog.x, std_tog.width, std_tog.height),
            (sci_tog.x, sci_tog.width, sci_tog.height)
        );
        assert_eq!(
            (sci_tog.x, sci_tog.width, sci_tog.height),
            (prog_tog.x, prog_tog.width, prog_tog.height)
        );

        let std_ang = angle_button_spec_for_mode(ViewMode::Standard, AngleMode::Deg);
        let sci_ang = angle_button_spec_for_mode(ViewMode::Scientific, AngleMode::Deg);
        let prog_ang = angle_button_spec_for_mode(ViewMode::Programmer, AngleMode::Deg);
        assert_eq!(
            (std_ang.x, std_ang.width, std_ang.height),
            (sci_ang.x, sci_ang.width, sci_ang.height)
        );
        assert_eq!(
            (sci_ang.x, sci_ang.width, sci_ang.height),
            (prog_ang.x, prog_ang.width, prog_ang.height)
        );

        // Verifica tooltip del tasto 2º in tutte le viste (Fase 9m2f)
        assert_eq!(std_sec.tooltip, "seconda funzione: attiva CLX — ⌥2");
        assert_eq!(
            sci_sec.tooltip,
            "seconda funzione: inverte i tasti scientifici — ⌥2"
        );
        assert_eq!(prog_sec.tooltip, "seconda funzione: attiva CLX — ⌥2");
    }

    #[test]
    fn test_scientific_view_realcalc_properties_fase_9n() {
        // Verifica le tre proprietà richieste nella Fase 9n senza cablare numeri arbitrari:
        // (a) il tasto `enter` occupa due celle adiacenti della stessa riga, e si trova
        //     nella riga più bassa e nella colonna più a destra;
        // (b) il tasto `⌫`/CLX sta nella colonna più a destra, nella riga più alta del tastierino;
        // (c) tutti i 12 tasti scientifici hanno y minore (più in alto a video) di ogni tasto del tastierino.

        let kp_specs = keypad_button_specs_for_mode(ViewMode::Scientific);
        assert_eq!(
            kp_specs.len(),
            25,
            "il tastierino scientifico deve contenere 25 tasti"
        );

        // Calcola estremi geometrici del tastierino per verificare le proprietà
        let min_y = kp_specs.iter().map(|b| b.y).fold(f64::INFINITY, f64::min);
        let max_y = kp_specs
            .iter()
            .map(|b| b.y)
            .fold(f64::NEG_INFINITY, f64::max);
        let max_x_end = kp_specs
            .iter()
            .map(|b| b.x + b.width)
            .fold(f64::NEG_INFINITY, f64::max);

        // Identifica passo griglia x e larghezza cella standard
        // L'enter sta nella riga in basso, dove le celle sono da 76 (non da 92):
        // quattro tasti piu' l'enter da due celle devono stare in 496 punti esatti.
        let cell_width = KEYPAD_BOTTOM_BUTTON_WIDTH;
        let expected_double_width = cell_width * 2.0 + 8.0; // 2 celle adiacenti con spaziatura di 8 pt

        // Proprietà (a): Enter occupa 2 celle adiacenti, riga più bassa, colonna più a destra
        let enter = kp_specs
            .iter()
            .find(|b| b.title == "Enter")
            .expect("tasto Enter deve esistere nel tastierino");
        assert_eq!(
            enter.width, expected_double_width,
            "(a) enter deve occupare due celle adiacenti della stessa riga"
        );
        assert_eq!(
            enter.y, min_y,
            "(a) enter deve trovarsi nella riga più bassa del tastierino"
        );
        assert_eq!(
            enter.x + enter.width,
            max_x_end,
            "(a) enter deve trovarsi nella colonna più a destra"
        );

        // Proprietà (b): Fase 9m2g: le quattro operazioni stanno tutte nell'ultima colonna a destra.
        // In cima all'ultima colonna c'e' ÷ (x = 420.0, riga più alta y = 352.0), mentre ⌫ si trova a colonna 3 (x = 319.0).
        let div = kp_specs
            .iter()
            .find(|b| b.title == "÷")
            .expect("tasto ÷ deve esistere nel tastierino");
        assert_eq!(
            div.x + div.width,
            max_x_end,
            "(b) ÷ deve trovarsi nella colonna più a destra del tastierino"
        );
        assert_eq!(
            div.y, max_y,
            "(b) ÷ deve trovarsi nella riga più alta del tastierino"
        );
        let backspace = kp_specs
            .iter()
            .find(|b| b.title == "⌫")
            .expect("tasto ⌫ deve esistere nel tastierino");
        assert_eq!(
            backspace.x, KEYPAD_COLS_SCIENTIFIC[3],
            "(b) ⌫ si trova nella colonna 3 (319.0) in Scientifica (Fase 9m2g)"
        );
        assert_eq!(
            backspace.y, max_y,
            "(b) ⌫ deve trovarsi nella riga più alta del tastierino"
        );

        // Proprietà (c): tutti i 12 tasti scientifici hanno y minore (più in alto a video) di ogni tasto del tastierino
        let sci_specs = scientific_button_specs();
        assert_eq!(
            sci_specs.len(),
            12,
            "devono esserci esattamente 12 tasti scientifici"
        );
        for sci in &sci_specs {
            for kp in &kp_specs {
                // In coordinate tavola (y crescente verso l'alto): sci.y > kp.y
                assert!(
                    sci.y > kp.y,
                    "(c) tasto scientifico '{}' (y={}) deve essere più in alto del tasto keypad '{}' (y={})",
                    sci.title,
                    sci.y,
                    kp.title,
                    kp.y
                );
                // In coordinate schermo (dove y=0 è in alto, con to_win_y): y_win_sci < y_win_kp
                let y_win_sci = WINDOW_HEIGHT_SCIENTIFIC - sci.y - sci.height;
                let y_win_kp = WINDOW_HEIGHT_SCIENTIFIC - kp.y - kp.height;
                assert!(
                    y_win_sci < y_win_kp,
                    "(c) in coordinate schermo, il tasto scientifico '{}' (y_win={}) ha y minore (più in alto) del tasto keypad '{}' (y_win={})",
                    sci.title,
                    y_win_sci,
                    kp.title,
                    y_win_kp
                );
            }
        }
    }

    #[test]
    fn test_standard_and_programmer_realcalc_properties_fase_9r() {
        // Verifica le due proprietà cardine di RealCalc per vista Standard e Programmatore:
        // (1) `enter` occupa due celle adiacenti della riga più bassa nella colonna più a destra
        // (2) `⌫`/CLX sta nella colonna più a destra della riga più alta del tastierino
        for mode in [ViewMode::Standard, ViewMode::Programmer] {
            let kp_specs = keypad_button_specs_for_mode(mode);
            let expected_count = match mode {
                ViewMode::Standard => 25,
                ViewMode::Programmer => 20,
                ViewMode::Scientific => 25,
            };
            assert_eq!(
                kp_specs.len(),
                expected_count,
                "conteggio tasti keypad errato per {:?}",
                mode
            );

            let min_y = kp_specs.iter().map(|b| b.y).fold(f64::INFINITY, f64::min);
            let max_y = kp_specs
                .iter()
                .map(|b| b.y)
                .fold(f64::NEG_INFINITY, f64::max);
            let max_x_end = kp_specs
                .iter()
                .map(|b| b.x + b.width)
                .fold(f64::NEG_INFINITY, f64::max);

            let expected_double_width = KEYPAD_BOTTOM_BUTTON_WIDTH * 2.0 + 8.0;

            // Proprietà (1): Enter largo due tasti in basso a destra
            let enter = kp_specs
                .iter()
                .find(|b| b.title == "Enter")
                .unwrap_or_else(|| panic!("tasto Enter mancante in {:?}", mode));
            assert_eq!(
                enter.width, expected_double_width,
                "(1) enter deve occupare due celle adiacenti in {:?}",
                mode
            );
            assert_eq!(
                enter.y, min_y,
                "(1) enter deve trovarsi nella riga più bassa in {:?}",
                mode
            );
            assert_eq!(
                enter.x + enter.width,
                max_x_end,
                "(1) enter deve trovarsi nella colonna più a destra in {:?}",
                mode
            );

            // Proprietà (2):
            // Nel Programmatore ⌫ è in ultima colonna (x = 436.0), prima riga.
            // In Standard (Fase 9m2g) le quattro operazioni sono tutte a destra: in cima c'è ÷ (x = 420.0)
            // mentre ⌫ si trova in colonna 3 (x = 319.0).
            let rightmost_top = if mode == ViewMode::Programmer {
                kp_specs
                    .iter()
                    .find(|b| b.title == "⌫")
                    .unwrap_or_else(|| panic!("tasto ⌫ mancante in {:?}", mode))
            } else {
                let bs = kp_specs
                    .iter()
                    .find(|b| b.title == "⌫")
                    .unwrap_or_else(|| panic!("tasto ⌫ mancante in {:?}", mode));
                assert_eq!(
                    bs.x, KEYPAD_COLS_STANDARD[3],
                    "(2) ⌫ in colonna 3 in {:?}",
                    mode
                );
                assert_eq!(bs.y, max_y, "(2) ⌫ nella riga più alta in {:?}", mode);
                kp_specs
                    .iter()
                    .find(|b| b.title == "÷")
                    .unwrap_or_else(|| panic!("tasto ÷ mancante in {:?}", mode))
            };
            assert_eq!(
                rightmost_top.x + rightmost_top.width,
                max_x_end,
                "(2) il tasto in cima a destra ({}) deve trovarsi nella colonna più a destra in {:?}",
                rightmost_top.title,
                mode
            );
            assert_eq!(
                rightmost_top.y, max_y,
                "(2) il tasto in cima a destra ({}) deve trovarsi nella riga più alta in {:?}",
                rightmost_top.title, mode
            );
        }
    }

    #[test]
    fn test_no_overlaps_and_clear_display_all_views_fase_9r() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let win_w = mode.window_width();
            let disp_y = mode.display_base_y();
            let buttons = buttons_for_view(mode);

            // 1. Ogni tasto dentro i confini finestra e fuori dal display
            for btn in &buttons {
                assert!(
                    btn.x >= 0.0 && btn.x + btn.width <= win_w,
                    "Tasto '{}' in {:?} esce dalla finestra in x: x={}, w={}, win_w={}",
                    btn.title,
                    mode,
                    btn.x,
                    btn.width,
                    win_w
                );
                assert!(
                    btn.y >= 0.0 && btn.y + btn.height <= disp_y,
                    "Tasto '{}' in {:?} invade la fascia del display: y={}, h={}, disp_y={}",
                    btn.title,
                    mode,
                    btn.y,
                    btn.height,
                    disp_y
                );
            }

            // 2. Nessuna sovrapposizione tra coppie di tasti
            for i in 0..buttons.len() {
                for j in (i + 1)..buttons.len() {
                    let b1 = &buttons[i];
                    let b2 = &buttons[j];
                    let disjoint = b1.x + b1.width <= b2.x
                        || b2.x + b2.width <= b1.x
                        || b1.y + b1.height <= b2.y
                        || b2.y + b2.height <= b1.y;
                    assert!(
                        disjoint,
                        "Sovrapposizione in {:?} tra '{}' ({}, {}, {}, {}) e '{}' ({}, {}, {}, {})",
                        mode,
                        b1.title,
                        b1.x,
                        b1.y,
                        b1.width,
                        b1.height,
                        b2.title,
                        b2.x,
                        b2.y,
                        b2.width,
                        b2.height
                    );
                }
            }
        }
    }

    #[test]
    fn test_programmer_clear_position_and_clx_fase_9z() {
        // Fase 9z: il tasto Clear del programmatore sta nella cella immediatamente a sinistra di ⌫:
        // x = 352.0 (KEYPAD_COLS_PROGRAMMER[4]), y = 436.0, w = 76.0, h = 42.0.
        // Il tasto ⌫ sta a x = 436.0 (KEYPAD_COLS_PROGRAMMER[5]), y = 436.0.
        let prog_specs = keypad_button_specs_for_mode(ViewMode::Programmer);
        let clear_spec = prog_specs
            .iter()
            .find(|b| b.title == "Clear")
            .expect("tasto Clear deve esistere nel programmatore");
        let bs_spec = prog_specs
            .iter()
            .find(|b| b.title == "⌫")
            .expect("tasto ⌫ deve esistere nel programmatore");

        // Fissa i quattro numeri del tasto Clear del programmatore
        assert_eq!(clear_spec.x, 352.0, "x di Clear nel programmatore");
        assert_eq!(clear_spec.y, 436.0, "y di Clear nel programmatore");
        assert_eq!(clear_spec.width, 76.0, "width di Clear nel programmatore");
        assert_eq!(clear_spec.height, 76.0, "height di Clear nel programmatore");

        // Verifica adiacenza a sinistra di ⌫
        assert_eq!(bs_spec.x, 436.0, "x di ⌫ nel programmatore");
        assert_eq!(bs_spec.y, 436.0, "y di ⌫ nel programmatore");
        assert_eq!(
            clear_spec.y, bs_spec.y,
            "Clear e ⌫ devono stare sulla stessa riga"
        );
        assert_eq!(
            clear_spec.x + clear_spec.width + 8.0,
            bs_spec.x,
            "Clear deve trovarsi immediatamente a sinistra di ⌫ con gap 8pt"
        );

        // Verifica che nel catalogo programmatore ⌫ abbia acquisito la seconda etichetta CLX
        let prog_cat = catalog_for_view(ViewMode::Programmer);
        let bs_entry = prog_cat
            .iter()
            .find(|e| e.id == "backspace")
            .expect("backspace nel catalogo");
        assert_eq!(bs_entry.secondary_label, Some("CLX"));
        assert_eq!(bs_entry.secondary_action, Some(Action::ClearX));

        let clear_entry = prog_cat
            .iter()
            .find(|e| e.id == "clear")
            .expect("clear nel catalogo");
        assert_eq!(clear_entry.primary_label, "Clear");
        assert_eq!(clear_entry.primary_action, Action::Clear);
    }

    #[test]
    fn test_action_to_op_dual_spellings_fase_9z() {
        // Fase 9z: action_to_op deve riconoscere sia la grafia nuova che quella vecchia
        assert_eq!(action_to_op("Clear"), Some(Op::Clear));
        assert_eq!(action_to_op("clear"), Some(Op::Clear));
        assert_eq!(action_to_op("Mod"), Some(Op::Mod));
        assert_eq!(action_to_op("MOD"), Some(Op::Mod));
        assert_eq!(action_to_op("mod"), Some(Op::Mod));
        assert_eq!(action_to_op("Enter"), Some(Op::Enter));
        assert_eq!(action_to_op("enter"), Some(Op::Enter));
        // Cambio etichetta tasto EE -> Exp: action_to_op accetta Exp, EE ed ee
        assert_eq!(action_to_op("Exp"), Some(Op::Ee));
        assert_eq!(action_to_op("EE"), Some(Op::Ee));
        assert_eq!(action_to_op("ee"), Some(Op::Ee));
    }

    #[test]
    fn test_griglia_programmatore_buchi_raggruppati_fase_9z2() {
        // Il tastierino programmatore ha 20 tasti, uno dei quali (`Enter`) largo due celle:
        // 21 celle su una griglia 4x6 = 24. Tre celle vuote sono quindi STRUTTURALI, e la
        // richiesta di Stefano (10/12/2026) e' che stiano raggruppate nell'angolo in basso a
        // sinistra invece di lasciarne una isolata nella riga di +/− % ÷.
        let specs = keypad_button_specs_for_mode(ViewMode::Programmer);

        let mut xs: Vec<i64> = specs.iter().map(|s| s.x as i64).collect();
        xs.sort_unstable();
        xs.dedup();
        let mut ys: Vec<i64> = specs.iter().map(|s| s.y as i64).collect();
        ys.sort_unstable();
        ys.dedup();
        assert_eq!(xs, vec![184, 268, 352, 436], "colonne del tastierino");
        assert_eq!(
            ys,
            vec![16, 100, 184, 268, 352, 436],
            "righe del tastierino"
        );

        let mut vuote: Vec<(i64, i64)> = Vec::new();
        for &y in &ys {
            for &x in &xs {
                // Una cella e' occupata anche da un tasto largo due celle (`Enter`).
                let occupata = specs
                    .iter()
                    .any(|s| s.y as i64 == y && s.x as i64 <= x && x < (s.x + s.width) as i64);
                if !occupata {
                    vuote.push((x, y));
                }
            }
        }

        assert_eq!(
            vuote,
            vec![(184, 352), (184, 436), (268, 436)],
            "le tre celle vuote devono stare impacchettate nell'angolo in basso a sinistra"
        );
    }

    #[test]
    fn test_memory_keys_catalog_and_table_all_views_fase_9m2() {
        // Verifica che i quattro tasti di memoria (MS, MR, M+, M−) esistano
        // nel catalogo e nella tavola di ciascuna vista, con etichette e azioni corrette.
        let expected_keys = [
            ("mem_store", "MS", Action::MemoryStore, "MS"),
            ("mem_recall", "MR", Action::MemoryRecall, "MR"),
            ("mem_add", "M+", Action::MemoryAdd, "M+"),
            ("mem_sub", "M\u{2212}", Action::MemorySub, "M\u{2212}"),
        ];

        for &mode in &[
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let cat = catalog_for_view(mode);
            let buttons = buttons_for_view(mode);

            // Il conteggio di buttons_for_view coincide con il catalogo della vista
            assert_eq!(
                buttons.len(),
                cat.len(),
                "In {:?}, conteggio buttons_for_view ({}) diverso da catalog_for_view ({})",
                mode,
                buttons.len(),
                cat.len()
            );

            // Ciascuna voce di memoria è presente nel catalogo
            for (id, label, action, act_str) in expected_keys {
                let entry = cat
                    .iter()
                    .find(|e| e.id == id)
                    .unwrap_or_else(|| panic!("in {:?} manca la voce '{}' nel catalogo", mode, id));
                assert_eq!(entry.primary_label, label);
                assert_eq!(entry.primary_action, action);
                assert_eq!(entry.primary_action.as_action_str(), act_str);
                assert_eq!(entry.genre, KeyGenre::Capsule);
                assert_eq!(entry.secondary_label, None);
                assert_eq!(entry.secondary_action, None);

                // E nella tavola (ButtonSpec) (Fase 9m2g: larghezza 30.0)
                let btn = buttons
                    .iter()
                    .find(|b| b.title == label)
                    .unwrap_or_else(|| {
                        panic!("in {:?} manca il tasto '{}' nella tavola", mode, label)
                    });
                assert_eq!(btn.width, 30.0);
                assert_eq!(btn.height, 28.0);
                assert_eq!(btn.font_size, CAPSULE_FONT_SIZE);
                assert_eq!(
                    btn.shortcut, "",
                    "nessuna scorciatoia di tastiera per memoria"
                );
                assert!(
                    btn.tooltip.contains(" — "),
                    "il tooltip di '{}' deve contenere ' — ': {}",
                    label,
                    btn.tooltip
                );
            }

            // Ordine e posizioni esatte: Fase 9m2g: in tutte le viste a destra di RCL (374..512)
            let mem_specs = memory_button_specs_for_mode(mode);
            let xs: Vec<f64> = mem_specs.iter().map(|s| s.x).collect();
            assert_eq!(xs, MEMORY_BUTTON_COLS.to_vec());
            let ys: Vec<f64> = mem_specs.iter().map(|s| s.y).collect();
            assert_eq!(ys, vec![mode.capsule_y(); 4]);
        }
    }

    #[test]
    fn test_memory_keys_geometry_invariants_fase_9m2() {
        // 1. Il display resta alto esattamente 180 punti in ogni vista
        for &mode in &[
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let display_height = mode.window_height() - mode.display_base_y();
            assert_eq!(
                display_height, 180.0,
                "In {:?}, l'altezza del display deve essere 180 pt esatti",
                mode
            );
        }

        // 2. Fase 9m2g: la riga di memoria sta sulla STESSA riga delle capsule (a destra di RCL)
        // Standard: capsule e memoria 440..468, base display 480 (12 pt sopra capsule che finiscono a 468)
        assert_eq!(ViewMode::Standard.capsule_y(), 440.0);
        assert_eq!(ViewMode::Standard.memory_y(), 440.0);
        assert_eq!(ViewMode::Standard.display_base_y(), 480.0);
        assert_eq!(ViewMode::Standard.window_height(), 660.0);
        assert_eq!(
            ViewMode::Standard.display_base_y(),
            ViewMode::Standard.capsule_y() + 28.0 + 12.0
        );

        // Scientifica: capsule e memoria 560..588, base display 600 (12 pt sopra capsule che finiscono a 588)
        assert_eq!(ViewMode::Scientific.capsule_y(), 560.0);
        assert_eq!(ViewMode::Scientific.memory_y(), 560.0);
        assert_eq!(ViewMode::Scientific.display_base_y(), 600.0);
        assert_eq!(ViewMode::Scientific.window_height(), 780.0);
        assert_eq!(
            ViewMode::Scientific.display_base_y(),
            ViewMode::Scientific.capsule_y() + 28.0 + 12.0
        );

        // Programmatore: capsule e memoria 524..552, base display 660 invariata, finestra 840
        assert_eq!(ViewMode::Programmer.capsule_y(), 524.0);
        assert_eq!(ViewMode::Programmer.memory_y(), 524.0);
        assert_eq!(ViewMode::Programmer.display_base_y(), 660.0);
        assert_eq!(ViewMode::Programmer.window_height(), 840.0);
        // Nel Programmatore i tasti base a y = 612 finiscono a 640, quindi la base display (660) è >= 640 + 12
        assert!(ViewMode::Programmer.display_base_y() >= 612.0 + 28.0 + 12.0);

        // 3. Rapporto display/finestra
        assert_eq!(
            ViewMode::Standard.window_height(),
            ViewMode::Standard.display_base_y() + 180.0
        );
        assert_eq!(
            ViewMode::Scientific.window_height(),
            ViewMode::Scientific.display_base_y() + 180.0
        );
        assert_eq!(
            ViewMode::Programmer.window_height(),
            ViewMode::Programmer.display_base_y() + 180.0
        );
    }

    #[test]
    fn test_fase_9m2g_quattro_operazioni_stessa_x_e_ultima_colonna() {
        // Fase 9m2g: le quattro operazioni (+, −, ×, ÷) devono avere tutte la stessa x
        // e trovarsi nell'ultima colonna a destra (x = 420.0) in Standard e Scientifica.
        for &mode in &[ViewMode::Standard, ViewMode::Scientific] {
            let specs = keypad_button_specs_for_mode(mode);
            let op_plus = specs
                .iter()
                .find(|b| b.title == "+")
                .expect("tasto + mancante");
            let op_minus = specs
                .iter()
                .find(|b| b.title == "−")
                .expect("tasto − mancante");
            let op_mul = specs
                .iter()
                .find(|b| b.title == "×")
                .expect("tasto × mancante");
            let op_div = specs
                .iter()
                .find(|b| b.title == "÷")
                .expect("tasto ÷ mancante");

            // 1. Devono avere tutte la stessa x
            assert_eq!(
                op_plus.x, op_minus.x,
                "x di + ({}) != x di − ({}) in {:?}",
                op_plus.x, op_minus.x, mode
            );
            assert_eq!(
                op_minus.x, op_mul.x,
                "x di − ({}) != x di × ({}) in {:?}",
                op_minus.x, op_mul.x, mode
            );
            assert_eq!(
                op_mul.x, op_div.x,
                "x di × ({}) != x di ÷ ({}) in {:?}",
                op_mul.x, op_div.x, mode
            );

            // 2. Devono essere nell'ultima colonna a destra (x = 420.0, KEYPAD_COLS_SCIENTIFIC[4])
            assert_eq!(
                op_plus.x, 420.0,
                "le quattro operazioni devono stare all'ultima colonna x=420 in {:?}",
                mode
            );
            assert_eq!(
                op_plus.x, KEYPAD_COLS_SCIENTIFIC[4],
                "x delle operazioni deve coincidere con KEYPAD_COLS_SCIENTIFIC[4] in {:?}",
                mode
            );
        }
    }

    #[test]
    fn test_fase_9m2g_riga_in_alto_12_tasti_e_chiusura_512() {
        // Fase 9m2g: in tutte e tre le viste la riga in alto (alla y delle capsule)
        // contiene esattamente 12 tasti:
        // 2º (1), commutatore (1), angolo (1), 5 capsule (5), 4 memoria (4) = 12 tasti.
        // La riga parte a 16.0 e chiude esatta a 512.0.
        for &mode in &[
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let cap_y = mode.capsule_y();
            let mut top_row: Vec<ButtonSpec> = Vec::new();

            top_row.push(second_button_spec_for_mode(mode));
            top_row.push(toggle_button_spec(mode));
            top_row.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            top_row.extend(capsule_button_specs_for_mode(mode));
            top_row.extend(memory_button_specs_for_mode(mode));

            // Conteggio esatto: 12 tasti
            assert_eq!(
                top_row.len(),
                12,
                "in {:?} la riga in alto deve contenere esattamente 12 tasti",
                mode
            );

            // Tutti i tasti devono condividere la stessa coordinata verticale y = capsule_y()
            for btn in &top_row {
                assert_eq!(
                    btn.y, cap_y,
                    "in {:?} il tasto '{}' ha y={} invece di capsule_y={}",
                    mode, btn.title, btn.y, cap_y
                );
            }

            // Ordinamento per coordinata x crescente
            top_row.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());

            // Il primo tasto parte a 16.0
            assert_eq!(
                top_row.first().unwrap().x,
                16.0,
                "in {:?} la riga in alto deve partire a x=16.0",
                mode
            );

            // L'ultimo tasto finisce esatto a 512.0 (x + width == 512.0)
            let last = top_row.last().unwrap();
            let end_x = last.x + last.width;
            assert_eq!(
                end_x, 512.0,
                "in {:?} la riga in alto deve chiudere esatta a 512.0 (chiude a {})",
                mode, end_x
            );
        }
    }

    #[test]
    fn test_fase_9m2g_tasti_memoria_stessa_y_capsule_e_destra_di_rcl() {
        // Fase 9m2g: in tutte e tre le viste i quattro tasti di memoria (MS, MR, M+, M−)
        // stanno sulla stessa y delle capsule e a destra di RCL (x > 368.0).
        for &mode in &[
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let cap_specs = capsule_button_specs_for_mode(mode);
            let rcl = cap_specs
                .iter()
                .find(|b| b.title == "RCL")
                .expect("tasto RCL mancante tra le capsule");
            let rcl_right = rcl.x + rcl.width;
            assert_eq!(
                rcl_right, 368.0,
                "in {:?} la capsula RCL deve terminare a x=368.0 (trovato {})",
                mode, rcl_right
            );

            let mem_specs = memory_button_specs_for_mode(mode);
            assert_eq!(mem_specs.len(), 4);

            for mem in &mem_specs {
                // Stessa y delle capsule
                assert_eq!(
                    mem.y,
                    mode.capsule_y(),
                    "in {:?} il tasto memoria '{}' deve avere y={}, trovato {}",
                    mode,
                    mem.title,
                    mode.capsule_y(),
                    mem.y
                );
                // A destra di RCL: x >= 368.0
                assert!(
                    mem.x >= 368.0,
                    "in {:?} il tasto memoria '{}' (x={}) deve stare a destra di RCL (x >= 368.0)",
                    mode,
                    mem.title,
                    mem.x
                );
                assert!(
                    mem.x > rcl.x,
                    "in {:?} il tasto memoria '{}' deve stare a destra di RCL",
                    mode,
                    mem.title
                );
            }
        }
    }

    #[test]
    fn test_fase_10a_scale_model_invariants() {
        // Fase 10a: Il modello di scala in rpn-layout.
        // 1. Scale::new(1.0) riproduce la tavola: nessun ButtonSpec e nessuna finestra cambia
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let orig = buttons_for_view(mode);
            let scaled = buttons_for_view_scaled(mode, Scale::ONE);
            assert_eq!(orig, scaled);

            assert_eq!(mode.window_width_scaled(Scale::ONE), mode.window_width());
            assert_eq!(mode.window_height_scaled(Scale::ONE), mode.window_height());
            assert_eq!(
                mode.display_base_y_scaled(Scale::ONE),
                mode.display_base_y()
            );
        }

        // 2. Limiti e robustezza NaN/inf
        assert_eq!(Scale::MIN, 0.6);
        assert_eq!(Scale::MAX, 2.5);
        assert_eq!(Scale::new(0.1).factor(), 0.6);
        assert_eq!(Scale::new(9.0).factor(), 2.5);
        assert_eq!(Scale::new(f64::NAN), Scale::ONE);
        assert_eq!(Scale::new(f64::INFINITY), Scale::ONE);

        // 3. Proporzione esatta a 2.0x e 0.75x
        let s2 = Scale::new(2.0);
        let s075 = Scale::new(0.75);
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let orig = buttons_for_view(mode);
            let scaled_2 = buttons_for_view_scaled(mode, s2);
            let scaled_075 = buttons_for_view_scaled(mode, s075);

            for i in 0..orig.len() {
                let o = &orig[i];
                let b2 = &scaled_2[i];
                let b075 = &scaled_075[i];

                // Coordinate e misure moltiplicate
                assert_eq!(b2.x, o.x * 2.0);
                assert_eq!(b2.y, o.y * 2.0);
                assert_eq!(b2.width, o.width * 2.0);
                assert_eq!(b2.height, o.height * 2.0);
                assert_eq!(b2.font_size, o.font_size * 2.0);

                assert_eq!(b075.x, o.x * 0.75);
                assert_eq!(b075.y, o.y * 0.75);
                assert_eq!(b075.width, o.width * 0.75);
                assert_eq!(b075.height, o.height * 0.75);
                assert_eq!(b075.font_size, o.font_size * 0.75);

                // Codice/testo intoccato
                assert_eq!(b2.title, o.title);
                assert_eq!(b2.tooltip, o.tooltip);
                assert_eq!(b2.shortcut, o.shortcut);
                assert_eq!(b2.is_orange, o.is_orange);
            }
        }

        // 4. Invariante di non sovrapposizione e contenimento per diverse scale
        for s in [0.75, 1.0, 1.5] {
            let scale = Scale::new(s);
            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let win_w = mode.window_width_scaled(scale);
                let disp_y = mode.display_base_y_scaled(scale);
                let btns = buttons_for_view_scaled(mode, scale);

                for b in &btns {
                    assert!(b.x >= 0.0 && b.x + b.width <= win_w + 1e-9);
                    assert!(b.y >= 0.0 && b.y + b.height <= disp_y + 1e-9);
                }

                for i in 0..btns.len() {
                    for j in (i + 1)..btns.len() {
                        let b1 = &btns[i];
                        let b2 = &btns[j];
                        let disjoint = b1.x + b1.width <= b2.x + 1e-9
                            || b2.x + b2.width <= b1.x + 1e-9
                            || b1.y + b1.height <= b2.y + 1e-9
                            || b2.y + b2.height <= b1.y + 1e-9;
                        assert!(
                            disjoint,
                            "Sovrapposizione in {:?} a scala {}: '{}' e '{}'",
                            mode, s, b1.title, b2.title
                        );
                    }
                }
            }
        }
    }
}
