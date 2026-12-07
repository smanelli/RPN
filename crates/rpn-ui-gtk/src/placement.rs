//! Posizionamento geometrico dei tasti per la UI GTK ricavato dalla tavola condivisa.
//!
//! Questo modulo calcola la collocazione assoluta di ciascun tasto nel sistema di
//! coordinate GTK (origine in alto a sinistra), applicando il ribaltamento verticale
//! rispetto alle coordinate canoniche di `rpn-layout` (origine in basso a sinistra).
//! È un modulo puro: non dipende da GTK né da display server.

use rpn_core::AngleMode;
use rpn_layout::{
    ButtonSpec, ViewMode, angle_button_spec_for_mode, base_button_specs, bit_op_button_specs,
    bit_row_specs, capsule_button_specs, hex_button_specs, keypad_button_specs_for_mode,
    scientific_button_specs, second_button_spec_for_mode, toggle_button_spec,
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
            let mut v = Vec::with_capacity(33);
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v.push(second_button_spec_for_mode(mode));
            v.extend(capsule_button_specs(false));
            v.extend(keypad_button_specs_for_mode(mode));
            v
        }
        ViewMode::Scientific => {
            let mut v = Vec::with_capacity(45);
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v.push(second_button_spec_for_mode(mode));
            v.extend(capsule_button_specs(true));
            v.extend(keypad_button_specs_for_mode(mode));
            v.extend(scientific_button_specs());
            v
        }
        ViewMode::Programmer => {
            let mut v = Vec::with_capacity(111);
            v.push(toggle_button_spec(mode));
            v.push(angle_button_spec_for_mode(mode, AngleMode::Deg));
            v.push(second_button_spec_for_mode(mode));
            v.extend(capsule_button_specs(true));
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
        // (y=16, h=76, win=660) -> y=568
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
        let r1 = rect_from_spec(&spec1, 660.0);
        assert_eq!(r1.y, 568.0, "ribaltamento (16, 76, 660) deve dare y=568");

        // (y=352, h=76, win=660) -> y=232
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
        let r2 = rect_from_spec(&spec2, 660.0);
        assert_eq!(r2.y, 232.0, "ribaltamento (352, 76, 660) deve dare y=232");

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
}
