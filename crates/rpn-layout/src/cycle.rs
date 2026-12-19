//! Ciclo delle viste e ciclo delle unità angolari.

use rpn_core::{AngleMode, Base};

use crate::geometry::{
    CAPSULE_Y_PROGRAMMER, CAPSULE_Y_SCIENTIFIC, CAPSULE_Y_STANDARD, DISPLAY_BASE_Y_PROGRAMMER,
    DISPLAY_BASE_Y_SCIENTIFIC, DISPLAY_BASE_Y_STANDARD, MEMORY_BUTTON_Y_PROGRAMMER,
    MEMORY_BUTTON_Y_SCIENTIFIC, MEMORY_BUTTON_Y_STANDARD, WINDOW_HEIGHT_PROGRAMMER,
    WINDOW_HEIGHT_SCIENTIFIC, WINDOW_HEIGHT_STANDARD, WINDOW_WIDTH_PROGRAMMER,
    WINDOW_WIDTH_SCIENTIFIC, WINDOW_WIDTH_STANDARD,
};
use crate::scale::Scale;

/// Modalità di visualizzazione dell'interfaccia ciclica: Standard → Scientific → Programmer → Standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum ViewMode {
    #[default]
    Standard,
    Scientific,
    Programmer,
}

impl ViewMode {
    /// Commuta ciclicamente tra le tre viste: Standard → Scientific → Programmer → Standard.
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::Standard => Self::Scientific,
            Self::Scientific => Self::Programmer,
            Self::Programmer => Self::Standard,
        }
    }

    /// Alias per `cycle` per retrocompatibilità.
    #[must_use]
    pub const fn toggle(self) -> Self {
        self.cycle()
    }

    /// Etichetta concisa della vista corrente visualizzata sul commutatore («Std», «Sci», «Prog»).
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "Std",
            Self::Scientific => "Sci",
            Self::Programmer => "Prog",
        }
    }

    /// Identificativo stringa canonico per salvataggio preferenze o CLI ("standard", "scientific", "programmer").
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Scientific => "scientific",
            Self::Programmer => "programmer",
        }
    }

    /// Esegue il parsing tollerante da stringa (case-insensitive, accetta abbreviazioni come "sci" o "prog").
    #[must_use]
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "scientific" | "sci" => Self::Scientific,
            "programmer" | "prog" => Self::Programmer,
            _ => Self::Standard,
        }
    }

    /// Indica se la vista corrente è la modalità scientifica.
    #[must_use]
    pub const fn is_scientific(self) -> bool {
        matches!(self, Self::Scientific)
    }

    /// Indica se la vista corrente è la modalità programmatore.
    #[must_use]
    pub const fn is_programmer(self) -> bool {
        matches!(self, Self::Programmer)
    }

    /// Larghezza della finestra di sistema per la modalità corrente.
    #[must_use]
    pub const fn window_width(self) -> f64 {
        match self {
            Self::Standard => WINDOW_WIDTH_STANDARD,
            Self::Scientific => WINDOW_WIDTH_SCIENTIFIC,
            Self::Programmer => WINDOW_WIDTH_PROGRAMMER,
        }
    }

    /// Altezza della finestra di sistema per la modalità corrente.
    #[must_use]
    pub const fn window_height(self) -> f64 {
        match self {
            Self::Standard => WINDOW_HEIGHT_STANDARD,
            Self::Scientific => WINDOW_HEIGHT_SCIENTIFIC,
            Self::Programmer => WINDOW_HEIGHT_PROGRAMMER,
        }
    }

    /// Coordinata verticale Y della riga delle capsule per la modalità corrente.
    #[must_use]
    pub const fn capsule_y(self) -> f64 {
        match self {
            Self::Standard => CAPSULE_Y_STANDARD,
            // La scientifica e' salita a 532 con la fascia da 42 punti; il programmatore
            // no, e i suoi tasti non si sono mossi.
            Self::Scientific => CAPSULE_Y_SCIENTIFIC,
            Self::Programmer => CAPSULE_Y_PROGRAMMER,
        }
    }

    /// Coordinata verticale Y della riga dei tasti di memoria (MS, MR, M+, M−) per la modalità corrente.
    #[must_use]
    pub const fn memory_y(self) -> f64 {
        match self {
            Self::Standard => MEMORY_BUTTON_Y_STANDARD,
            Self::Scientific => MEMORY_BUTTON_Y_SCIENTIFIC,
            Self::Programmer => MEMORY_BUTTON_Y_PROGRAMMER,
        }
    }

    /// Coordinata verticale Y della riga dei tasti di memoria (alias per coerenza con capsule_y).
    #[must_use]
    pub const fn memory_button_y(self) -> f64 {
        self.memory_y()
    }

    /// Coordinata verticale Y di base del display per la modalità corrente.
    #[must_use]
    pub const fn display_base_y(self) -> f64 {
        match self {
            Self::Standard => DISPLAY_BASE_Y_STANDARD,
            Self::Scientific => DISPLAY_BASE_Y_SCIENTIFIC,
            Self::Programmer => DISPLAY_BASE_Y_PROGRAMMER,
        }
    }

    /// Coordinate Y delle 4 righe del display (X, Y, Z, T) dal basso verso l'alto.
    #[must_use]
    pub const fn display_rows(self) -> [f64; 4] {
        let base = self.display_base_y();
        [base, base + 31.0, base + 62.0, base + 93.0]
    }

    /// Larghezza della finestra per la modalità corrente scalata per `scale`.
    #[must_use]
    pub fn window_width_scaled(self, scale: Scale) -> f64 {
        scale.apply(self.window_width())
    }

    /// Altezza della finestra per la modalità corrente scalata per `scale`.
    #[must_use]
    pub fn window_height_scaled(self, scale: Scale) -> f64 {
        scale.apply(self.window_height())
    }

    /// Dimensioni `(larghezza, altezza)` della finestra per la modalità corrente scalate per `scale`.
    #[must_use]
    pub fn window_size_scaled(self, scale: Scale) -> (f64, f64) {
        (
            self.window_width_scaled(scale),
            self.window_height_scaled(scale),
        )
    }

    /// Coordinata verticale Y di base del display per la modalità corrente scalata per `scale`.
    #[must_use]
    pub fn display_base_y_scaled(self, scale: Scale) -> f64 {
        scale.apply(self.display_base_y())
    }

    /// Altezza della fascia del display per la modalità corrente scalata per `scale`.
    #[must_use]
    pub fn display_height_scaled(self, scale: Scale) -> f64 {
        scale.apply(self.window_height() - self.display_base_y())
    }
}

