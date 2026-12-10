//! Posizionamento geometrico dei tasti per la UI GTK ricavato dalla tavola condivisa.
//!
//! Questo modulo calcola la collocazione assoluta di ciascun tasto nel sistema di
//! coordinate GTK (origine in alto a sinistra), applicando il ribaltamento verticale
//! rispetto alle coordinate canoniche di `rpn-layout` (origine in basso a sinistra).
//! È un modulo puro: non dipende da GTK né da display server.

use rpn_core::AngleMode;
use rpn_layout::{
    ButtonSpec, ViewMode, angle_button_spec_for_mode, base_button_specs, bit_op_button_specs,
    bit_row_specs, capsule_button_specs, capsule_button_specs_for_mode, hex_button_specs,
    keypad_button_specs_for_mode, memory_button_specs_for_mode, scientific_button_specs,
    second_button_spec_for_mode, toggle_button_spec,
};

/// Rettangolo con coordinate e dimensioni nel sistema GTK (origine in alto a sinistra).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Converte la specifica di un pulsante (con origine in basso a sinistra)
/// nel corrispondente `Rect` GTK (con origine in alto a sinistra).
///
/// Formula canonica di ribaltamento:
/// `y_gtk = window_height - spec.y - spec.height`
#[inline]
#[must_use]
pub fn rect_from_spec(spec: &ButtonSpec, window_height: f64) -> Rect {
    Rect {
        x: spec.x,
        y: window_height - spec.y - spec.height,
        width: spec.width,
        height: spec.height,
    }
}

/// Restituisce l'elenco completo dei tasti disegnati per la vista indicata,
/// nell'ordine canonico di creazione dei widget:
/// 1. `toggle`
/// 2. `angle`
/// 3. `2º`
/// 4. 5 capsule
/// 5. tastierino numerico (`keypad_button_specs_for_mode`)
/// 6. se scientifica: 12 scientifici
/// 7. se programmatore: 9 operazioni sui bit, 6 esadecimali A-F, 4 basi, 64 bit.
#[must_use]
pub fn key_rects_for_view(mode: ViewMode) -> Vec<(&'static str, Rect)> {
    let window_h = mode.window_height();
    let specs = button_specs_in_creation_order(mode);

    specs
        .into_iter()
        .map(|spec| (spec.title, rect_from_spec(&spec, window_h)))
        .collect()
}

