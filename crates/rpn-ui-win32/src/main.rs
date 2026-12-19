//! Frontend Windows nativo Win32 (`windows-rs`) per la calcolatrice RPN.
// N/A
//! Terzo frontend dell'applicazione RPN (dopo macOS e GTK/Linux):
//! - Classe finestra registrata a mano e ciclo dei messaggi nativo;
//! - Tasti, etichette, azioni e geometrie ricavati direttamente dalla tavola condivisa `rpn-layout`;
//! - Pulsanti owner-drawn per i 12 tasti scientifici con etichetta doppia (funzione 1 sotto, funzione 2 sopra);
//! - Display con le 4 righe (T, Z, Y, X), contatore `STACK: n` e indicatore del formato;
//! - Menu nativo (Vista, Angolo, Formato numerico con selezione decimali);
//! - Preferenze salvate in `%APPDATA%\RPN\prefs.ini` (o `%USERPROFILE%\.config\rpn\prefs.ini`),
//!   con override tramite `RPN_CONFIG_DIR` per garantire l'isolamento dei test.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod prefs;
mod spec;
mod ui;
pub mod verify;

#[cfg(not(windows))]
fn main() {
    eprintln!("rpn-app-win32: supportato solo su Windows.");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    use std::path::PathBuf;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, MSG, TranslateMessage,
    };

    // Lettura argomenti CLI (--dump-png, --verify-png, --verify-themes, --view, --appearance, --dpi-info) o variabili d'ambiente
    let mut dump_arg = None;
    let mut verify_arg = None;
    let mut verify_themes_arg = None;
    let mut view_arg = None;
    let mut appearance_arg = None;
    let mut is_dark_arg = false;
    let mut dpi_info_arg = false;
    let mut scale_arg = None;
    let args: Vec<String> = std::env::args().collect();
    let mut iter = args.into_iter().skip(1);
    while let Some(arg) = iter.next() {
        if arg == "--dump-png" {
            if let Some(val) = iter.next() {
                dump_arg = Some(val);
            }
        } else if let Some(path) = arg.strip_prefix("--dump-png=") {
            dump_arg = Some(path.to_string());
        } else if arg == "--verify-png" {
            if let Some(val) = iter.next() {
                verify_arg = Some(val);
            }
        } else if let Some(path) = arg.strip_prefix("--verify-png=") {
            verify_arg = Some(path.to_string());
        } else if arg == "--verify-themes" || arg == "--verify-luminance" {
            if let Some(val) = iter.next() {
                verify_themes_arg = Some(val);
            }
        } else if let Some(pair) = arg
            .strip_prefix("--verify-themes=")
            .or_else(|| arg.strip_prefix("--verify-luminance="))
        {
            verify_themes_arg = Some(pair.to_string());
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
        } else if let Some(app_str) = arg
            .strip_prefix("--appearance=")
            .or_else(|| arg.strip_prefix("--theme="))
        {
            appearance_arg = Some(app_str.to_string());
        } else if arg == "--is-dark" {
            is_dark_arg = true;
        } else if arg == "--dpi-info" {
            dpi_info_arg = true;
        } else if arg == "--scale" {
            if let Some(val) = iter.next() {
                scale_arg = val.parse::<f64>().ok();
            }
        } else if let Some(val) = arg.strip_prefix("--scale=") {
            scale_arg = val.parse::<f64>().ok();
        }
    }

    // Modalità interrogazione consapevolezza DPI
    if dpi_info_arg {
        let _ = ui::win::init_dpi_awareness();
        let (code, desc) = ui::win::query_dpi_awareness();
        let dummy_prefs = prefs::load_preferences();
        let hwnd_opt = ui::win::create_main_window(&dummy_prefs).ok();
        let dpi = hwnd_opt.map(ui::win::get_window_dpi).unwrap_or_else(|| {
            ui::win::get_window_dpi(windows::Win32::Foundation::HWND(std::ptr::null_mut()))
        });
        if let Some(h) = hwnd_opt {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(h);
            }
        }
        println!("=== INFORMAZIONI DPI WIN32 ===");
        println!("GetProcessDpiAwareness: {} ({})", code, desc);
        println!("DPI rilevato: {}", dpi);
        println!("Fattore di scala: {:.2}", dpi as f64 / 96.0);
        if code == 0 {
            eprintln!("ERRORE: la consapevolezza DPI è 0 (PROCESS_DPI_UNAWARE)");
            std::process::exit(1);
        }
        println!("ESITO: CONFORME (consapevolezza DPI attiva: {})", desc);
        return;
    }

    // Modalità verifica contrasto tra screenshot Chiaro e Scuro
    if let Some(verify_pair) = verify_themes_arg {
        let parts: Vec<&str> = verify_pair.split(',').collect();
        if parts.len() != 2 {
            eprintln!(
                "rpn-app-win32: formato --verify-themes non valido. Uso: --verify-themes=chiaro.png,scuro.png"
            );
            std::process::exit(1);
        }
        let p_light = PathBuf::from(parts[0]);
        let p_dark = PathBuf::from(parts[1]);
        match verify::compare_png_files_luminance(&p_light, &p_dark) {
            Ok(report) => {
                println!("=== VERIFICA CONTRASTO TEMI WIN32 ===");
                println!(
                    "Immagine Chiaro: {} (luminanza media: {:.2})",
                    p_light.display(),
                    report.luminance_light
                );
                println!(
                    "Immagine Scuro:  {} (luminanza media: {:.2})",
                    p_dark.display(),
                    report.luminance_dark
                );
                println!(
                    "Differenza: {:.2} (soglia richiesta: >= {:.2})",
                    report.delta, report.threshold
                );
                if report.is_valid {
                    println!("ESITO: OK (contrasto netto tra i due temi)");
                    return;
                }
                eprintln!(
                    "ESITO: FALLITO (differenza luminanza {:.2} < soglia {:.2})",
                    report.delta, report.threshold
                );
                std::process::exit(1);
            }
            Err(err) => {
                eprintln!("rpn-app-win32: errore verifica contrasto PNG: {err}");
                std::process::exit(1);
            }
        }
    }

    // Modalità verifica screenshot: controlla in modo misurabile che l'immagine PNG
    // contenga la tastiera (pulsanti, etichette e colori non di sfondo)
    if let Some(verify_path) = verify_arg {
        let path = PathBuf::from(verify_path);
        match verify::verify_png_file(&path, is_dark_arg) {
            Ok(report) => {
                println!("=== VERIFICA SCREENSHOT WIN32 ===");
                println!("File: {}", path.display());
                println!("Dimensioni: {}x{}", report.width, report.height);
                println!("Regione tastiera (y >= {}):", report.keyboard_y_start);
                println!("  Pixel totali: {}", report.keyboard_pixels_total);
                println!("  Pixel non di sfondo: {}", report.non_bg_pixels);
                println!("  Colori distinti: {}", report.unique_colors);
                println!(
                    "  Colore sfondo stimato (BGR): 0x{:06X}",
                    report.bg_color_bgr
                );
                if report.is_valid && report.is_content_present {
                    println!("ESITO: OK (tastiera presente e verificata)");
                    return;
                }
                eprintln!(
                    "ESITO: FALLITO (immagine priva di controlli tastiera: {} pixel non di sfondo < {}, {} colori < {}, {} pixel contenuto < {})",
                    report.non_bg_pixels,
                    verify::MIN_KEYBOARD_NON_BG_PIXELS,
                    report.unique_colors,
                    verify::MIN_KEYBOARD_UNIQUE_COLORS,
                    0, // Placeholder
                    verify::MIN_CONTENT_PIXELS
                );
                std::process::exit(1);
            }
            Err(err) => {
                eprintln!("rpn-app-win32: errore verifica PNG: {err}");
                std::process::exit(1);
            }
        }
    }

    let dump_path_opt = dump_arg.or_else(|| std::env::var("RPN_DUMP_PNG").ok());
    let view_str_opt = view_arg.or_else(|| std::env::var("RPN_VIEW").ok());
    let appearance_str_opt = appearance_arg.or_else(|| std::env::var("RPN_APPEARANCE").ok());

    let mut prefs = prefs::load_preferences();
    if let Some(ref view_str) = view_str_opt {
        prefs.view_mode = spec::ViewMode::from_str_lossy(view_str);
    }
    if let Ok(angle_str) = std::env::var("RPN_ANGLE_MODE") {
        prefs.angle_mode = rpn_layout::angle_mode_from_str_lossy(&angle_str);
    }
    if let Some(ref app_str) = appearance_str_opt {
        prefs.appearance = prefs::AppearanceMode::from_str_lossy(app_str);
    }

    let scale_opt = scale_arg.or_else(|| {
        std::env::var("RPN_SCALE")
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
    });
    let initial_scale = scale_opt
        .map(rpn_layout::scale::Scale::new)
        .unwrap_or_else(|| rpn_layout::scale::Scale::new(prefs.scale));

    let hwnd = match ui::win::create_main_window_with_scale(&prefs, initial_scale) {
        Ok(h) => h,
        Err(err) => {
            eprintln!("rpn-app-win32: inizializzazione fallita: {err}");
            std::process::exit(1);
        }
    };

    // Modalità screenshot WIC: cattura la finestra su file PNG ed esce
    if let Some(dump_path) = dump_path_opt {
        let path = PathBuf::from(dump_path);
        if let Err(err) = unsafe { ui::win::dump_window_to_png(hwnd, &path) } {
            eprintln!("rpn-app-win32: errore dump PNG con WIC: {err}");
            std::process::exit(1);
        }
        return;
    }

    // Ciclo nativo dei messaggi Win32
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::spec::*;
    use rpn_core::{DisplayFormat, DisplayStyle, Engine, Value};

    #[test]
    fn test_all_catalogs_and_button_counts() {
        // Vista Standard: 37 tasti (25 tastierino 5 cols + 5 capsule + 4 memoria + toggle + 2º + angle)
        let std_cat = rpn_layout::catalog_for_view(ViewMode::Standard);
        assert_eq!(std_cat.len(), 37, "Standard: esattamente 37 tasti");

        // Vista Scientifica: 49 tasti (25 tastierino 6 cols + 12 scientifici + 5 capsule + 4 memoria + toggle + 2º + angle)
        let sci_cat = rpn_layout::catalog_for_view(ViewMode::Scientific);
        assert_eq!(sci_cat.len(), 49, "Scientifica: esattamente 49 tasti");

        // Vista Programmatore: 115 tasti (20 tastierino + 9 bit op + 6 hex + 5 capsule + 4 memoria + 4 basi + 64 bit word + toggle + 2º + angle)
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
        assert_eq!(INVERSE_PAIRS.len(), 12);
    }

    #[test]
    fn test_scientific_twelve_slots_match_inverse_pairs() {
        for (slot, pair) in SCI_SLOTS.iter().zip(INVERSE_PAIRS.iter()) {
            assert_eq!(slot.slot, pair.slot);
            assert_eq!(slot.level1_title, pair.direct_label);
            assert_eq!(slot.level2_title, pair.inverse_label);
        }
    }

    #[test]
    fn test_display_rows_and_stack_counter() {
        let mut engine = Engine::new();

        // 1. Pila vuota
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "0");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");
        assert_eq!(engine.stack().len(), 0);

        // 2. Un valore sullo stack: 42
        engine.push_number(Value::Real(42.0));
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "42");
        assert_eq!(y, "");
        assert_eq!(z, "");
        assert_eq!(t, "");
        assert_eq!(engine.stack().len(), 1);

        // 3. Cinque valori sullo stack: 10, 20, 30, 40, 50
        engine.clear();
        for &v in &[10.0, 20.0, 30.0, 40.0, 50.0] {
            engine.push_number(Value::Real(v));
        }
        assert_eq!(engine.stack().len(), 5);

        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "50");
        assert_eq!(y, "40");
        assert_eq!(z, "30");
        assert_eq!(t, "20");

        // 4. Formato diverso da Norm (es. Fix 2) produce indicatore e stringhe formattate
        engine.set_display_style(DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        });
        assert_eq!(
            engine.display_style().indicator_label(),
            Some("FIX 2".to_string())
        );

        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::None);
        assert_eq!(x, "50.00");
        assert_eq!(y, "40.00");
        assert_eq!(z, "30.00");
        assert_eq!(t, "20.00");

        // 5. In formato Norm l'indicatore è None (visibile solo fuori da Norm)
        engine.set_display_style(DisplayStyle::default());
        assert_eq!(engine.display_style().indicator_label(), None);
    }

    #[test]
    fn test_coordinate_conversion_adheres_to_table_geometry() {
        // Finestra Standard: 528 x 660 (fase 9m2g: la riga di memoria entra nelle capsule)
        assert_eq!(WINDOW_WIDTH_STANDARD_I32, 528);
        assert_eq!(WINDOW_HEIGHT_STANDARD_I32, 660);

        // Finestra Scientifica: 528 x 780
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC_I32, 528);
        assert_eq!(WINDOW_HEIGHT_SCIENTIFIC_I32, 780);

        // Finestra Programmatore: 528 x 840
        assert_eq!(WINDOW_WIDTH_PROGRAMMER_I32, 528);
        assert_eq!(WINDOW_HEIGHT_PROGRAMMER_I32, 840);

        // Coordinate Win32 (origine in alto a sinistra):
        // Per altezza standard 660 (fase 9m2g: la finestra perde la riga di memoria):
        // Riga 0 tastierino (y = 16, h = 76) => win_y = 660 - 16 - 76 = 568
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 16.0, 76.0), 568);
        // Riga 4 tastierino (y = 352, h = 76) => win_y = 660 - 352 - 76 = 232
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 352.0, 76.0), 232);
        // Riga capsule (y = 440, h = 28) => win_y = 660 - 440 - 28 = 192
        assert_eq!(to_win_y(WINDOW_HEIGHT_STANDARD, 440.0, 28.0), 192);
    }

    #[cfg(windows)]
    #[test]
    fn test_window_dump_and_verify_has_keyboard() {
        let prefs = crate::prefs::Preferences::default();
        let hwnd =
            crate::ui::win::create_main_window(&prefs).expect("creazione finestra principale");
        let temp_dir = std::env::temp_dir().join(format!(
            "rpn_test_win_dump_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&temp_dir);
        let png_path = temp_dir.join("test_screenshot.png");

        unsafe {
            crate::ui::win::dump_window_to_png(hwnd, &png_path).expect("dump window to png");
        }

        assert!(png_path.exists(), "Il file PNG deve essere stato creato");

        let report = crate::verify::verify_png_file(&png_path, false).expect("verifica PNG");
        assert!(
            report.is_valid,
            "Lo screenshot deve superare la verifica misurabile della tastiera: trovati {} pixel non di sfondo (min {}), {} colori (min {})",
            report.non_bg_pixels,
            crate::verify::MIN_KEYBOARD_NON_BG_PIXELS,
            report.unique_colors,
            crate::verify::MIN_KEYBOARD_UNIQUE_COLORS
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[cfg(windows)]
    #[test]
    fn test_window_receives_wm_keydown_and_updates_state() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, SendMessageW, WM_CHAR, WM_KEYDOWN,
        };

        let prefs = crate::prefs::Preferences::default();
        let hwnd =
            crate::ui::win::create_main_window(&prefs).expect("creazione finestra principale");

        unsafe {
            // 1. Invia digitazione '5' (coppia reale Win32: WM_KEYDOWN + WM_CHAR con '5')
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x35)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('5' as usize)), Some(LPARAM(0)));
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut crate::ui::win::AppState;
            assert!(!state_ptr.is_null());
            assert_eq!(
                (*state_ptr).controller.buffer,
                "5",
                "Dopo WM_KEYDOWN + WM_CHAR con '5', il buffer deve contenere '5'"
            );

            // 2. Invia Enter (VK_RETURN = 0x0D, tasto di controllo gestito in WM_KEYDOWN senza WM_CHAR)
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x0D)), Some(LPARAM(0)));
            assert_eq!(
                (*state_ptr).controller.buffer,
                "",
                "Dopo Enter, il buffer viene riversato nello stack"
            );
            // Dopo Enter il buffer viene riversato E la cima viene duplicata: e' il comportamento
            // HP, quello chiesto da Stefano (`enter` duplica la cima: `5 enter +` -> 10, e con il
            // buffer vuoto `enter` leaves due livelli uguali). Quindi X = 5 e Y = 5.
            assert_eq!(
                (*state_ptr).controller.engine.stack().len(),
                2,
                "Dopo Enter: X=5 e Y=5 (enter duplica la cima, comportamento HP)"
            );
            let top_is_five = match (*state_ptr).controller.engine.top() {
                Some(rpn_core::Value::Real(v)) => (v - 5.0).abs() < 1e-12,
                Some(rpn_core::Value::Int(i)) => i == 5,
                _ => false,
            };
            assert!(top_is_five, "Dopo Enter la cima deve valere 5");

            // 3. Invia '3' (VK_3 = 0x33 + WM_CHAR '3')
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x33)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('3' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "3");

            // 4. Invia '+' (VK_ADD = 0x6B, operatore tastierino gestito direttamente in WM_KEYDOWN)
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x6B)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "");
            assert_eq!((*state_ptr).controller.engine.stack().len(), 1);
            if let Some(rpn_core::Value::Real(v)) = (*state_ptr).controller.engine.top() {
                assert!(
                    (v - 8.0).abs() < 1e-12,
                    "5 + 3 deve produrre 8.0 nello stack"
                );
            } else {
                panic!("Atteso valore reale 8.0 in cima allo stack");
            }

            // 5. Backspace (VK_BACK = 0x08) con buffer vuoto: NON fa drop dell'elemento, applica
            // `Op::ClearX` (cima = 0). Regola documentata in hp-stack-enter-lastx-clx.md («buffer
            // non vuoto -> backspace, altrimenti `Op::ClearX`») ed e' cio' che fa la UI macOS;
            // l'oracolo (la CLI) lo conferma: `5 enter 3 + clx` -> [0], un solo elemento a zero.
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x08)), Some(LPARAM(0)));
            assert_eq!(
                (*state_ptr).controller.engine.stack().len(),
                1,
                "Backspace con buffer vuoto applica ClearX: la pila resta di un elemento"
            );
            let top_is_zero = match (*state_ptr).controller.engine.top() {
                Some(rpn_core::Value::Real(v)) => v.abs() < 1e-12,
                Some(rpn_core::Value::Int(i)) => i == 0,
                _ => false,
            };
            assert!(top_is_zero, "Dopo ClearX la cima deve valere 0");

            // 6. Invia '7' poi Escape (VK_ESCAPE = 0x1B): azzera
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x37)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('7' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "7");
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x1B)), Some(LPARAM(0)));
            assert_eq!(
                (*state_ptr).controller.buffer,
                "",
                "Escape azzera il buffer"
            );
            assert_eq!((*state_ptr).controller.engine.stack().len(), 0);

            // 7. Passaggio a vista Programmatore, base HEX, e digitazione 'C' (VK_C = 0x43 +
            // WM_CHAR 'C'): in vista Programmatore 'C' inserisce la cifra esadecimale C (C_hex),
            // NON cancella lo stack. La base va dichiarata HEX: dalla fase 9m2f le lettere A..F
            // (e C_hex) sono inerti quando la base non e' HEX — vedi
            // spec::tests::test_programmatore_cifre_esadecimali_fase_9m2f.
            use windows::Win32::UI::WindowsAndMessaging::WM_COMMAND;
            SendMessageW(
                hwnd,
                WM_COMMAND,
                Some(WPARAM(crate::ui::win::IDM_VIEW_PROGRAMMER)),
                Some(LPARAM(0)),
            );
            assert_eq!(
                (*state_ptr).controller.view_mode,
                rpn_layout::ViewMode::Programmer
            );
            (*state_ptr).controller.set_base(rpn_core::Base::Hex);

            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x43)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('C' as usize)), Some(LPARAM(0)));
            assert_eq!(
                (*state_ptr).controller.buffer,
                "C",
                "In vista Programmatore il tasto 'C' deve inserire la cifra esadecimale 'C' nel buffer"
            );

            // Backspace cancella 'C' dal buffer
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x08)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "");

            // Ritorno a vista Standard
            SendMessageW(
                hwnd,
                WM_COMMAND,
                Some(WPARAM(crate::ui::win::IDM_VIEW_STANDARD)),
                Some(LPARAM(0)),
            );
            assert_eq!(
                (*state_ptr).controller.view_mode,
                rpn_layout::ViewMode::Standard
            );

            let _ = DestroyWindow(hwnd);
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_physical_keyboard_message_pairs_no_duplication() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, SendMessageW, WM_CHAR, WM_KEYDOWN,
        };

        let prefs = crate::prefs::Preferences::default();
        let hwnd =
            crate::ui::win::create_main_window(&prefs).expect("creazione finestra principale");

        unsafe {
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut crate::ui::win::AppState;
            assert!(!state_ptr.is_null());

            // 1. WM_KEYDOWN con VK_1, poi WM_CHAR con '1' -> il buffer deve contenere "1", non "11"
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x31)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('1' as usize)), Some(LPARAM(0)));
            assert_eq!(
                (*state_ptr).controller.buffer,
                "1",
                "Digitazione '1' da tastiera fisica (WM_KEYDOWN + WM_CHAR) non deve raddoppiare"
            );

            // 2. Operatore del tastierino (VK_ADD + suo WM_CHAR) -> un solo effetto
            // Reset buffer e stack, prepariamo: 5 enter 3
            (*state_ptr).controller.buffer.clear();
            (*state_ptr).controller.engine.clear();
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x35)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('5' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x0D)), Some(LPARAM(0))); // Enter (senza WM_CHAR)
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x33)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('3' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "3");

            // Invio VK_ADD (0x6B) + suo WM_CHAR('+')
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x6B)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('+' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "");
            assert_eq!(
                (*state_ptr).controller.engine.stack().len(),
                1,
                "VK_ADD + WM_CHAR('+') deve eseguire una sola addizione"
            );
            let top_val = match (*state_ptr).controller.engine.top() {
                Some(rpn_core::Value::Real(v)) => v,
                Some(rpn_core::Value::Int(i)) => i as f64,
                _ => 0.0,
            };
            assert!(
                (top_val - 8.0).abs() < 1e-12,
                "5 + 3 con tastierino deve dare 8.0"
            );

            // Verifica operatore del tastierino anche SENZA WM_CHAR (configurazioni dove WM_CHAR non viene emesso)
            // Stack ha [8.0]. Inseriamo 2 e poi solo WM_KEYDOWN(VK_ADD):
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x32)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('2' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x6B)), Some(LPARAM(0))); // solo WM_KEYDOWN
            assert_eq!((*state_ptr).controller.engine.stack().len(), 1);
            let top_val2 = match (*state_ptr).controller.engine.top() {
                Some(rpn_core::Value::Real(v)) => v,
                Some(rpn_core::Value::Int(i)) => i as f64,
                _ => 0.0,
            };
            assert!(
                (top_val2 - 10.0).abs() < 1e-12,
                "VK_ADD senza WM_CHAR deve comunque sommare (8 + 2 = 10)"
            );

            // 3. Invio e Backspace senza WM_CHAR (è così che arrivano) -> devono continuare a funzionare
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x37)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('7' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "7");
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x08)), Some(LPARAM(0))); // Backspace senza WM_CHAR
            assert_eq!(
                (*state_ptr).controller.buffer,
                "",
                "Backspace senza WM_CHAR cancella il buffer"
            );

            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x39)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('9' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x0D)), Some(LPARAM(0))); // Enter senza WM_CHAR
            assert_eq!(
                (*state_ptr).controller.buffer,
                "",
                "Enter senza WM_CHAR riversa il buffer nello stack"
            );

            // Escape senza WM_CHAR azzera stack e buffer
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x1B)), Some(LPARAM(0))); // Escape senza WM_CHAR
            assert_eq!((*state_ptr).controller.buffer, "");
            assert_eq!((*state_ptr).controller.engine.stack().len(), 0);

            // 4. I simboli che richiedono Shift ('!', '%') -> devono funzionare una volta sola
            // Fattoriale '!': 3 enter ! -> 6
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x33)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('3' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x0D)), Some(LPARAM(0))); // Enter
            // Su tastiera italiana Shift+1 produce '!': arriva WM_KEYDOWN con VK_1 e poi WM_CHAR con '!'
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x31)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('!' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "");
            let fact_val = match (*state_ptr).controller.engine.top() {
                Some(rpn_core::Value::Real(v)) => v,
                Some(rpn_core::Value::Int(i)) => i as f64,
                _ => 0.0,
            };
            assert!(
                (fact_val - 6.0).abs() < 1e-12,
                "3! deve fare 6 (fattoriale applicato una sola volta)"
            );

            // Percentuale '%': 50 enter 10 % -> 5
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x35)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('5' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x30)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('0' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x0D)), Some(LPARAM(0))); // Enter
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x31)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('1' as usize)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x30)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('0' as usize)), Some(LPARAM(0)));
            // Shift+5 produce '%': arriva WM_KEYDOWN con VK_5 e poi WM_CHAR con '%'
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x35)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('%' as usize)), Some(LPARAM(0)));
            assert_eq!((*state_ptr).controller.buffer, "");
            let pct_val = match (*state_ptr).controller.engine.top() {
                Some(rpn_core::Value::Real(v)) => v,
                Some(rpn_core::Value::Int(i)) => i as f64,
                _ => 0.0,
            };
            assert!(
                (pct_val - 5.0).abs() < 1e-12,
                "10% di 50 deve fare 5 (percentuale applicata una sola volta)"
            );

            let _ = DestroyWindow(hwnd);
        }
    }

    /// La scorciatoia di tastiera accende lo stesso lampo del clic.
    ///
    /// Gira solo sulla gamba Windows della CI (come il test del lampo col mouse).
    #[cfg(windows)]
    #[test]
    fn test_scorciatoia_accende_il_lampo_del_tasto() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, SendMessageW, WM_CHAR, WM_KEYDOWN,
            WM_TIMER,
        };

        let prefs = crate::prefs::Preferences::default();
        let hwnd =
            crate::ui::win::create_main_window(&prefs).expect("creazione finestra principale");

        unsafe {
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut crate::ui::win::AppState;
            assert!(!state_ptr.is_null());
            let state = &mut *state_ptr;

            // La coppia reale della tastiera: WM_KEYDOWN (VK_5) + WM_CHAR '5'.
            SendMessageW(hwnd, WM_KEYDOWN, Some(WPARAM(0x35)), Some(LPARAM(0)));
            SendMessageW(hwnd, WM_CHAR, Some(WPARAM('5' as usize)), Some(LPARAM(0)));

            assert_eq!(
                state.controller.buffer, "5",
                "la scorciatoia 5 deve arrivare al motore"
            );
            assert_eq!(
                state.pressed_key_id.as_deref(),
                Some("5"),
                "la scorciatoia 5 deve accendere il tasto 5, come farebbe il clic"
            );

            SendMessageW(
                hwnd,
                WM_TIMER,
                Some(WPARAM(crate::ui::win::KEY_FLASH_TIMER_ID)),
                Some(LPARAM(0)),
            );
            assert!(
                state.pressed_key_id.is_none(),
                "scaduto il timer il tasto acceso dalla scorciatoia deve tornare a riposo"
            );

            let _ = DestroyWindow(hwnd);
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_dpi_awareness_is_active_and_not_unaware() {
        let _level = crate::ui::win::init_dpi_awareness();
        let (awareness, desc) = crate::ui::win::query_dpi_awareness();
        assert_ne!(
            awareness, 0,
            "La consapevolezza DPI non deve essere 0 (unaware): {}",
            desc
        );
    }

    /// Il lampo di pressione: il tasto resta acceso dopo il rilascio e si spegne col timer.
    ///
    /// Gira solo sulla gamba Windows della CI: da questo Mac i test della UI Win32 non si
    /// eseguono (check.sh la verifica solo *per tipo*, con clippy sul target MSVC).
    #[cfg(windows)]
    #[test]
    fn test_lampo_di_pressione_resta_acceso_dopo_il_rilascio() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, SendMessageW, WM_LBUTTONDOWN,
            WM_LBUTTONUP, WM_TIMER,
        };

        let prefs = crate::prefs::Preferences::default();
        let hwnd =
            crate::ui::win::create_main_window(&prefs).expect("creazione finestra principale");

        unsafe {
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut crate::ui::win::AppState;
            assert!(!state_ptr.is_null());
            let state = &mut *state_ptr;
            let dpi = state.dpi;
            let scala = crate::spec::dpi_scale_factor(dpi);
            let (_, altezza) = crate::spec::window_dimensions_for_view(state.controller.view_mode);

            // Centro del tasto «7» della vista standard: stesse specifiche della tavola e
            // stesso ribaltamento verticale che usa il disegno (y dall'alto).
            let chiave = crate::spec::interactive_keys_for_view(
                state.controller.view_mode,
                state.controller.engine.angle_mode(),
            )
            .into_iter()
            .find(|k| k.spec.title == "7")
            .expect("il tasto «7» deve esistere nella tavola della vista standard");
            let x_px = (scala * (chiave.spec.x + chiave.spec.width / 2.0)) as i32;
            let y_px = (scala * (altezza as f64 - chiave.spec.y - chiave.spec.height / 2.0)) as i32;
            let punto = LPARAM((((y_px as isize) << 16) | (x_px as isize & 0xFFFF)) as isize);

            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(0)), Some(punto));
            assert_eq!(
                state.pressed_key_id.as_deref(),
                Some("7"),
                "premendo il tasto, il suo id deve risultare premuto (colore «premuto»)"
            );

            SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(punto));
            // Una cifra premuta resta nel buffer di digitazione fino al primo operatore
            // (o a Enter): e' l'oracolo della UI, non la pila — chiederlo alla pila e'
            // l'errore che questo test ha fatto al primo giro.
            assert_eq!(
                state.controller.buffer, "7",
                "al rilascio l'azione del tasto deve essere eseguita (cifra nel buffer)"
            );
            assert_eq!(
                state.pressed_key_id.as_deref(),
                Some("7"),
                "dopo il rilascio il lampo deve restare acceso: prima si spegneva col dito"
            );

            SendMessageW(
                hwnd,
                WM_TIMER,
                Some(WPARAM(crate::ui::win::KEY_FLASH_TIMER_ID)),
                Some(LPARAM(0)),
            );
            assert!(
                state.pressed_key_id.is_none(),
                "scaduto il timer del lampo il tasto deve tornare a riposo"
            );

            let _ = DestroyWindow(hwnd);
        }
    }
}