/// Calcola la modalità angolare successiva secondo il ciclo standard: Deg → Rad → Grad → Deg.
#[must_use]
pub const fn next_angle_mode(mode: AngleMode) -> AngleMode {
    match mode {
        AngleMode::Deg => AngleMode::Rad,
        AngleMode::Rad => AngleMode::Grad,
        AngleMode::Grad => AngleMode::Deg,
    }
}

/// Etichetta visualizzata sul tasto angolare («Deg», «Rad», «Grad»).
#[must_use]
pub const fn angle_mode_label(mode: AngleMode) -> &'static str {
    match mode {
        AngleMode::Deg => "Deg",
        AngleMode::Rad => "Rad",
        AngleMode::Grad => "Grad",
    }
}

/// Identificativo stringa canonico per salvataggio preferenze ("deg", "rad", "grad").
#[must_use]
pub const fn angle_mode_as_str(mode: AngleMode) -> &'static str {
    match mode {
        AngleMode::Deg => "deg",
        AngleMode::Rad => "rad",
        AngleMode::Grad => "grad",
    }
}

/// Parsing tollerante da stringa dell'unità angolare.
#[must_use]
pub fn angle_mode_from_str_lossy(s: &str) -> AngleMode {
    match s.trim().to_ascii_lowercase().as_str() {
        "rad" | "radianti" => AngleMode::Rad,
        "grad" | "gradi centesimali" | "grd" => AngleMode::Grad,
        _ => AngleMode::Deg,
    }
}

/// Identificativo stringa canonico per la base della vista programmatore ("hex", "dec", "oct", "bin").
#[must_use]
pub const fn base_as_str(base: Base) -> &'static str {
    match base {
        Base::Hex => "hex",
        Base::Dec => "dec",
        Base::Oct => "oct",
        Base::Bin => "bin",
    }
}

/// Parsing tollerante da stringa della base della vista programmatore.
#[must_use]
pub fn base_from_str_lossy(s: &str) -> Base {
    match s.trim().to_ascii_lowercase().as_str() {
        "hex" | "16" => Base::Hex,
        "oct" | "8" => Base::Oct,
        "bin" | "2" => Base::Bin,
        _ => Base::Dec,
    }
}
