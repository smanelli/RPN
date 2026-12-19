//! Modello di scala geometrica per l'interfaccia di RPN.
//!
//! Questo modulo definisce il tipo [`Scale`], che incapsula un fattore di scala
//! per il ridimensionamento omotetico della calcolatrice senza alterare le proporzioni
//! della griglia (aspetto bloccato, nessun reflow).
//!
//! La tavola resta definita in punti **1x** (fissata dai test canonici), mentre
//! le UI e i layout derivano le dimensioni e le posizioni moltiplicando le
//! costanti e le specifiche 1x per questo fattore in un unico punto di accesso.

use std::fmt;

use crate::cycle::ViewMode;
use crate::spec::{ButtonSpec, buttons_for_view};

/// Fattore di scala per il ridimensionamento proporzionale dell'interfaccia.
///
/// L'intervallo valido è limitato tra [`Scale::MIN`] (0.6) e [`Scale::MAX`] (2.5):
/// - Sotto 0.6 le etichette e i font diventano illeggibili: i caratteri a 9 pt
///   scendono a 5.4 pt, e i tasti di altezza 28 pt diventano inferiori a 17 pt,
///   compromettendo sia la leggibilità visiva sia la precisione del tocco/clic del mouse.
/// - Sopra 2.5 la finestra (che a 1x misura fino a 528×840 pt nel programmatore)
///   raggiungerebbe 1320×2100 pt, sbordando dallo schermo anche di un comune display
///   per portatili (ad esempio 1440×900 pt).
/// - L'intervallo `[0.6, 2.5]` garantisce ampia comodità e flessibilità su qualsiasi
///   schermo, da monitor compatti a display ad altissima densità (HiDPI / 4K).
///
/// Valori non finiti (`NaN`, `+inf`, `-inf`) vengono automaticamente convertiti
/// nel fattore neutro di base [`Scale::ONE`] (1.0).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Scale(f64);

impl Scale {
    /// Scala neutra 1x (nessuna alterazione delle dimensioni della tavola).
    pub const ONE: Scale = Scale(1.0);

    /// Fattore di scala minimo consentito (0.6x): sotto questo valore le etichette diventano illeggibili.
    pub const MIN: f64 = 0.6;

    /// Fattore di scala massimo consentito (2.5x): sopra questo valore la finestra sborda da uno schermo portatile 1440×900.
    pub const MAX: f64 = 2.5;

    /// Crea un nuovo [`Scale`] con clamping automatico nell'intervallo `[MIN, MAX]`.
    ///
    /// Se il valore passato non è finito (`NaN` o infinito), restituisce [`Scale::ONE`].
    #[must_use]
    pub fn new(f: f64) -> Self {
        if !f.is_finite() {
            Self::ONE
        } else if f < Self::MIN {
            Self(Self::MIN)
        } else if f > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(f)
        }
    }

    /// Restituisce il valore numerico del fattore di scala come `f64`.
    #[inline]
    #[must_use]
    pub const fn factor(self) -> f64 {
        self.0
    }

    /// Applica il fattore di scala al valore specificato: `v * factor`.
    #[inline]
    #[must_use]
    pub const fn apply(self, v: f64) -> f64 {
        v * self.0
    }
}

impl Default for Scale {
    fn default() -> Self {
        Self::ONE
    }
}

impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2}x", self.0)
    }
}

/// Rettangolo geometrico bidimensionale con origine e dimensioni scalabili.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Crea un nuovo rettangolo dalle coordinate e dimensioni specificate.
    #[inline]
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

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

/// Geometria della finestra e del display derivata per una specifica vista e fattore di scala.
///
/// Ogni misura è calcolata rigorosamente moltiplicando la costante 1x corrispondente
/// per il fattore di scala, senza duplicazione di costanti cablate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaledGeometry {
    /// Larghezza complessiva della finestra scalata.
    pub window_width: f64,
    /// Altezza complessiva della finestra scalata.
    pub window_height: f64,
    /// Coordinata verticale Y della base del display scalata.
    pub display_base_y: f64,
    /// Altezza della fascia display scalata.
    pub display_height: f64,
    /// Il fattore di scala applicato.
    pub scale: Scale,
}

