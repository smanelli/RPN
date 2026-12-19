//! Posizionamento geometrico dei tasti per la UI GTK ricavato dalla tavola condivisa.
//!
//! Questo modulo calcola la collocazione assoluta di ciascun tasto nel sistema di
//! coordinate GTK (origine in alto a sinistra), applicando il ribaltamento verticale
//! rispetto alle coordinate canoniche di `rpn-layout` (origine in basso a sinistra).
//! È un modulo puro: non dipende da GTK né da display server.

use rpn_core::AngleMode;
use rpn_layout::scale::Scale;
use rpn_layout::{
    ButtonSpec, ViewMode, angle_button_spec_for_mode, base_button_specs, bit_op_button_specs,
    bit_row_specs, capsule_button_specs, capsule_button_specs_for_mode, hex_button_specs,
    keypad_button_specs_for_mode, memory_button_specs_for_mode, scientific_button_specs,
    second_button_spec_for_mode, toggle_button_spec,
};

/// Larghezza base di riferimento del contenuto della finestra standard a scala 1x (Fase 10d).
///
/// E' la larghezza della finestra dalla tavola (`WINDOW_WIDTH_STANDARD`, 528): i tasti vanno
/// da x=16 a x=512 e il margine destro di 16 sta dentro i 528. Un 512 fisso qui faceva
/// sparire il margine destro appena la finestra veniva ridimensionata.
#[allow(dead_code)]
pub const BASE_CONTENT_WIDTH: f64 = rpn_layout::WINDOW_WIDTH_STANDARD;

/// Altezza base di riferimento del contenuto della finestra standard a scala 1x (Fase 10d).
#[allow(dead_code)]
pub const BASE_CONTENT_HEIGHT: f64 = 660.0;

/// Rettangolo con coordinate e dimensioni nel sistema GTK (origine in alto a sinistra).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Restituisce una copia del rettangolo con coordinate e dimensioni moltiplicate per `scale`.
    #[inline]
    #[must_use]
    pub fn scaled(self, scale: Scale) -> Self {
        Self {
            x: scale.apply(self.x),
            y: scale.apply(self.y),
            width: scale.apply(self.width),
            height: scale.apply(self.height),
        }
    }
}

/// Calcola il fattore di scala dell'interfaccia a partire dalle dimensioni del contenuto della finestra (Fase 10d).
///
/// L'aspetto dell'interfaccia è proporzionato rispetto alle dimensioni standard 528×660:
/// la scala risultante è `min(w / 528.0, h / 660.0)`, con clamping all'intervallo `[Scale::MIN, Scale::MAX]`.
#[allow(dead_code)]
#[must_use]
pub fn scale_for_content_size(w: f64, h: f64) -> Scale {
    if w <= 0.0 || h <= 0.0 {
        return Scale::ONE;
    }
    let factor = (w / BASE_CONTENT_WIDTH).min(h / BASE_CONTENT_HEIGHT);
    Scale::new(factor)
}

/// Calcola il fattore di scala considerando l'altezza base specifica della vista (Standard, Scientific, Programmer).
#[allow(dead_code)]
#[must_use]
pub fn scale_for_content_size_and_mode(mode: ViewMode, w: f64, h: f64) -> Scale {
    if w <= 0.0 || h <= 0.0 {
        return Scale::ONE;
    }
    let factor = (w / BASE_CONTENT_WIDTH).min(h / mode.window_height());
    Scale::new(factor)
}

/// Calcola le dimensioni complessive della finestra GTK sommando la cornice misurata (default richiesto − contenuto)
/// alle dimensioni richieste per il contenuto (Fase 0.9.2).
#[allow(dead_code)]
#[inline]
#[must_use]
pub fn window_size_with_chrome(
    content_w: i32,
    content_h: i32,
    chrome_w: i32,
    chrome_h: i32,
) -> (i32, i32) {
    (content_w + chrome_w, content_h + chrome_h)
}