/// Raccoglie le specifiche dei pulsanti della vista nell'ordine canonico di creazione.
#[must_use]
pub fn button_specs_in_creation_order(mode: ViewMode) -> Vec<ButtonSpec> {
    match mode {
        ViewMode::Standard => {
            let mut v = Vec::with_capacity(37);
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v.push(second_button_spec_for_mode(mode));
            v.extend(capsule_button_specs(false));
            v.extend(memory_button_specs_for_mode(mode));
            v.extend(keypad_button_specs_for_mode(mode));
            v
        }
        ViewMode::Scientific => {
            let mut v = Vec::with_capacity(49);
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v.push(second_button_spec_for_mode(mode));
            v.extend(capsule_button_specs(true));
            v.extend(memory_button_specs_for_mode(mode));
            v.extend(keypad_button_specs_for_mode(mode));
            v.extend(scientific_button_specs());
            v
        }
        ViewMode::Programmer => {
            let mut v = Vec::with_capacity(115);
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v.push(second_button_spec_for_mode(mode));
            v.extend(capsule_button_specs_for_mode(mode));
            v.extend(memory_button_specs_for_mode(mode));
            v.extend(keypad_button_specs_for_mode(mode));
            v.extend(bit_op_button_specs());
            v.extend(hex_button_specs());
            v.extend(base_button_specs());
            v.extend(bit_row_specs());
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertical_flip_formula() {
        // (y=16, h=76, win=696) -> y=604
        let spec1 = ButtonSpec {
            title: "test1",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 12.0,
            x: 16.0,
            y: 16.0,
            width: 76.0,
            height: 76.0,
        };
        let r1 = rect_from_spec(&spec1, 696.0);
        assert_eq!(r1.y, 604.0, "ribaltamento (16, 76, 696) deve dare y=604");

        // (y=352, h=76, win=696) -> y=268
        let spec2 = ButtonSpec {
            title: "test2",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 12.0,
            x: 16.0,
            y: 352.0,
            width: 76.0,
            height: 76.0,
        };
        let r2 = rect_from_spec(&spec2, 696.0);
        assert_eq!(r2.y, 268.0, "ribaltamento (352, 76, 696) deve dare y=268");

        // (y=476, h=28, win=696) -> y=192: un tasto da 28 pt sulla riga x, finestra 696.
        // (Fase 9m2g: la riga dei tasti di memoria non e' piu' a 476, ma questo test verifica
        // solo la formula di ribaltamento: i numeri sono d'esempio, non presi dalla tavola.)
        let spec_mem = ButtonSpec {
            title: "MS",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 12.0,
            x: 184.0,
            y: 476.0,
            width: 40.0,
            height: 28.0,
        };
        let r_mem = rect_from_spec(&spec_mem, 696.0);
        assert_eq!(
            r_mem.y, 192.0,
            "ribaltamento (476, 28, 696) deve dare y=192"
        );

        // (y=524, h=28, win=744) -> y=192
        let spec3 = ButtonSpec {
            title: "test3",
            tooltip: "",
            shortcut: "",
            is_orange: false,
            font_size: 12.0,
            x: 16.0,
            y: 524.0,
            width: 40.0,
            height: 28.0,
        };
        let r3 = rect_from_spec(&spec3, 744.0);
        assert_eq!(r3.y, 192.0, "ribaltamento (524, 28, 744) deve dare y=192");
    }

    #[test]
    fn test_key_rects_count_and_match_catalog_for_all_views() {
        let views = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for &mode in &views {
            let rects = key_rects_for_view(mode);
            let expected_cat = rpn_layout::catalog_for_view(mode);
            assert_eq!(
                rects.len(),
                expected_cat.len(),
                "conteggio tasti per vista {:?} ({}) deve coincidere con catalogo ({})",
                mode,
                rects.len(),
                expected_cat.len()
            );

            let specs = button_specs_in_creation_order(mode);
            assert_eq!(rects.len(), specs.len());
            let win_h = mode.window_height();
            for (idx, (title, rect)) in rects.iter().enumerate() {
                let spec = &specs[idx];
                assert_eq!(
                    *title, spec.title,
                    "titolo mismatch all'indice {idx} in vista {:?}",
                    mode
                );
                let expected_rect = rect_from_spec(spec, win_h);
                assert_eq!(
                    *rect, expected_rect,
                    "rect mismatch all'indice {idx} per '{}' in vista {:?}",
                    spec.title, mode
                );
            }
        }
    }

    #[test]
    fn test_rects_within_bounds_no_overlap_and_clear_display_area() {
        let views = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for &mode in &views {
            let win_w = mode.window_width();
            let win_h = mode.window_height();
            let display_height = win_h - mode.display_base_y();
            assert_eq!(
                display_height, 180.0,
                "la fascia display deve occupare 180 px in vista {:?}",
                mode
            );

            let rects = key_rects_for_view(mode);
            assert!(!rects.is_empty(), "la vista {:?} non ha tasti", mode);

            // 1. Nessun rect esce dalla finestra
            // 2. Nessun tasto entra nella fascia display (rect.y >= display_height)
            for (title, r) in &rects {
                assert!(r.x >= 0.0, "tasto '{title}' esce a sinistra: x = {}", r.x);
                assert!(
                    r.x + r.width <= win_w + 1e-4,
                    "tasto '{title}' esce a destra: x+w = {}, win_w = {}",
                    r.x + r.width,
                    win_w
                );
                assert!(
                    r.y >= display_height - 1e-4,
                    "tasto '{title}' invade la fascia display: y = {}, display_h = {}",
                    r.y,
                    display_height
                );
                assert!(
                    r.y + r.height <= win_h + 1e-4,
                    "tasto '{title}' esce in basso: y+h = {}, win_h = {}",
                    r.y + r.height,
                    win_h
                );
                assert!(r.width > 0.0, "larghezza non positiva per '{title}'");
                assert!(r.height > 0.0, "altezza non positiva per '{title}'");
            }

            // 3. Nessun rect si sovrappone a un altro
            for i in 0..rects.len() {
                for j in (i + 1)..rects.len() {
                    let (name_a, a) = &rects[i];
                    let (name_b, b) = &rects[j];

                    let overlap_x = a.x < (b.x + b.width - 1e-4) && (a.x + a.width) > (b.x + 1e-4);
                    let overlap_y =
                        a.y < (b.y + b.height - 1e-4) && (a.y + a.height) > (b.y + 1e-4);

                    assert!(
                        !(overlap_x && overlap_y),
                        "sovrapposizione tra '{name_a}' ({:?}) e '{name_b}' ({:?}) in vista {:?}",
                        a,
                        b,
                        mode
                    );
                }
            }
        }
    }

    #[test]
    fn test_color_by_role_on_dumps_if_available() {
        use gtk4::prelude::*;
        use std::path::Path;

        let views = [
            (
                ViewMode::Standard,
                "target/dumps/after_standard.png",
                "target/dumps/baseline_standard.png",
            ),
            (
                ViewMode::Scientific,
                "target/dumps/after_scientific.png",
                "target/dumps/baseline_scientific.png",
            ),
            (
                ViewMode::Programmer,
                "target/dumps/after_programmer.png",
                "target/dumps/baseline_programmer.png",
            ),
        ];

        for (mode, after_path, baseline_path) in views {
            let candidates = [after_path, baseline_path];
            let mut found_path = None;
            for cand in candidates {
                if Path::new(cand).exists() {
                    found_path = Some(cand.to_string());
                    break;
                }
                let rel_cand = format!("../../{cand}");
                if Path::new(&rel_cand).exists() {
                    found_path = Some(rel_cand);
                    break;
                }
            }
            let path_str = match found_path {
                Some(p) => p,
                None => continue,
            };
            let path_to_test = Path::new(&path_str);

            let file = gtk4::gio::File::for_path(path_to_test);
            let texture = match gtk4::gdk::Texture::from_file(&file) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let width = texture.width() as usize;
            let height = texture.height() as usize;
            let stride = width * 4;
            let mut buffer = vec![0u8; stride * height];
            texture.download(&mut buffer, stride);

            let specs = button_specs_in_creation_order(mode);
            let mut passed = 0;
            let total = specs.len();

            for spec in &specs {
                let rect = rect_from_spec(spec, mode.window_height());
                let inset_x = if rect.width > 20.0 { 6.0 } else { 1.0 };
                let inset_y = if rect.height > 20.0 { 6.0 } else { 1.0 };
                let x_start = (rect.x + inset_x) as usize;
                let x_end = (rect.x + rect.width - inset_x) as usize;
                let y_start = (rect.y + inset_y) as usize;
                let y_end = (rect.y + rect.height - inset_y) as usize;

                let mut orange_count = 0;
                let mut yellow_count = 0;
                let mut neutral_count = 0;
                let mut pixel_count = 0;

                for y in y_start..y_end.min(height) {
                    for x in x_start..x_end.min(width) {
                        let idx = (y * width + x) * 4;
                        // GDK texture download scarica in formato BGRA (B8G8R8A8)
                        let b = buffer[idx];
                        let g = buffer[idx + 1];
                        let r = buffer[idx + 2];

                        pixel_count += 1;
                        if r > 180 && (80..=180).contains(&g) && b < 60 {
                            orange_count += 1;
                        } else if r > 180 && g > 180 && b < 60 {
                            yellow_count += 1;
                        } else if (r as i32 - g as i32).abs() < 40
                            && (g as i32 - b as i32).abs() < 40
                        {
                            neutral_count += 1;
                        }
                    }
                }

                let is_orange_expected =
                    spec.is_orange || (mode == ViewMode::Programmer && spec.title == "DEC");
                let matches_role = if is_orange_expected {
                    orange_count > yellow_count && orange_count > (pixel_count / 10)
                } else if spec.title == "2º" {
                    yellow_count > orange_count && yellow_count > (pixel_count / 10)
                } else {
                    neutral_count > orange_count && neutral_count > yellow_count
                };

                if matches_role {
                    passed += 1;
                } else {
                    eprintln!(
                        "Controllo colore fallito per '{}' in {:?}: orange={}, yellow={}, neutral={}, total={}",
                        spec.title, mode, orange_count, yellow_count, neutral_count, pixel_count
                    );
                }
            }

            eprintln!(
                "Controllo colore per ruolo in {:?} ({}): {}/{} passati",
                mode,
                path_to_test.display(),
                passed,
                total
            );
            assert_eq!(
                passed, total,
                "Non tutti i tasti corrispondono al ruolo cromatico in {:?}",
                mode
            );
        }
    }
}