impl ScaledGeometry {
    /// Calcola la geometria per la vista e la scala specificate moltiplicando
    /// i valori della tavola 1x per `scale`.
    #[must_use]
    pub fn for_view(mode: ViewMode, scale: Scale) -> Self {
        let window_width = scale.apply(mode.window_width());
        let window_height = scale.apply(mode.window_height());
        let display_base_y = scale.apply(mode.display_base_y());
        let display_height = window_height - display_base_y;
        Self {
            window_width,
            window_height,
            display_base_y,
            display_height,
            scale,
        }
    }
}

/// Restituisce la larghezza della finestra per la vista specificata scalata di `scale`.
#[inline]
#[must_use]
pub fn window_width_for_view(mode: ViewMode, scale: Scale) -> f64 {
    scale.apply(mode.window_width())
}

/// Restituisce l'altezza della finestra per la vista specificata scalata di `scale`.
#[inline]
#[must_use]
pub fn window_height_for_view(mode: ViewMode, scale: Scale) -> f64 {
    scale.apply(mode.window_height())
}

/// Restituisce le dimensioni `(larghezza, altezza)` della finestra per la vista specificata scalate di `scale`.
#[inline]
#[must_use]
pub fn window_size_for_view(mode: ViewMode, scale: Scale) -> (f64, f64) {
    (
        window_width_for_view(mode, scale),
        window_height_for_view(mode, scale),
    )
}

/// Restituisce la coordinata Y della base del display per la vista specificata scalata di `scale`.
#[inline]
#[must_use]
pub fn display_base_y_for_view(mode: ViewMode, scale: Scale) -> f64 {
    scale.apply(mode.display_base_y())
}

/// Restituisce l'altezza della fascia del display per la vista specificata scalata di `scale`.
#[inline]
#[must_use]
pub fn display_height_for_view(mode: ViewMode, scale: Scale) -> f64 {
    scale.apply(mode.window_height() - mode.display_base_y())
}