/// Ricava le dimensioni del contenuto della finestra GTK sottraendo la cornice dalla surface (Fase 0.9.2).
#[allow(dead_code)]
#[inline]
#[must_use]
pub fn content_size_from_surface(
    surface_w: i32,
    surface_h: i32,
    chrome_w: i32,
    chrome_h: i32,
) -> (i32, i32) {
    (surface_w - chrome_w, surface_h - chrome_h)
}

/// Calcola le dimensioni minime della finestra GTK per la vista indicata, sommando la cornice alle
/// dimensioni minime ammesse (`Scale::MIN`, Fase 0.9.2).
#[allow(dead_code)]
#[must_use]
pub fn min_window_size_with_chrome(mode: ViewMode, chrome_w: i32, chrome_h: i32) -> (i32, i32) {
    let min_scale = Scale::new(Scale::MIN);
    let min_w = min_scale.apply(mode.window_width()) as i32;
    let min_h = min_scale.apply(mode.window_height()) as i32;
    (min_w + chrome_w, min_h + chrome_h)
}

/// Esito del ricalcolo della scala con l'aspetto bloccato (Fase 0.9.3).
///
/// `snap` e' vero quando la finestra non ha le proporzioni della vista: in quel caso
/// `target_w` x `target_h` e' la dimensione del contenuto da riassegnare alla finestra.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AspectResize {
    pub scale: Scale,
    pub target_w: i32,
    pub target_h: i32,
    pub snap: bool,
}

/// Dice se la dimensione del contenuto rispetta gia' la proporzione della vista (Fase 0.9.3).
///
/// Lo scarto ammesso e' di 1,5 px sul lato minore: copre gli arrotondamenti a pixel intero
/// senza far scattare correzioni per un pixel.
#[allow(dead_code)]
#[must_use]
pub fn is_proportional(mode: ViewMode, w: i32, h: i32) -> bool {
    if w <= 0 || h <= 0 {
        return true;
    }
    let base_w = BASE_CONTENT_WIDTH;
    let base_h = mode.window_height();
    let sw = w as f64 / base_w;
    let sh = h as f64 / base_h;
    (sw - sh).abs() <= 1.5 / base_w.min(base_h)
}