/// Restituisce la lista di specifiche dei pulsanti per la vista e la scala specificate.
#[must_use]
pub fn buttons_for_view_scaled(mode: ViewMode, scale: Scale) -> Vec<ButtonSpec> {
    buttons_for_view(mode)
        .into_iter()
        .map(|b| b.scaled(scale))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::all_button_specs;

    /// Verifica i limiti, il clamping e il comportamento di fallback su NaN/infinito per `Scale`.
    #[test]
    fn test_scale_limits_clamping_and_non_finite_fallback() {
        assert_eq!(Scale::MIN, 0.6, "Scale::MIN deve essere 0.6");
        assert_eq!(Scale::MAX, 2.5, "Scale::MAX deve essere 2.5");
        assert_eq!(
            Scale::ONE.factor(),
            1.0,
            "Scale::ONE deve avere fattore 1.0"
        );
        assert_eq!(
            Scale::default(),
            Scale::ONE,
            "Default deve essere Scale::ONE"
        );

        // Valori esatti entro l'intervallo
        assert_eq!(Scale::new(1.0).factor(), 1.0);
        assert_eq!(Scale::new(0.6).factor(), 0.6);
        assert_eq!(Scale::new(0.75).factor(), 0.75);
        assert_eq!(Scale::new(1.5).factor(), 1.5);
        assert_eq!(Scale::new(2.0).factor(), 2.0);
        assert_eq!(Scale::new(2.5).factor(), 2.5);

        // Clamping inferiore al limite minimo (0.6)
        assert_eq!(Scale::new(0.1).factor(), 0.6);
        assert_eq!(Scale::new(0.0).factor(), 0.6);
        assert_eq!(Scale::new(-1.0).factor(), 0.6);
        assert_eq!(Scale::new(0.5999).factor(), 0.6);

        // Clamping superiore al limite massimo (2.5)
        assert_eq!(Scale::new(2.5001).factor(), 2.5);
        assert_eq!(Scale::new(2.6).factor(), 2.5);
        assert_eq!(Scale::new(9.0).factor(), 2.5);
        assert_eq!(Scale::new(100.0).factor(), 2.5);

        // Fallback sicuro su ONE per NaN e infiniti
        assert_eq!(Scale::new(f64::NAN), Scale::ONE);
        assert_eq!(Scale::new(f64::INFINITY), Scale::ONE);
        assert_eq!(Scale::new(f64::NEG_INFINITY), Scale::ONE);

        // Formattazione Display
        assert_eq!(format!("{}", Scale::ONE), "1.00x");
        assert_eq!(format!("{}", Scale::new(2.5)), "2.50x");
    }

    /// Verifica che `Scale::new(1.0)` (e `Scale::ONE`) riproduca esattamente la tavola 1x:
    /// nessun pulsante, coordinata, dimensione o altezza finestra/display subisce regressioni.
    #[test]
    fn test_scale_one_reproduces_table_and_windows_exactly() {
        let modes = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for mode in modes {
            let orig_buttons = buttons_for_view(mode);
            let scaled_buttons = buttons_for_view_scaled(mode, Scale::ONE);
            assert_eq!(
                orig_buttons.len(),
                scaled_buttons.len(),
                "conteggio tasti deve coincidere per {:?}",
                mode
            );

            for (idx, (orig, scaled)) in orig_buttons.iter().zip(scaled_buttons.iter()).enumerate()
            {
                assert_eq!(
                    orig.scaled(Scale::ONE),
                    *orig,
                    "tasto {idx} '{}' in {:?} scalato con Scale::ONE deve essere identico all'originale",
                    orig.title,
                    mode
                );
                assert_eq!(
                    orig.scale(Scale::ONE),
                    *orig,
                    "alias .scale deve produrre lo stesso risultato di .scaled"
                );
                assert_eq!(
                    scaled, orig,
                    "buttons_for_view_scaled con ONE deve riprodurre la tavola esatta per tasto {idx} '{}'",
                    orig.title
                );

                // Invarianza assoluta di tutti i campi
                assert_eq!(scaled.title, orig.title);
                assert_eq!(scaled.tooltip, orig.tooltip);
                assert_eq!(scaled.shortcut, orig.shortcut);
                assert_eq!(scaled.is_orange, orig.is_orange);
                assert_eq!(scaled.font_size, orig.font_size);
                assert_eq!(scaled.x, orig.x);
                assert_eq!(scaled.y, orig.y);
                assert_eq!(scaled.width, orig.width);
                assert_eq!(scaled.height, orig.height);
                assert_eq!(scaled.rect(), orig.rect());
                assert_eq!(orig.rect().scaled(Scale::ONE), orig.rect());
            }

            // Dimensioni della finestra e del display a 1x
            assert_eq!(
                mode.window_width_scaled(Scale::ONE),
                mode.window_width(),
                "larghezza finestra 1x mismatch per {:?}",
                mode
            );
            assert_eq!(
                mode.window_height_scaled(Scale::ONE),
                mode.window_height(),
                "altezza finestra 1x mismatch per {:?}",
                mode
            );
            assert_eq!(
                mode.window_size_scaled(Scale::ONE),
                (mode.window_width(), mode.window_height())
            );
            assert_eq!(
                mode.display_base_y_scaled(Scale::ONE),
                mode.display_base_y(),
                "base display 1x mismatch per {:?}",
                mode
            );
            assert_eq!(
                mode.display_height_scaled(Scale::ONE),
                mode.window_height() - mode.display_base_y(),
                "altezza display 1x mismatch per {:?}",
                mode
            );

            // ScaledGeometry
            let geom = ScaledGeometry::for_view(mode, Scale::ONE);
            assert_eq!(geom.window_width, mode.window_width());
            assert_eq!(geom.window_height, mode.window_height());
            assert_eq!(geom.display_base_y, mode.display_base_y());
            assert_eq!(
                geom.display_height,
                mode.window_height() - mode.display_base_y()
            );
            assert_eq!(geom.scale, Scale::ONE);

            // Funzioni standalone
            assert_eq!(window_width_for_view(mode, Scale::ONE), mode.window_width());
            assert_eq!(
                window_height_for_view(mode, Scale::ONE),
                mode.window_height()
            );
            assert_eq!(
                window_size_for_view(mode, Scale::ONE),
                (mode.window_width(), mode.window_height())
            );
            assert_eq!(
                display_base_y_for_view(mode, Scale::ONE),
                mode.display_base_y()
            );
            assert_eq!(
                display_height_for_view(mode, Scale::ONE),
                mode.window_height() - mode.display_base_y()
            );
        }

        // Verifica anche su all_button_specs()
        for spec in all_button_specs() {
            assert_eq!(
                spec.scaled(Scale::ONE),
                spec,
                "all_button_specs: tasto '{}' scalato con ONE deve essere identico",
                spec.title
            );
        }
    }

    /// Verifica il raddoppio esatto (s = 2.0) e la riduzione a tre quarti (s = 0.75):
    /// ogni x, y, w, h e font_size è esattamente moltiplicato per il fattore.
    #[test]
    fn test_scale_double_and_fractional_exact_multiplication() {
        let modes = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        // Caso s = 2.0
        let scale_2x = Scale::new(2.0);
        for mode in modes {
            let orig_buttons = buttons_for_view(mode);
            let scaled_buttons = buttons_for_view_scaled(mode, scale_2x);

            for (orig, scaled) in orig_buttons.iter().zip(scaled_buttons.iter()) {
                assert_eq!(
                    scaled.x,
                    orig.x * 2.0,
                    "x a 2x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.y,
                    orig.y * 2.0,
                    "y a 2x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.width,
                    orig.width * 2.0,
                    "width a 2x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.height,
                    orig.height * 2.0,
                    "height a 2x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.font_size,
                    orig.font_size * 2.0,
                    "font_size a 2x per '{}' in {:?}",
                    orig.title,
                    mode
                );

                // Testo e metadati non toccati
                assert_eq!(scaled.title, orig.title);
                assert_eq!(scaled.tooltip, orig.tooltip);
                assert_eq!(scaled.shortcut, orig.shortcut);
                assert_eq!(scaled.is_orange, orig.is_orange);

                // Rettangolo scalato
                assert_eq!(scaled.rect(), orig.rect().scaled(scale_2x));
            }

            assert_eq!(
                mode.window_width_scaled(scale_2x),
                mode.window_width() * 2.0
            );
            assert_eq!(
                mode.window_height_scaled(scale_2x),
                mode.window_height() * 2.0
            );
            assert_eq!(
                mode.display_base_y_scaled(scale_2x),
                mode.display_base_y() * 2.0
            );
            assert_eq!(
                mode.display_height_scaled(scale_2x),
                (mode.window_height() - mode.display_base_y()) * 2.0
            );
        }

        // Caso s = 0.75
        let scale_075x = Scale::new(0.75);
        for mode in modes {
            let orig_buttons = buttons_for_view(mode);
            let scaled_buttons = buttons_for_view_scaled(mode, scale_075x);

            for (orig, scaled) in orig_buttons.iter().zip(scaled_buttons.iter()) {
                assert_eq!(
                    scaled.x,
                    orig.x * 0.75,
                    "x a 0.75x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.y,
                    orig.y * 0.75,
                    "y a 0.75x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.width,
                    orig.width * 0.75,
                    "width a 0.75x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.height,
                    orig.height * 0.75,
                    "height a 0.75x per '{}' in {:?}",
                    orig.title,
                    mode
                );
                assert_eq!(
                    scaled.font_size,
                    orig.font_size * 0.75,
                    "font_size a 0.75x per '{}' in {:?}",
                    orig.title,
                    mode
                );

                assert_eq!(scaled.title, orig.title);
                assert_eq!(scaled.tooltip, orig.tooltip);
                assert_eq!(scaled.shortcut, orig.shortcut);
                assert_eq!(scaled.is_orange, orig.is_orange);
            }

            assert_eq!(
                mode.window_width_scaled(scale_075x),
                mode.window_width() * 0.75
            );
            assert_eq!(
                mode.window_height_scaled(scale_075x),
                mode.window_height() * 0.75
            );
            assert_eq!(
                mode.display_base_y_scaled(scale_075x),
                mode.display_base_y() * 0.75
            );
        }
    }

    /// Verifica l'invariante di non-sovrapposizione e contenimento per molteplici fattori di scala:
    /// per qualsiasi s valido (0.6, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5), tutti i tasti rimangono
    /// dentro la finestra scalata, sotto la base del display scalata, e non si sovrappongono.
    #[test]
    fn test_no_overlaps_and_within_bounds_all_views_scaled() {
        let test_scales = [
            Scale::new(0.6),
            Scale::new(0.75),
            Scale::new(1.0),
            Scale::new(1.25),
            Scale::new(1.5),
            Scale::new(2.0),
            Scale::new(2.5),
        ];

        let modes = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for scale in test_scales {
            for mode in modes {
                let win_w = mode.window_width_scaled(scale);
                let disp_y = mode.display_base_y_scaled(scale);
                let buttons = buttons_for_view_scaled(mode, scale);

                // 1. Ogni tasto dentro i confini della finestra e sotto il display
                for btn in &buttons {
                    assert!(
                        btn.x >= 0.0 && btn.x + btn.width <= win_w + 1e-9,
                        "Tasto '{}' in {:?} a scala {} esce dalla finestra: x={}, w={}, win_w={}",
                        btn.title,
                        mode,
                        scale,
                        btn.x,
                        btn.width,
                        win_w
                    );
                    assert!(
                        btn.y >= 0.0 && btn.y + btn.height <= disp_y + 1e-9,
                        "Tasto '{}' in {:?} a scala {} invade il display: y={}, h={}, disp_y={}",
                        btn.title,
                        mode,
                        scale,
                        btn.y,
                        btn.height,
                        disp_y
                    );
                }

                // 2. Nessuna sovrapposizione tra coppie distinte di tasti
                for i in 0..buttons.len() {
                    for j in (i + 1)..buttons.len() {
                        let b1 = &buttons[i];
                        let b2 = &buttons[j];
                        let disjoint = b1.x + b1.width <= b2.x + 1e-9
                            || b2.x + b2.width <= b1.x + 1e-9
                            || b1.y + b1.height <= b2.y + 1e-9
                            || b2.y + b2.height <= b1.y + 1e-9;
                        assert!(
                            disjoint,
                            "Sovrapposizione a scala {} in {:?} tra '{}' ({}, {}, {}, {}) e '{}' ({}, {}, {}, {})",
                            scale,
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
    }

    /// Verifica che le dimensioni del font scalino esattamente nella stessa proporzione
    /// delle coordinate e dimensioni geometriche.
    #[test]
    fn test_fonts_scale_in_exact_proportion_with_positions() {
        let factors = [0.6, 0.75, 1.2, 1.5, 1.8, 2.2, 2.5];
        let modes = [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ];

        for f in factors {
            let scale = Scale::new(f);
            let s = scale.factor();

            for mode in modes {
                let orig_buttons = buttons_for_view(mode);
                let scaled_buttons = buttons_for_view_scaled(mode, scale);

                for (orig, scaled) in orig_buttons.iter().zip(scaled_buttons.iter()) {
                    // Il rapporto del font deve coincidere esattamente con il fattore di scala
                    let font_ratio = scaled.font_size / orig.font_size;
                    assert!(
                        (font_ratio - s).abs() < 1e-12,
                        "Rapporto font {:.6} != scala {:.6} per '{}' in {:?}",
                        font_ratio,
                        s,
                        orig.title,
                        mode
                    );

                    // Il rapporto del font deve coincidere con il rapporto delle dimensioni
                    let width_ratio = scaled.width / orig.width;
                    let height_ratio = scaled.height / orig.height;
                    assert!(
                        (font_ratio - width_ratio).abs() < 1e-12,
                        "Rapporto font {:.6} != rapporto larghezza {:.6} per '{}'",
                        font_ratio,
                        width_ratio,
                        orig.title
                    );
                    assert!(
                        (font_ratio - height_ratio).abs() < 1e-12,
                        "Rapporto font {:.6} != rapporto altezza {:.6} per '{}'",
                        font_ratio,
                        height_ratio,
                        orig.title
                    );

                    // Se x > 0, anche il rapporto di x coincide
                    if orig.x > 0.0 {
                        let x_ratio = scaled.x / orig.x;
                        assert!(
                            (font_ratio - x_ratio).abs() < 1e-12,
                            "Rapporto font {:.6} != rapporto x {:.6} per '{}'",
                            font_ratio,
                            x_ratio,
                            orig.title
                        );
                    }
                }
            }
        }
    }

    /// Verifica che testi, tooltip e scorciatoie non siano modificati dalla scala.
    #[test]
    fn test_text_and_code_attributes_remain_untouched_by_scaling() {
        for scale in [Scale::new(0.6), Scale::new(1.5), Scale::new(2.5)] {
            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let orig = buttons_for_view(mode);
                let scaled = buttons_for_view_scaled(mode, scale);

                for (o, s) in orig.iter().zip(scaled.iter()) {
                    assert_eq!(s.title, o.title, "title non deve cambiare");
                    assert_eq!(s.tooltip, o.tooltip, "tooltip non deve cambiare");
                    assert_eq!(s.shortcut, o.shortcut, "shortcut non deve cambiare");
                    assert_eq!(s.is_orange, o.is_orange, "is_orange non deve cambiare");
                }
            }
        }
    }
}