/// Calcola la scala e la dimensione proporzionale da dare alla finestra partendo dall'ultima
/// dimensione proporzionale (`baseline`) e dalla dimensione attuale `w` x `h` (Fase 0.9.3).
///
/// Il lato che si e' allontanato di piu' dalla proporzione (in frazione della propria base)
/// guida la scala; l'altro si adegua. La scala e' limitata a `[Scale::MIN, Scale::MAX]` e
/// `snap` e' vero quando la finestra va riportata a `target_w` x `target_h`.
#[allow(dead_code)]
#[must_use]
pub fn aspect_target_from_baseline(
    mode: ViewMode,
    baseline: (i32, i32),
    w: i32,
    h: i32,
) -> AspectResize {
    let base_w = BASE_CONTENT_WIDTH;
    let base_h = mode.window_height();
    if w <= 0 || h <= 0 {
        return AspectResize {
            scale: Scale::ONE,
            target_w: w.max(1),
            target_h: h.max(1),
            snap: false,
        };
    }
    let (bw, bh) = if baseline.0 > 0 && baseline.1 > 0 {
        baseline
    } else {
        (base_w as i32, base_h as i32)
    };
    let d_w = ((w - bw) as f64 / base_w).abs();
    let d_h = ((h - bh) as f64 / base_h).abs();
    let raw = if d_w >= d_h {
        w as f64 / base_w
    } else {
        h as f64 / base_h
    };
    let scale = Scale::new(raw);
    let target_w = (base_w * scale.factor()).round() as i32;
    let target_h = (base_h * scale.factor()).round() as i32;
    let snap = (target_w - w).abs() > 1 || (target_h - h).abs() > 1;
    AspectResize {
        scale,
        target_w,
        target_h,
        snap,
    }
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

/// Restituisce l'elenco completo dei tasti disegnati per la vista e la scala indicate,
/// nell'ordine canonico di creazione dei widget (Fase 10d).
#[must_use]
pub fn key_rects_for_view_scaled(mode: ViewMode, scale: Scale) -> Vec<(&'static str, Rect)> {
    let window_h = mode.window_height();
    let specs = button_specs_in_creation_order(mode);

    specs
        .into_iter()
        .map(|spec| (spec.title, rect_from_spec(&spec, window_h).scaled(scale)))
        .collect()
}

/// Restituisce l'elenco completo dei tasti disegnati per la vista indicata a scala 1x,
/// nell'ordine canonico di creazione dei widget:
/// 1. `toggle`
/// 2. `angle`
/// 3. `2º`
/// 4. 5 capsule
/// 5. tastierino numerico (`keypad_button_specs_for_mode`)
/// 6. se scientifica: 12 scientifici
/// 7. se programmatore: 9 operazioni sui bit, 6 esadecimali A-F, 4 basi, 64 bit.
#[allow(dead_code)]
#[must_use]
pub fn key_rects_for_view(mode: ViewMode) -> Vec<(&'static str, Rect)> {
    key_rects_for_view_scaled(mode, Scale::ONE)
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

    /// Fase 10d (correzione): la larghezza base e' quella della finestra dalla tavola (528), non
    /// 512, e il margine destro di 16 pt sopravvive alla scala.
    #[test]
    fn test_fase_10d_base_width_dalla_tavola_e_margine_destro() {
        assert_eq!(BASE_CONTENT_WIDTH, rpn_layout::WINDOW_WIDTH_STANDARD);
        assert_eq!(BASE_CONTENT_WIDTH, 528.0);
        assert_eq!(scale_for_content_size(528.0, 660.0), Scale::ONE);
        assert_eq!(scale_for_content_size(792.0, 990.0), Scale::new(1.5));
        for s in [Scale::ONE, Scale::new(1.5), Scale::new(0.75)] {
            let rightmost = key_rects_for_view_scaled(ViewMode::Standard, s)
                .iter()
                .map(|(_, r)| r.x + r.width)
                .fold(0.0_f64, f64::max);
            let win_w = s.apply(BASE_CONTENT_WIDTH);
            assert!(
                (win_w - rightmost - s.apply(16.0)).abs() < 1e-6,
                "a scala {:?}: finestra {win_w}, ultimo tasto a {rightmost}, margine {}",
                s.factor(),
                win_w - rightmost
            );
        }
    }

    /// Fase 10d: calcolo della scala da larghezza e altezza del contenuto della finestra.
    ///
    /// L'aspetto dell'interfaccia è proporzionato rispetto alle dimensioni base 528×660:
    /// `s = min(content_w / 528, content_h / 660)` con clamping tra 0.6 e 2.5.
    #[test]
    fn test_fase_10d_scale_for_content_size() {
        // 1. Dimensioni base 528x660 producono esattamente scala 1.0
        let s_1x = scale_for_content_size(528.0, 660.0);
        assert_eq!(s_1x, Scale::ONE);
        assert_eq!(s_1x.factor(), 1.0);

        // 2. Proporzioni 1.5x (792x990) producono scala 1.5
        let s_1_5x = scale_for_content_size(792.0, 990.0);
        assert_eq!(s_1_5x, Scale::new(1.5));
        assert_eq!(s_1_5x.factor(), 1.5);

        // 3. Aspetto rotto verticale (792x1200): la scala è vincolata dalla larghezza (min tra 1.5 e 1.818...)
        let s_rotto_h = scale_for_content_size(792.0, 1200.0);
        assert_eq!(s_rotto_h, Scale::new(1.5));
        assert_eq!(s_rotto_h.factor(), 1.5);

        // 4. Aspetto rotto orizzontale (1000x660): la scala è vincolata dall'altezza (min tra 1.953 e 1.0)
        let s_rotto_w = scale_for_content_size(1000.0, 660.0);
        assert_eq!(s_rotto_w, Scale::ONE);

        // 5. Clamping al limite inferiore Scale::MIN (0.6)
        let s_min = scale_for_content_size(100.0, 100.0);
        assert_eq!(s_min.factor(), Scale::MIN);

        // 6. Clamping al limite superiore Scale::MAX (2.5)
        let s_max = scale_for_content_size(5000.0, 5000.0);
        assert_eq!(s_max.factor(), Scale::MAX);

        // 7. Valori non positivi o degeneri ricadono su Scale::ONE (nessun crash né divisione per zero)
        assert_eq!(scale_for_content_size(0.0, 0.0), Scale::ONE);
        assert_eq!(scale_for_content_size(-500.0, 660.0), Scale::ONE);
        assert_eq!(scale_for_content_size(528.0, -660.0), Scale::ONE);
        assert_eq!(scale_for_content_size(f64::NAN, 660.0), Scale::ONE);

        // 8. Test con scale_for_content_size_and_mode per Scientifica (base_h = 780) e Programmatore (base_h = 840)
        let s_sci = scale_for_content_size_and_mode(ViewMode::Scientific, 528.0, 780.0);
        assert_eq!(s_sci, Scale::ONE);
        let s_sci_1_5 = scale_for_content_size_and_mode(ViewMode::Scientific, 792.0, 1170.0);
        assert_eq!(s_sci_1_5, Scale::new(1.5));

        let s_prog = scale_for_content_size_and_mode(ViewMode::Programmer, 528.0, 840.0);
        assert_eq!(s_prog, Scale::ONE);
        let s_prog_1_5 = scale_for_content_size_and_mode(ViewMode::Programmer, 792.0, 1260.0);
        assert_eq!(s_prog_1_5, Scale::new(1.5));
    }

    /// Fase 10d: a s = 1.0 (Scale::ONE), i rect calcolati con `key_rects_for_view_scaled`
    /// coincidono esattamente al 100% con quelli di `key_rects_for_view` (tavola 1x canonica).
    #[test]
    fn test_fase_10d_scale_1_0_coincide_con_tavola_1x() {
        let views = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for &mode in &views {
            let orig = key_rects_for_view(mode);
            let scaled = key_rects_for_view_scaled(mode, Scale::ONE);
            assert_eq!(
                orig.len(),
                scaled.len(),
                "conteggio tasti mismatch per {:?}",
                mode
            );

            for (idx, ((title_o, rect_o), (title_s, rect_s))) in
                orig.iter().zip(scaled.iter()).enumerate()
            {
                assert_eq!(
                    title_o, title_s,
                    "titolo mismatch all'indice {idx} per vista {:?}",
                    mode
                );
                assert_eq!(
                    rect_o, rect_s,
                    "rect mismatch all'indice {idx} per '{title_o}' in vista {:?}",
                    mode
                );
            }
        }
    }

    /// Fase 10d: a s = 1.5 e s = 0.75, i rect derivano rigorosamente dalla tavola scalata,
    /// nessuno invade la fascia display (y >= display_height), nessuno sborda dalla finestra
    /// e non vi è alcuna sovrapposizione tra tasti.
    #[test]
    fn test_fase_10d_scale_1_5_e_0_75_rect_e_nessuna_sovrapposizione() {
        let test_scales = [Scale::new(1.5), Scale::new(0.75)];
        let views = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for scale in test_scales {
            let s_factor = scale.factor();

            for &mode in &views {
                let win_w = scale.apply(mode.window_width());
                let win_h = scale.apply(mode.window_height());
                let display_h = scale.apply(mode.window_height() - mode.display_base_y());

                let orig_rects = key_rects_for_view(mode);
                let scaled_rects = key_rects_for_view_scaled(mode, scale);
                assert_eq!(orig_rects.len(), scaled_rects.len());

                // 1. Verifica proporzionalità esatta dei rect
                for ((title_o, r_o), (title_s, r_s)) in orig_rects.iter().zip(scaled_rects.iter()) {
                    assert_eq!(title_o, title_s);
                    assert!(
                        (r_s.x - r_o.x * s_factor).abs() < 1e-9,
                        "x mismatch per '{title_o}' in {:?}: {} vs {}",
                        mode,
                        r_s.x,
                        r_o.x * s_factor
                    );
                    assert!(
                        (r_s.y - r_o.y * s_factor).abs() < 1e-9,
                        "y mismatch per '{title_o}' in {:?}: {} vs {}",
                        mode,
                        r_s.y,
                        r_o.y * s_factor
                    );
                    assert!(
                        (r_s.width - r_o.width * s_factor).abs() < 1e-9,
                        "width mismatch per '{title_o}' in {:?}: {} vs {}",
                        mode,
                        r_s.width,
                        r_o.width * s_factor
                    );
                    assert!(
                        (r_s.height - r_o.height * s_factor).abs() < 1e-9,
                        "height mismatch per '{title_o}' in {:?}: {} vs {}",
                        mode,
                        r_s.height,
                        r_o.height * s_factor
                    );
                    assert_eq!(*r_s, r_o.scaled(scale));
                }

                // 2. Nessun tasto esce dalla finestra scalata o invade la fascia display
                for (title, r) in &scaled_rects {
                    assert!(
                        r.x >= 0.0,
                        "tasto '{title}' esce a sinistra a scala {s_factor}: x = {}",
                        r.x
                    );
                    assert!(
                        r.x + r.width <= win_w + 1e-4,
                        "tasto '{title}' esce a destra a scala {s_factor}: x+w = {}, win_w = {}",
                        r.x + r.width,
                        win_w
                    );
                    assert!(
                        r.y >= display_h - 1e-4,
                        "tasto '{title}' invade la fascia display a scala {s_factor}: y = {}, display_h = {}",
                        r.y,
                        display_h
                    );
                    assert!(
                        r.y + r.height <= win_h + 1e-4,
                        "tasto '{title}' esce in basso a scala {s_factor}: y+h = {}, win_h = {}",
                        r.y + r.height,
                        win_h
                    );
                }

                // 3. Nessuna sovrapposizione tra tasti
                for i in 0..scaled_rects.len() {
                    for j in (i + 1)..scaled_rects.len() {
                        let (name_a, a) = &scaled_rects[i];
                        let (name_b, b) = &scaled_rects[j];

                        let overlap_x =
                            a.x < (b.x + b.width - 1e-4) && (a.x + a.width) > (b.x + 1e-4);
                        let overlap_y =
                            a.y < (b.y + b.height - 1e-4) && (a.y + a.height) > (b.y + 1e-4);

                        assert!(
                            !(overlap_x && overlap_y),
                            "sovrapposizione a scala {s_factor} tra '{name_a}' ({:?}) e '{name_b}' ({:?}) in vista {:?}",
                            a,
                            b,
                            mode
                        );
                    }
                }
            }
        }
    }

    /// Fase 0.9.3: ridimensionamento con aspetto bloccato (come su macOS).
    ///
    /// A trascinamento fermo il lato che si e' allontanato di piu' dall'ultima dimensione
    /// proporzionale guida la scala; l'altro lato si adegua. Una finestra gia' in proporzione
    /// non si muove.
    #[test]
    fn test_fase_0_9_3_aspetto_bloccato() {
        let std_w = BASE_CONTENT_WIDTH;
        let std_h = ViewMode::Standard.window_height();
        assert_eq!(std_w, 528.0);
        assert_eq!(std_h, 660.0);
        let base = (528, 660);

        // 1. Proporzione esatta: nessuna correzione
        assert!(is_proportional(ViewMode::Standard, 528, 660));
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 528, 660);
        assert!(!r.snap);
        assert_eq!((r.target_w, r.target_h), (528, 660));
        assert!((r.scale.factor() - 1.0).abs() < 1e-9);

        // 2. Si allarga la larghezza (700): la larghezza guida, l'altezza si adegua a 875
        assert!(!is_proportional(ViewMode::Standard, 700, 660));
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 700, 660);
        assert!(
            r.snap,
            "700x660 non e' in proporzione: va corretto a 700x875"
        );
        assert!((r.scale.factor() - 700.0 / std_w).abs() < 1e-4);
        assert_eq!((r.target_w, r.target_h), (700, 875));

        // 3. Si allunga l'altezza (800): l'altezza guida, la larghezza si adegua a 640
        assert!(!is_proportional(ViewMode::Standard, 528, 800));
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 528, 800);
        assert!(r.snap, "528x800 non e' in proporzione");
        assert!((r.scale.factor() - 800.0 / std_h).abs() < 1e-4);
        assert_eq!((r.target_w, r.target_h), (640, 800));

        // 4. Si rimpicciolisce solo la larghezza (400): l'altezza scende con lei (500)
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 400, 660);
        assert!(r.snap);
        assert_eq!((r.target_w, r.target_h), (400, 500));

        // 5. La finestra gia' corretta (700x875) non si muove, con baseline aggiornata
        let base2 = (700, 875);
        let r = aspect_target_from_baseline(ViewMode::Standard, base2, 700, 875);
        assert!(!r.snap, "700x875 e' in proporzione");
        assert_eq!((r.target_w, r.target_h), (700, 875));

        // 6. Arrotondamento di 1 px accettato come proporzione
        assert!(is_proportional(ViewMode::Standard, 528, 661));
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 528, 661);
        assert!(
            !r.snap,
            "un pixel di scarto non deve far scattare la correzione"
        );

        // 7. Limiti: sotto Scale::MIN la finestra si ferma al minimo proporzionale
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 100, 660);
        assert_eq!(r.scale.factor(), Scale::MIN);
        assert_eq!(
            (r.target_w, r.target_h),
            (
                (std_w * Scale::MIN).round() as i32,
                (std_h * Scale::MIN).round() as i32
            )
        );
        assert!(r.snap);

        // 8. Sopra Scale::MAX la finestra si ferma al massimo proporzionale
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 3000, 3000);
        assert_eq!(r.scale.factor(), Scale::MAX);
        assert!(r.snap);

        // 9. Baseline non ancora nota (0,0): si usa la proporzione base della vista
        let r = aspect_target_from_baseline(ViewMode::Standard, (0, 0), 700, 660);
        assert!(r.snap);
        assert_eq!((r.target_w, r.target_h), (700, 875));

        // 10. Tutte le viste: il lato che si allontana di piu' guida e l'altro si adegua
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let bw = mode.window_width();
            let bh = mode.window_height();
            let r = aspect_target_from_baseline(
                mode,
                (bw as i32, bh as i32),
                (bw * 1.25) as i32,
                (bh * 0.8) as i32,
            );
            // 1.25 vs 0.8: vince la larghezza (scarto maggiore rispetto a 1.0)
            assert!(
                (r.scale.factor() - 1.25).abs() < 1e-3,
                "in vista {mode:?} deve vincere la larghezza, scala {}",
                r.scale.factor()
            );
            assert!((r.target_h as f64 - bh * r.scale.factor()).abs() < 1.0);
            assert!(r.snap);
        }

        // 10b. Tolleranza: 1 px su entrambi i lati e' proporzione, 2 px no
        assert!(is_proportional(ViewMode::Standard, 529, 660));
        assert!(is_proportional(ViewMode::Standard, 527, 660));
        assert!(is_proportional(ViewMode::Standard, 528, 661));
        assert!(is_proportional(ViewMode::Standard, 528, 659));
        assert!(!is_proportional(ViewMode::Standard, 530, 660));
        assert!(!is_proportional(ViewMode::Standard, 528, 662));
        // proporzione a un'altra scala (1.5x)
        assert!(is_proportional(ViewMode::Standard, 792, 990));
        assert!(!is_proportional(ViewMode::Standard, 792, 1000));

        // 10c. Se is_proportional e' vero il target non chiede correzioni; il target calcolato
        //      e' sempre ritenuto proporzionale (invariante fra le due funzioni)
        for (w, h) in [
            (528, 661),
            (700, 875),
            (400, 500),
            (317, 396),
            (1320, 1650),
            (640, 800),
        ] {
            let base = (528, 660);
            let r = aspect_target_from_baseline(ViewMode::Standard, base, w, h);
            assert!(
                is_proportional(ViewMode::Standard, r.target_w, r.target_h),
                "il target {w}x{h} -> {}x{} deve essere proporzionale",
                r.target_w,
                r.target_h
            );
            if is_proportional(ViewMode::Standard, w, h) {
                let r2 = aspect_target_from_baseline(ViewMode::Standard, (w, h), w, h);
                assert!(
                    !r2.snap,
                    "dimensione {w}x{h} gia' proporzionale non deve chiedere snap"
                );
            }
        }

        // 10d. Pareggio: allargare e allungare della stessa percentuale non corregge; un lato
        //      che cresce e l'altro che cala della stessa percentuale sceglie la larghezza
        let r = aspect_target_from_baseline(ViewMode::Standard, (528, 660), 580, 725);
        assert!(
            !r.snap,
            "580x725 e' proporzionale (stesso +9,8% su entrambi i lati)"
        );
        let r = aspect_target_from_baseline(ViewMode::Standard, (528, 660), 581, 594);
        assert!(
            r.snap,
            "581x594 non e' proporzionale: larghezza +10%, altezza -10%"
        );
        assert_eq!((r.target_w, r.target_h), (581, 726));

        // 10e. Altezza che guida per Scientifica (780) e Programmatore (840)
        let r = aspect_target_from_baseline(ViewMode::Scientific, (528, 780), 528, 900);
        assert!(r.snap);
        assert!((r.scale.factor() - 900.0 / 780.0).abs() < 1e-4);
        assert_eq!((r.target_w, r.target_h), (609, 900));
        let r = aspect_target_from_baseline(ViewMode::Programmer, (528, 840), 528, 1000);
        assert!(r.snap);
        assert!((r.scale.factor() - 1000.0 / 840.0).abs() < 1e-4);
        assert_eq!((r.target_w, r.target_h), (629, 1000));

        // 10f. Baseline parzialmente degenere: si usa la proporzione base della vista
        let r = aspect_target_from_baseline(ViewMode::Standard, (0, 660), 700, 660);
        assert!(r.snap);
        assert_eq!((r.target_w, r.target_h), (700, 875));
        // coordinate negative: nessuna correzione, nessun panico
        let r = aspect_target_from_baseline(ViewMode::Standard, base, -10, 660);
        assert!(!r.snap);
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 528, -5);
        assert!(!r.snap);

        // 10g. Al limite Scale::MAX il target e' esattamente la vista scalata a 2.5
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 3000, 3000);
        assert_eq!(
            (r.target_w, r.target_h),
            (
                (std_w * Scale::MAX).round() as i32,
                (std_h * Scale::MAX).round() as i32
            )
        );

        // 11. Dimensioni degeneri: nessun panico, nessuna correzione
        let r = aspect_target_from_baseline(ViewMode::Standard, base, 0, 660);
        assert!(!r.snap);
        assert!(is_proportional(ViewMode::Standard, 0, 660));
    }

    /// Fase 0.9.2: calcolo della dimensione della finestra GTK con la cornice (surface − contenuto).
    ///
    /// Verifica che:
    /// 1. Sommare la cornice al contenuto atteso produca la corretta dimensione della finestra;
    /// 2. Sottrarre la cornice dalla surface restituisca esattamente l'area del contenuto;
    /// 3. Il calcolo della scala sul solo contenuto produca Scale::ONE (528×660), mentre
    ///    il calcolo errato sulla surface (difetto 0.9.0) avrebbe gonfiato la scala innescando il loop;
    /// 4. Il calcolo funzioni coerentemente per tutte le viste e per tutte le scale.
    #[test]
    fn test_fase_0_9_2_cornice_e_dimensione_contenuto() {
        // Cornice tipica CSD (barra del titolo di 47 px, ombre laterali di 10 px per lato)
        let chrome_w = 20;
        let chrome_h = 67;

        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            for scale in [Scale::ONE, Scale::new(1.5), Scale::new(0.75)] {
                let content_w = scale.apply(mode.window_width()) as i32;
                let content_h = scale.apply(mode.window_height()) as i32;

                let (win_w, win_h) =
                    window_size_with_chrome(content_w, content_h, chrome_w, chrome_h);
                assert_eq!(win_w, content_w + chrome_w);
                assert_eq!(win_h, content_h + chrome_h);

                let (rec_w, rec_h) = content_size_from_surface(win_w, win_h, chrome_w, chrome_h);
                assert_eq!(rec_w, content_w);
                assert_eq!(rec_h, content_h);

                // La scala calcolata dal contenuto coincide con la scala impostata
                let s_content = scale_for_content_size_and_mode(mode, rec_w as f64, rec_h as f64);
                assert!(
                    (s_content.factor() - scale.factor()).abs() < 1e-4,
                    "In vista {mode:?} a scala {:?}: atteso {}, ottenuto {}",
                    scale.factor(),
                    scale.factor(),
                    s_content.factor()
                );

                // La scala calcolata sulla surface (con la cornice inclusa) sarebbe > scala (difetto 0.9.0)
                let s_surface = scale_for_content_size_and_mode(mode, win_w as f64, win_h as f64);
                assert!(
                    s_surface.factor() > scale.factor(),
                    "In vista {mode:?}: la surface ({win_w}x{win_h}) deve produrre scala maggiore del contenuto ({content_w}x{content_h})"
                );
            }
        }
    }

    /// Fase 0.9.2: le dimensioni minime richieste per la finestra GTK includono la cornice
    /// e garantiscono che il contenuto non scenda mai sotto Scale::MIN.
    #[test]
    fn test_fase_0_9_2_min_window_size_con_cornice() {
        let chrome_w = 16;
        let chrome_h = 47;
        let min_scale = Scale::new(Scale::MIN);

        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let (min_w, min_h) = min_window_size_with_chrome(mode, chrome_w, chrome_h);
            let expected_min_w = min_scale.apply(mode.window_width()) as i32 + chrome_w;
            let expected_min_h = min_scale.apply(mode.window_height()) as i32 + chrome_h;

            assert_eq!(min_w, expected_min_w);
            assert_eq!(min_h, expected_min_h);

            // Sottraendo la cornice, il contenuto minimo resta esattamente pari a Scale::MIN
            let (content_min_w, content_min_h) =
                content_size_from_surface(min_w, min_h, chrome_w, chrome_h);
            let s_min =
                scale_for_content_size_and_mode(mode, content_min_w as f64, content_min_h as f64);
            assert!(
                (s_min.factor() - Scale::MIN).abs() < 1e-4,
                "In vista {mode:?}: la scala minima deve essere {}, ottenuto {}",
                Scale::MIN,
                s_min.factor()
            );
        }
    }
}
