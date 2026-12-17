//! Token di design, tavolozza e misure condivise per l'aspetto delle UI RPN.
//!
//! Questo modulo contiene esclusivamente dati e formule matematiche: nessun codice
//! di interfaccia, nessun toolkit grafico (niente AppKit, niente GTK, niente Win32 GDI).
//! Ciascuna UI converte questi token nei tipi nativi della piattaforma (NSColor, CSS, COLORREF).

use std::fmt;

/// Colore nello spazio sRGB con canali a 8 bit (0..255).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Crea un nuovo colore `Rgb` dalle tre componenti a 8 bit.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Converte in stringa esadecimale CSS standard (es. `"#1e1e1e"`).
    #[must_use]
    pub fn as_hex(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Converte in tuple sRGB normalizzata `[0.0, 1.0]` (ad es. per macOS AppKit / CoreGraphics).
    #[must_use]
    pub const fn to_srgb_f64(&self) -> (f64, f64, f64) {
        (
            self.r as f64 / 255.0,
            self.g as f64 / 255.0,
            self.b as f64 / 255.0,
        )
    }

    /// Converte nel formato COLORREF Win32 GDI a 32 bit `0x00BBGGRR`.
    #[must_use]
    pub const fn to_bgr_u32(&self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }

    /// Associa un'opacità alfa `[0.0, 1.0]` per formare un colore `Rgba`.
    #[must_use]
    pub const fn with_alpha(&self, a: f32) -> Rgba {
        Rgba {
            r: self.r,
            g: self.g,
            b: self.b,
            a,
        }
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// Colore nello spazio sRGB con canale alfa a virgola mobile `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Rgba {
    /// Crea un nuovo colore `Rgba`.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Estrae la componente cromatica `Rgb` opaca.
    #[must_use]
    pub const fn rgb(&self) -> Rgb {
        Rgb {
            r: self.r,
            g: self.g,
            b: self.b,
        }
    }

    /// Converte in stringa CSS `rgba(r, g, b, a)`.
    #[must_use]
    pub fn as_rgba_css(&self) -> String {
        format!("rgba({}, {}, {}, {:.2})", self.r, self.g, self.b, self.a)
    }

    /// Converte in tuple normalizzata `(r, g, b, a)` con valori `[0.0, 1.0]`.
    #[must_use]
    pub const fn to_srgb_f64(&self) -> (f64, f64, f64, f64) {
        (
            self.r as f64 / 255.0,
            self.g as f64 / 255.0,
            self.b as f64 / 255.0,
            self.a as f64,
        )
    }
}

impl fmt::Display for Rgba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rgba({}, {}, {}, {:.2})", self.r, self.g, self.b, self.a)
    }
}

/// Modalità di aspetto visivo (chiaro o scuro).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeAppearance {
    Light,
    Dark,
}

/// Ruoli visuali distinti per i tasti e i controlli della calcolatrice.
///
/// Derivati da ciò che le UI colorano e conformano diversamente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyRole {
    /// Cifre numeriche e separatori decimali (0..9, ,, +/-, A..F esadecimali).
    Digit,
    /// Operatori aritmetici principali arancioni (+, −, ×, ÷, enter).
    Operator,
    /// Tasto modificatore seconda funzione (2º) con colore giallo e inversione attivo.
    Second,
    /// Capsule per la manipolazione dello stack (x⇄y, LSTx, drop, STO, RCL).
    Capsule,
    /// Tasti di cancellazione e azzeramento (C, ⌫ / CLX).
    Clear,
    /// Funzioni scientifiche a due livelli (sin, cos, ln, exp, x², potenze) e funzioni ausiliarie (MOD, nPr, nCr, EE, Δ%).
    Scientific,
    /// Selettori di base numerica per il programmatore (HEX, DEC, OCT, BIN).
    ProgrammerBase,
    /// Pulsanti individuali a 64 bit per il programmatore (bit 0..63).
    ProgrammerBit,
    /// Commutatore vista corrente (Std, Sci, Prog).
    Toggle,
    /// Selettore unità angolare (Deg, Rad, Grad).
    Angle,
    /// Pulsante menu a comparsa / preferenze.
    Menu,
}

/// Stato visuale interattivo di un tasto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KeyVisualState {
    /// Stato ordinario a riposo.
    #[default]
    Rest,
    /// Stato attivo / armato / selezionato (es. 2º armato, base selezionata, bit impostato a 1).
    Active,
}

/// Specifiche stilistiche complete di un tasto per una determinata apparenza e stato.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyStyle {
    /// Colore del testo dell'etichetta principale.
    pub text: Rgb,
    /// Colore di sfondo a riposo.
    pub background: Rgb,
    /// Colore di sfondo allo stato hover.
    pub hover_background: Rgb,
    /// Colore di sfondo allo stato premuto/attivo.
    pub pressed_background: Rgb,
    /// Eventuale colore del bordo.
    pub border: Option<Rgb>,
    /// Spessore del bordo in punti/pixel.
    pub border_width: f32,
    /// Colore del testo per l'etichetta secondaria (funzione di 2º livello).
    pub secondary_text: Option<Rgb>,
    /// Opacità del testo secondario (0.0..1.0).
    pub secondary_text_alpha: f32,
}

/// Colori dell'area display e della finestra per una determinata apparenza.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayColors {
    /// Sfondo della finestra e del contenitore principale.
    pub window_background: Rgb,
    /// Testo del registro primario X.
    pub text_x: Rgb,
    /// Testo dei registri secondari (T, Z, Y), prefissi, contatore stack e formato.
    pub text_secondary: Rgb,
    /// Linea separatrice tra i registri dello stack.
    pub separator: Rgb,
    /// Testo del messaggio d'errore nella fascia.
    pub error_text: Rgb,
}

// =============================================================================
// COSTANTI CONDIVISE DELLA TAVOLOZZA (VALORI ESATTI STORICI)
// =============================================================================

// Colori di base
pub const COLOR_WHITE: Rgb = Rgb::new(0xff, 0xff, 0xff); // #ffffff
pub const COLOR_BLACK: Rgb = Rgb::new(0x00, 0x00, 0x00); // #000000

// Operatori arancioni (÷ × − + enter, e basi/bit attivi)
pub const ORANGE_OPERATOR_BG: Rgb = Rgb::new(0xff, 0x9f, 0x0a); // #ff9f0a
pub const ORANGE_OPERATOR_HOVER: Rgb = Rgb::new(0xff, 0xb3, 0x40); // #ffb340
pub const ORANGE_OPERATOR_ACTIVE: Rgb = Rgb::new(0xc7, 0x77, 0x00); // #c77700
pub const ORANGE_OPERATOR_TEXT: Rgb = COLOR_WHITE;

// Tasto 2º (Second Function)
pub const SECOND_BUTTON_REST_BG: Rgb = Rgb::new(0xff, 0xcc, 0x00); // #ffcc00
pub const SECOND_BUTTON_REST_HOVER: Rgb = Rgb::new(0xff, 0xd6, 0x33); // #ffd633
pub const SECOND_BUTTON_REST_PRESSED: Rgb = Rgb::new(0xe6, 0xb8, 0x00); // #e6b800
pub const SECOND_BUTTON_REST_TEXT: Rgb = Rgb::new(0x1e, 0x1e, 0x1e); // #1e1e1e (DARK_SECOND_RED 0.1176)

pub const SECOND_BUTTON_ACTIVE_TEXT: Rgb = Rgb::new(0xff, 0xcc, 0x00); // #ffcc00
pub const SECOND_BUTTON_ACTIVE_BORDER: Rgb = Rgb::new(0xff, 0xcc, 0x00); // #ffcc00
pub const SECOND_BUTTON_DARK_ACTIVE_BG: Rgb = Rgb::new(0x1e, 0x1e, 0x1e); // #1e1e1e
pub const SECOND_BUTTON_LIGHT_ACTIVE_BG: Rgb = Rgb::new(0x42, 0x42, 0x42); // #424242 (LIGHT_SECOND_ACTIVE_RED 0.2588)

// Tasti standard (tema scuro)
pub const DARK_BUTTON_BG: Rgb = Rgb::new(0x3a, 0x3a, 0x3c); // #3a3a3c (58, 58, 60)
pub const DARK_BUTTON_HOVER: Rgb = Rgb::new(0x48, 0x48, 0x4a); // #48484a
pub const DARK_BUTTON_ACTIVE: Rgb = Rgb::new(0x63, 0x63, 0x66); // #636366
pub const DARK_BUTTON_TEXT: Rgb = COLOR_WHITE;

// Tasti standard (tema chiaro)
pub const LIGHT_BUTTON_BG: Rgb = Rgb::new(0xf2, 0xf2, 0xf2); // #f2f2f2 (macOS standard 242/255)
pub const LIGHT_BUTTON_BG_GTK: Rgb = Rgb::new(0xff, 0xff, 0xff); // #ffffff (GTK standard)
pub const LIGHT_BUTTON_HOVER: Rgb = Rgb::new(0xe5, 0xe5, 0xea); // #e5e5ea
pub const LIGHT_BUTTON_ACTIVE: Rgb = Rgb::new(0xd1, 0xd1, 0xd6); // #d1d1d6
pub const LIGHT_BUTTON_BORDER: Rgb = Rgb::new(0xd1, 0xd1, 0xd6); // #d1d1d6
pub const LIGHT_BUTTON_TEXT: Rgb = COLOR_BLACK;

// Finestra e contenitore principale
pub const DARK_WINDOW_BG: Rgb = Rgb::new(0x1e, 0x1e, 0x1e); // #1e1e1e
pub const LIGHT_WINDOW_BG: Rgb = Rgb::new(0xf2, 0xf2, 0xf7); // #f2f2f7

// Display
pub const DARK_DISPLAY_TEXT_X: Rgb = COLOR_WHITE;
pub const LIGHT_DISPLAY_TEXT_X: Rgb = COLOR_BLACK;
pub const DARK_DISPLAY_PREFIX: Rgb = Rgb::new(0x8e, 0x8e, 0x93); // #8e8e93
pub const LIGHT_DISPLAY_PREFIX: Rgb = Rgb::new(0x6e, 0x6e, 0x73); // #6e6e73
pub const DARK_DISPLAY_SEPARATOR: Rgb = Rgb::new(0x38, 0x38, 0x3a); // #38383a
pub const LIGHT_DISPLAY_SEPARATOR: Rgb = Rgb::new(0xd1, 0xd1, 0xd6); // #d1d1d6
pub const DARK_ERROR_TEXT: Rgb = Rgb::new(0xff, 0x8a, 0x80); // #ff8a80
pub const LIGHT_ERROR_TEXT: Rgb = Rgb::new(0x99, 0x1b, 0x1b); // #991b1b

// Menu button
pub const DARK_MENU_BUTTON_BG: Rgb = Rgb::new(0x2c, 0x2c, 0x2e); // #2c2c2e
pub const LIGHT_MENU_BUTTON_BG: Rgb = Rgb::new(0xe5, 0xe5, 0xea); // #e5e5ea

// Etichette secondarie (Dual label: tasti scientifici e bivalenti ⌫, 1, 2)
pub const DUAL_LABEL_TOP_ACTIVE: Rgb = Rgb::new(0xff, 0xd6, 0x0a); // #ffd60a (giallo acceso)
pub const DUAL_LABEL_TOP_DARK_REST: Rgb = Rgb::new(0xe6, 0xc3, 0x00); // #e6c300 (giallo scuro per GTK)
pub const DUAL_LABEL_TOP_LIGHT_REST: Rgb = Rgb::new(0xb2, 0x7b, 0x00); // #b27b00 (ocra chiaro per GTK)
pub const LIGHT_SECOND_LABEL: Rgb = Rgb::new(0x85, 0x69, 0x00); // #856900 (ocra scuro per macOS)

// =============================================================================
// COSTANTI FLOAT sRGB PER macOS APPKit / COREGRAPHICS
// =============================================================================

/// Colore scuro `#1e1e1e` per il testo a contrasto e lo stato attivo del tasto 2º sotto apparenza scura.
pub const DARK_SECOND_RED: f64 = 0.1176;
pub const DARK_SECOND_GREEN: f64 = 0.1176;
pub const DARK_SECOND_BLUE: f64 = 0.1176;

/// Colore per lo stato attivo del tasto 2º sotto apparenza chiara (`#424242`).
pub const LIGHT_SECOND_ACTIVE_RED: f64 = 0.2588;
pub const LIGHT_SECOND_ACTIVE_GREEN: f64 = 0.2588;
pub const LIGHT_SECOND_ACTIVE_BLUE: f64 = 0.2588;

/// Colore ocra scuro `#856900` per il testo della funzione secondaria sotto apparenza chiara.
pub const LIGHT_SECOND_LABEL_RED: f64 = 0.5216;
pub const LIGHT_SECOND_LABEL_GREEN: f64 = 0.4118;
pub const LIGHT_SECOND_LABEL_BLUE: f64 = 0.0;

/// Opacità a riposo per l'etichetta secondaria in apparenza scura (~70%).
pub const DARK_SECOND_REST_ALPHA: f64 = 0.70;

/// Opacità a riposo per l'etichetta secondaria in apparenza chiara (1.0 per contrasto >= 4.5:1).
pub const LIGHT_SECOND_REST_ALPHA: f64 = 1.0;

/// Opacità di attenuazione dell'etichetta primaria quando 2º è attivo (~45%).
pub const ACTIVE_PRIMARY_ATTENUATION_ALPHA: f64 = 0.45;

/// Colore di sfondo sRGB del tasto in apparenza chiara (`#F2F2F2`).
pub const LIGHT_BUTTON_BG_RED: f64 = 242.0 / 255.0;
pub const LIGHT_BUTTON_BG_GREEN: f64 = 242.0 / 255.0;
pub const LIGHT_BUTTON_BG_BLUE: f64 = 242.0 / 255.0;

/// Colore di sfondo sRGB del tasto in apparenza scura (`#3A3A3C`).
pub const DARK_BUTTON_BG_RED: f64 = 58.0 / 255.0;
pub const DARK_BUTTON_BG_GREEN: f64 = 58.0 / 255.0;
pub const DARK_BUTTON_BG_BLUE: f64 = 60.0 / 255.0;

// =============================================================================
// MISURE DELL'ASPETTO (METRICHE CONDIVISE)
// =============================================================================

// Raggi degli angoli arrotondati (border-radius)
pub const CORNER_RADIUS_STANDARD: f32 = 12.0;
pub const CORNER_RADIUS_BASE: f32 = 10.0;
pub const CORNER_RADIUS_CAPSULE: f32 = 8.0;
pub const CORNER_RADIUS_TOGGLE: f32 = 8.0;
pub const CORNER_RADIUS_ANGLE: f32 = 8.0;
pub const CORNER_RADIUS_SECOND: f32 = 8.0;
pub const CORNER_RADIUS_MENU: f32 = 6.0;
pub const CORNER_RADIUS_BIT: f32 = 2.0;
pub const CORNER_RADIUS_DISPLAY_ROW_X: f32 = 4.0;

// Spessori del bordo e dei separatori
pub const BORDER_WIDTH_BUTTON: f32 = 1.0;
pub const BORDER_WIDTH_SECOND_ACTIVE: f32 = 1.0;

/// Durata del lampo di pressione di un tasto, in millisecondi: lo sfondo scende al
/// colore «premuto» del ruolo e resta così per questo tempo dopo il rilascio.
///
/// Una sola definizione per le tre UI (macOS, GTK, Win32): se le tre divergessero,
/// il feedback sarebbe diverso su ogni sistema e nessun test lo vedrebbe.
pub const KEY_PRESS_FLASH_MS: u64 = 130;
pub const SEPARATOR_THICKNESS: f32 = 1.0;

// Corpi dei caratteri (font-size in pt / px)
pub const FONT_SIZE_KEYPAD_PRIMARY: f32 = 24.0;
pub const FONT_SIZE_KEYPAD_FIFTH_COL: f32 = 21.0;
pub const FONT_SIZE_DUAL_PRIMARY: f32 = 21.0;
pub const FONT_SIZE_DUAL_SECONDARY: f32 = 14.0;
pub const FONT_SIZE_ENTER: f32 = 18.0;
pub const FONT_SIZE_CAPSULE: f32 = 12.0;
pub const FONT_SIZE_BASE: f32 = 13.0;
pub const FONT_SIZE_BIT_OP: f32 = 14.0;
pub const FONT_SIZE_BIT: f32 = 9.0;
pub const FONT_SIZE_SECOND: f32 = 13.0;
pub const FONT_SIZE_TOGGLE: f32 = 11.0;
pub const FONT_SIZE_ANGLE: f32 = 11.0;
pub const FONT_SIZE_MENU: f32 = 11.0;
pub const FONT_SIZE_DISPLAY_PREFIX: f32 = 13.0;
pub const FONT_SIZE_DISPLAY_MAIN: f32 = 22.0;
pub const FONT_SIZE_STACK_LABEL: f32 = 11.0;
pub const FONT_SIZE_FORMAT_INDICATOR: f32 = 11.0;
pub const FONT_SIZE_ERROR_NOTICE: f32 = 17.0;

// Pesi dei caratteri (font-weight numerico standard)
pub const FONT_WEIGHT_REGULAR: u16 = 400;
pub const FONT_WEIGHT_MEDIUM: u16 = 500;
pub const FONT_WEIGHT_SEMIBOLD: u16 = 600;
pub const FONT_WEIGHT_BOLD: u16 = 700;

// Spaziature interne e margini
pub const BUTTON_PADDING_HORIZONTAL: f32 = 0.0;
pub const BUTTON_PADDING_VERTICAL: f32 = 0.0;
pub const MENU_BUTTON_PADDING_HORIZONTAL: f32 = 4.0;
pub const MENU_BUTTON_PADDING_VERTICAL: f32 = 0.0;
pub const DISPLAY_MARGIN_HORIZONTAL: f32 = 16.0;
pub const DISPLAY_MARGIN_TOP: f32 = 4.0;
pub const DISPLAY_MARGIN_BOTTOM: f32 = 8.0;
pub const DISPLAY_PREFIX_MIN_WIDTH: f32 = 28.0;
pub const DISPLAY_ROW_MIN_HEIGHT: f32 = 31.0;
pub const ERROR_NOTICE_BOX_HEIGHT: f32 = 24.0;
pub const GRID_SPACING: f32 = 8.0;

// =============================================================================
// SOGLIE E FORMULE DI CONTRASTO WCAG 2.1
// =============================================================================

/// Soglia minima di contrasto WCAG 2.1 AA per testo normale (>= 4.5:1).
pub const WCAG_AA_CONTRAST_THRESHOLD: f64 = 4.5;

/// Soglia minima di contrasto per il test di differenziazione temi GTK (>= 40.0).
pub const THEME_CONTRAST_THRESHOLD: f64 = 40.0;

/// Converte una componente sRGB normalizzata `[0.0, 1.0]` in luminanza lineare (WCAG 2.1).
#[must_use]
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Calcola la luminanza relativa di un colore sRGB normalizzato (WCAG 2.1).
#[must_use]
pub fn relative_luminance(r: f64, g: f64, b: f64) -> f64 {
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

/// Calcola il rapporto di contrasto WCAG 2.1 tra due luminanze: `(L1 + 0.05) / (L2 + 0.05)`.
#[must_use]
pub fn wcag_contrast_ratio(l1: f64, l2: f64) -> f64 {
    let lighter = l1.max(l2);
    let darker = l1.min(l2);
    (lighter + 0.05) / (darker + 0.05)
}

/// Calcola il colore risultante dalla composizione alfa con uno sfondo opaco.
#[must_use]
pub fn composite_over(
    fg_r: f64,
    fg_g: f64,
    fg_b: f64,
    alpha: f64,
    bg_r: f64,
    bg_g: f64,
    bg_b: f64,
) -> (f64, f64, f64) {
    (
        alpha * fg_r + (1.0 - alpha) * bg_r,
        alpha * fg_g + (1.0 - alpha) * bg_g,
        alpha * fg_b + (1.0 - alpha) * bg_b,
    )
}

// =============================================================================
// FUNZIONI DI RISOLUZIONE E MAPPATURA RUOLI
// =============================================================================

/// Mappa il titolo di un pulsante e il flag di arancione al rispettivo `KeyRole`.
#[must_use]
pub fn role_for_button(title: &str, is_orange: bool) -> KeyRole {
    if is_orange {
        return KeyRole::Operator;
    }
    match title {
        "2º" => KeyRole::Second,
        "C" | "Clear" | "⌫" | "CLX" => KeyRole::Clear,
        "x⇄y" | "LSTx" | "drop" | "STO" | "RCL" => KeyRole::Capsule,
        "HEX" | "DEC" | "OCT" | "BIN" => KeyRole::ProgrammerBase,
        "Deg" | "Rad" | "Grad" => KeyRole::Angle,
        "DEG" | "RAD" | "GRAD" | "DEG rad grad" | "deg RAD grad" | "deg rad GRAD" => KeyRole::Angle,
        "Std" | "Sci" | "Prog" => KeyRole::Toggle,
        "menu" => KeyRole::Menu,
        "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "," | "+/−" | "A" | "B"
        | "C_hex" | "D" | "E" | "F" => KeyRole::Digit,
        _ => KeyRole::Scientific,
    }
}

/// Restituisce il raggio degli angoli arrotondati associato a un determinato ruolo.
#[must_use]
pub fn corner_radius_for_role(role: KeyRole) -> f32 {
    match role {
        KeyRole::ProgrammerBit => CORNER_RADIUS_BIT,
        KeyRole::Menu => CORNER_RADIUS_MENU,
        KeyRole::Capsule | KeyRole::Second | KeyRole::Toggle | KeyRole::Angle => {
            CORNER_RADIUS_CAPSULE
        }
        KeyRole::ProgrammerBase => CORNER_RADIUS_BASE,
        KeyRole::Digit | KeyRole::Operator | KeyRole::Clear | KeyRole::Scientific => {
            CORNER_RADIUS_STANDARD
        }
    }
}

/// Restituisce la dimensione tipografica primaria associata a un determinato ruolo.
#[must_use]
pub fn font_size_for_role(role: KeyRole) -> f32 {
    match role {
        KeyRole::Digit => FONT_SIZE_KEYPAD_PRIMARY,
        KeyRole::Operator => FONT_SIZE_KEYPAD_PRIMARY,
        KeyRole::Second => FONT_SIZE_SECOND,
        KeyRole::Capsule => FONT_SIZE_CAPSULE,
        KeyRole::Clear => FONT_SIZE_KEYPAD_PRIMARY,
        KeyRole::Scientific => FONT_SIZE_DUAL_PRIMARY,
        KeyRole::ProgrammerBase => FONT_SIZE_BASE,
        KeyRole::ProgrammerBit => FONT_SIZE_BIT,
        KeyRole::Toggle => FONT_SIZE_TOGGLE,
        KeyRole::Angle => FONT_SIZE_ANGLE,
        KeyRole::Menu => FONT_SIZE_MENU,
    }
}

/// Restituisce il peso del font associato a un determinato ruolo e stato.
#[must_use]
pub fn font_weight_for_role(role: KeyRole, _state: KeyVisualState) -> u16 {
    match role {
        KeyRole::Second => FONT_WEIGHT_BOLD,
        _ => FONT_WEIGHT_REGULAR,
    }
}

/// Risolve i colori dell'area display e finestra per una determinata apparenza.
#[must_use]
pub fn display_colors(appearance: ThemeAppearance) -> DisplayColors {
    match appearance {
        ThemeAppearance::Dark => DisplayColors {
            window_background: DARK_WINDOW_BG,
            text_x: DARK_DISPLAY_TEXT_X,
            text_secondary: DARK_DISPLAY_PREFIX,
            separator: DARK_DISPLAY_SEPARATOR,
            error_text: DARK_ERROR_TEXT,
        },
        ThemeAppearance::Light => DisplayColors {
            window_background: LIGHT_WINDOW_BG,
            text_x: LIGHT_DISPLAY_TEXT_X,
            text_secondary: LIGHT_DISPLAY_PREFIX,
            separator: LIGHT_DISPLAY_SEPARATOR,
            error_text: LIGHT_ERROR_TEXT,
        },
    }
}

/// Risolve lo stile completo di un tasto per il suo ruolo, apparenza e stato.
#[must_use]
pub fn role_style(role: KeyRole, appearance: ThemeAppearance, state: KeyVisualState) -> KeyStyle {
    // Ruolo arancione o stati attivi arancioni (es. base selezionata o bit acceso)
    if role == KeyRole::Operator
        || (matches!(role, KeyRole::ProgrammerBase | KeyRole::ProgrammerBit)
            && state == KeyVisualState::Active)
    {
        return KeyStyle {
            text: ORANGE_OPERATOR_TEXT,
            background: ORANGE_OPERATOR_BG,
            hover_background: ORANGE_OPERATOR_HOVER,
            pressed_background: ORANGE_OPERATOR_ACTIVE,
            border: None,
            border_width: 0.0,
            secondary_text: None,
            secondary_text_alpha: 0.0,
        };
    }

    // Tasto 2º
    if role == KeyRole::Second {
        return match state {
            KeyVisualState::Rest => KeyStyle {
                text: SECOND_BUTTON_REST_TEXT,
                background: SECOND_BUTTON_REST_BG,
                hover_background: SECOND_BUTTON_REST_HOVER,
                pressed_background: SECOND_BUTTON_REST_PRESSED,
                border: None,
                border_width: 0.0,
                secondary_text: None,
                secondary_text_alpha: 0.0,
            },
            KeyVisualState::Active => {
                let bg = match appearance {
                    ThemeAppearance::Dark => SECOND_BUTTON_DARK_ACTIVE_BG,
                    ThemeAppearance::Light => SECOND_BUTTON_LIGHT_ACTIVE_BG,
                };
                KeyStyle {
                    text: SECOND_BUTTON_ACTIVE_TEXT,
                    background: bg,
                    hover_background: bg,
                    pressed_background: bg,
                    border: Some(SECOND_BUTTON_ACTIVE_BORDER),
                    border_width: BORDER_WIDTH_SECOND_ACTIVE,
                    secondary_text: None,
                    secondary_text_alpha: 0.0,
                }
            }
        };
    }

    // Menu button
    if role == KeyRole::Menu {
        return match appearance {
            ThemeAppearance::Dark => KeyStyle {
                text: DARK_BUTTON_TEXT,
                background: DARK_MENU_BUTTON_BG,
                hover_background: DARK_BUTTON_BG,
                pressed_background: DARK_BUTTON_ACTIVE,
                border: None,
                border_width: 0.0,
                secondary_text: None,
                secondary_text_alpha: 0.0,
            },
            ThemeAppearance::Light => KeyStyle {
                text: LIGHT_BUTTON_TEXT,
                background: LIGHT_MENU_BUTTON_BG,
                hover_background: LIGHT_BUTTON_BORDER,
                pressed_background: LIGHT_BUTTON_ACTIVE,
                border: None,
                border_width: 0.0,
                secondary_text: None,
                secondary_text_alpha: 0.0,
            },
        };
    }

    // Ruoli standard (Digit, Clear, Capsule, Scientific, Toggle, Angle, ProgrammerBase inattivo, ProgrammerBit spento)
    let is_scientific = matches!(role, KeyRole::Scientific);
    match appearance {
        ThemeAppearance::Dark => {
            let (sec_color, sec_alpha) = if is_scientific {
                if state == KeyVisualState::Active {
                    (Some(DUAL_LABEL_TOP_ACTIVE), 1.0)
                } else {
                    (
                        Some(DUAL_LABEL_TOP_DARK_REST),
                        DARK_SECOND_REST_ALPHA as f32,
                    )
                }
            } else {
                (None, 0.0)
            };
            let text_color = if is_scientific && state == KeyVisualState::Active {
                DARK_DISPLAY_PREFIX
            } else {
                DARK_BUTTON_TEXT
            };
            KeyStyle {
                text: text_color,
                background: DARK_BUTTON_BG,
                hover_background: DARK_BUTTON_HOVER,
                pressed_background: DARK_BUTTON_ACTIVE,
                border: None,
                border_width: 0.0,
                secondary_text: sec_color,
                secondary_text_alpha: sec_alpha,
            }
        }
        ThemeAppearance::Light => {
            let (sec_color, sec_alpha) = if is_scientific {
                if state == KeyVisualState::Active {
                    (Some(DUAL_LABEL_TOP_ACTIVE), 1.0)
                } else {
                    (Some(LIGHT_SECOND_LABEL), LIGHT_SECOND_REST_ALPHA as f32)
                }
            } else {
                (None, 0.0)
            };
            let text_color = if is_scientific && state == KeyVisualState::Active {
                LIGHT_DISPLAY_PREFIX
            } else {
                LIGHT_BUTTON_TEXT
            };
            KeyStyle {
                text: text_color,
                background: LIGHT_BUTTON_BG_GTK,
                hover_background: LIGHT_BUTTON_HOVER,
                pressed_background: LIGHT_BUTTON_ACTIVE,
                border: Some(LIGHT_BUTTON_BORDER),
                border_width: BORDER_WIDTH_BUTTON,
                secondary_text: sec_color,
                secondary_text_alpha: sec_alpha,
            }
        }
    }
}

// =============================================================================
// TEST DI CONFORMITÀ STORICA E FORMULE
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifica che i token della tavolozza corrispondano esattamente ai valori
    /// numerici storici utilizzati in macOS (`colorWithSRGBRed_green_blue_alpha`)
    /// e GTK (valori esadecimali nel CSS).
    #[test]
    fn test_palette_matches_historical_values() {
        // 1. Costanti sRGB macOS (da crates/rpn-ui-macos/src/main.rs righe 90-205)
        assert_eq!(DARK_SECOND_RED, 0.1176);
        assert_eq!(DARK_SECOND_GREEN, 0.1176);
        assert_eq!(DARK_SECOND_BLUE, 0.1176);

        assert_eq!(LIGHT_SECOND_ACTIVE_RED, 0.2588);
        assert_eq!(LIGHT_SECOND_ACTIVE_GREEN, 0.2588);
        assert_eq!(LIGHT_SECOND_ACTIVE_BLUE, 0.2588);

        assert_eq!(LIGHT_SECOND_LABEL_RED, 0.5216);
        assert_eq!(LIGHT_SECOND_LABEL_GREEN, 0.4118);
        assert_eq!(LIGHT_SECOND_LABEL_BLUE, 0.0);

        assert_eq!(DARK_SECOND_REST_ALPHA, 0.70);
        assert_eq!(LIGHT_SECOND_REST_ALPHA, 1.0);
        assert_eq!(ACTIVE_PRIMARY_ATTENUATION_ALPHA, 0.45);

        assert_eq!(LIGHT_BUTTON_BG_RED, 242.0 / 255.0);
        assert_eq!(LIGHT_BUTTON_BG_GREEN, 242.0 / 255.0);
        assert_eq!(LIGHT_BUTTON_BG_BLUE, 242.0 / 255.0);

        assert_eq!(DARK_BUTTON_BG_RED, 58.0 / 255.0);
        assert_eq!(DARK_BUTTON_BG_GREEN, 58.0 / 255.0);
        assert_eq!(DARK_BUTTON_BG_BLUE, 60.0 / 255.0);

        // 2. Corrispondenza tra costanti sRGB macOS e struct Rgb
        // 0.1176 * 255 ≈ 29.988 -> Rgb(30, 30, 30) (#1e1e1e)
        assert_eq!(SECOND_BUTTON_REST_TEXT, Rgb::new(30, 30, 30));
        assert_eq!(SECOND_BUTTON_REST_TEXT.as_hex(), "#1e1e1e");
        assert!((SECOND_BUTTON_REST_TEXT.r as f64 / 255.0 - DARK_SECOND_RED).abs() < 1e-3);

        // 0.2588 * 255 ≈ 65.994 -> Rgb(66, 66, 66) (#424242)
        assert_eq!(SECOND_BUTTON_LIGHT_ACTIVE_BG, Rgb::new(66, 66, 66));
        assert_eq!(SECOND_BUTTON_LIGHT_ACTIVE_BG.as_hex(), "#424242");
        assert!(
            (SECOND_BUTTON_LIGHT_ACTIVE_BG.r as f64 / 255.0 - LIGHT_SECOND_ACTIVE_RED).abs() < 1e-3
        );

        // 0.5216 * 255 ≈ 133, 0.4118 * 255 ≈ 105 -> Rgb(133, 105, 0) (#856900)
        assert_eq!(LIGHT_SECOND_LABEL, Rgb::new(133, 105, 0));
        assert_eq!(LIGHT_SECOND_LABEL.as_hex(), "#856900");
        assert!((LIGHT_SECOND_LABEL.r as f64 / 255.0 - LIGHT_SECOND_LABEL_RED).abs() < 1e-4);
        assert!((LIGHT_SECOND_LABEL.g as f64 / 255.0 - LIGHT_SECOND_LABEL_GREEN).abs() < 1e-4);

        // #3a3a3c -> Rgb(58, 58, 60)
        assert_eq!(DARK_BUTTON_BG, Rgb::new(58, 58, 60));
        assert_eq!(DARK_BUTTON_BG.as_hex(), "#3a3a3c");
        assert_eq!(DARK_BUTTON_BG.r as f64 / 255.0, DARK_BUTTON_BG_RED);
        assert_eq!(DARK_BUTTON_BG.g as f64 / 255.0, DARK_BUTTON_BG_GREEN);
        assert_eq!(DARK_BUTTON_BG.b as f64 / 255.0, DARK_BUTTON_BG_BLUE);

        // #f2f2f2 -> Rgb(242, 242, 242)
        assert_eq!(LIGHT_BUTTON_BG, Rgb::new(242, 242, 242));
        assert_eq!(LIGHT_BUTTON_BG.as_hex(), "#f2f2f2");
        assert_eq!(LIGHT_BUTTON_BG.r as f64 / 255.0, LIGHT_BUTTON_BG_RED);

        // 3. Valori esadecimali GTK CSS (da crates/rpn-ui-gtk/src/ui.rs righe 30-430)
        assert_eq!(DARK_WINDOW_BG.as_hex(), "#1e1e1e");
        assert_eq!(COLOR_WHITE.as_hex(), "#ffffff");
        assert_eq!(DARK_DISPLAY_PREFIX.as_hex(), "#8e8e93");
        assert_eq!(DARK_DISPLAY_SEPARATOR.as_hex(), "#38383a");
        assert_eq!(DARK_MENU_BUTTON_BG.as_hex(), "#2c2c2e");
        assert_eq!(DARK_BUTTON_BG.as_hex(), "#3a3a3c");
        assert_eq!(DARK_BUTTON_HOVER.as_hex(), "#48484a");
        assert_eq!(DARK_BUTTON_ACTIVE.as_hex(), "#636366");

        assert_eq!(SECOND_BUTTON_REST_BG.as_hex(), "#ffcc00");
        assert_eq!(SECOND_BUTTON_REST_HOVER.as_hex(), "#ffd633");
        assert_eq!(SECOND_BUTTON_ACTIVE_TEXT.as_hex(), "#ffcc00");
        assert_eq!(SECOND_BUTTON_ACTIVE_BORDER.as_hex(), "#ffcc00");
        assert_eq!(SECOND_BUTTON_DARK_ACTIVE_BG.as_hex(), "#1e1e1e");
        assert_eq!(SECOND_BUTTON_LIGHT_ACTIVE_BG.as_hex(), "#424242");

        assert_eq!(ORANGE_OPERATOR_BG.as_hex(), "#ff9f0a");
        assert_eq!(ORANGE_OPERATOR_HOVER.as_hex(), "#ffb340");
        assert_eq!(ORANGE_OPERATOR_ACTIVE.as_hex(), "#c77700");

        assert_eq!(LIGHT_WINDOW_BG.as_hex(), "#f2f2f7");
        assert_eq!(COLOR_BLACK.as_hex(), "#000000");
        assert_eq!(LIGHT_DISPLAY_PREFIX.as_hex(), "#6e6e73");
        assert_eq!(LIGHT_DISPLAY_SEPARATOR.as_hex(), "#d1d1d6");
        assert_eq!(LIGHT_MENU_BUTTON_BG.as_hex(), "#e5e5ea");
        assert_eq!(LIGHT_BUTTON_BG_GTK.as_hex(), "#ffffff");
        assert_eq!(LIGHT_BUTTON_BORDER.as_hex(), "#d1d1d6");
        assert_eq!(LIGHT_BUTTON_HOVER.as_hex(), "#e5e5ea");
        assert_eq!(LIGHT_BUTTON_ACTIVE.as_hex(), "#d1d1d6");

        // 4. Colori Pango markup GTK
        assert_eq!(DUAL_LABEL_TOP_ACTIVE.as_hex(), "#ffd60a");
        assert_eq!(DUAL_LABEL_TOP_DARK_REST.as_hex(), "#e6c300");
        assert_eq!(DUAL_LABEL_TOP_LIGHT_REST.as_hex(), "#b27b00");
    }

    /// Verifica che le soglie di contrasto WCAG AA siano verificate sui colori di design.
    #[test]
    fn test_contrast_thresholds_satisfaction() {
        // Luminanza sfondo chiaro (#f2f2f2)
        let lum_bg_light = relative_luminance(
            LIGHT_BUTTON_BG_RED,
            LIGHT_BUTTON_BG_GREEN,
            LIGHT_BUTTON_BG_BLUE,
        );
        // Luminanza testo secondario ocra (#856900)
        let lum_sec_light = relative_luminance(
            LIGHT_SECOND_LABEL_RED,
            LIGHT_SECOND_LABEL_GREEN,
            LIGHT_SECOND_LABEL_BLUE,
        );
        let cr_light = wcag_contrast_ratio(lum_sec_light, lum_bg_light);
        assert!(
            cr_light >= WCAG_AA_CONTRAST_THRESHOLD,
            "Contrasto chiaro deve soddisfare WCAG AA (>= 4.5), ottenuto: {:.2}",
            cr_light
        );

        // Luminanza sfondo scuro (#3a3a3c)
        let lum_bg_dark = relative_luminance(
            DARK_BUTTON_BG_RED,
            DARK_BUTTON_BG_GREEN,
            DARK_BUTTON_BG_BLUE,
        );
        // Testo giallo attenuato al 70% su sfondo scuro
        let (comp_r, comp_g, comp_b) = composite_over(
            1.0,
            0.8392,
            0.0392, // Apple system yellow ~ #ffd60a
            DARK_SECOND_REST_ALPHA,
            DARK_BUTTON_BG_RED,
            DARK_BUTTON_BG_GREEN,
            DARK_BUTTON_BG_BLUE,
        );
        let lum_comp_dark = relative_luminance(comp_r, comp_g, comp_b);
        let cr_dark = wcag_contrast_ratio(lum_comp_dark, lum_bg_dark);
        assert!(
            cr_dark >= WCAG_AA_CONTRAST_THRESHOLD,
            "Contrasto scuro deve soddisfare WCAG AA (>= 4.5), ottenuto: {:.2}",
            cr_dark
        );
    }

    /// Verifica che le soglie di contrasto WCAG AA per il testo del messaggio d'errore
    /// nella fascia siano soddisfatte (entrambi soddisfano anche WCAG AAA >= 7.0:1).
    #[test]
    fn test_error_text_contrast_thresholds_satisfaction() {
        // Tema scuro: DARK_ERROR_TEXT (#ff8a80) su DARK_WINDOW_BG (#1e1e1e)
        let (err_dark_r, err_dark_g, err_dark_b) = DARK_ERROR_TEXT.to_srgb_f64();
        let (win_dark_r, win_dark_g, win_dark_b) = DARK_WINDOW_BG.to_srgb_f64();
        let lum_err_dark = relative_luminance(err_dark_r, err_dark_g, err_dark_b);
        let lum_win_dark = relative_luminance(win_dark_r, win_dark_g, win_dark_b);
        let cr_dark = wcag_contrast_ratio(lum_err_dark, lum_win_dark);
        assert!(
            cr_dark >= WCAG_AA_CONTRAST_THRESHOLD,
            "Contrasto errore scuro ({:.2}:1) deve soddisfare WCAG AA (>= 4.5)",
            cr_dark
        );

        // Tema chiaro: LIGHT_ERROR_TEXT (#991b1b) su LIGHT_WINDOW_BG (#f2f2f7)
        let (err_light_r, err_light_g, err_light_b) = LIGHT_ERROR_TEXT.to_srgb_f64();
        let (win_light_r, win_light_g, win_light_b) = LIGHT_WINDOW_BG.to_srgb_f64();
        let lum_err_light = relative_luminance(err_light_r, err_light_g, err_light_b);
        let lum_win_light = relative_luminance(win_light_r, win_light_g, win_light_b);
        let cr_light = wcag_contrast_ratio(lum_err_light, lum_win_light);
        assert!(
            cr_light >= WCAG_AA_CONTRAST_THRESHOLD,
            "Contrasto errore chiaro ({:.2}:1) deve soddisfare WCAG AA (>= 4.5)",
            cr_light
        );
    }

    /// Verifica che tutti i ruoli siano coperti da metriche e stili coerenti.
    #[test]
    fn test_roles_coverage() {
        let roles = [
            KeyRole::Digit,
            KeyRole::Operator,
            KeyRole::Second,
            KeyRole::Capsule,
            KeyRole::Clear,
            KeyRole::Scientific,
            KeyRole::ProgrammerBase,
            KeyRole::ProgrammerBit,
            KeyRole::Toggle,
            KeyRole::Angle,
            KeyRole::Menu,
        ];

        for role in roles {
            let radius = corner_radius_for_role(role);
            assert!(radius > 0.0, "Raggio deve essere positivo per {:?}", role);

            let font_sz = font_size_for_role(role);
            assert!(
                font_sz > 0.0,
                "Dimensione font deve essere positiva per {:?}",
                role
            );

            for app in [ThemeAppearance::Light, ThemeAppearance::Dark] {
                for st in [KeyVisualState::Rest, KeyVisualState::Active] {
                    let style = role_style(role, app, st);
                    assert!(style.background.as_hex().starts_with('#'));
                    assert!(style.text.as_hex().starts_with('#'));
                }
            }
        }
    }

    /// Fase 9e3: Verifica che il corpo del messaggio d'errore sia almeno 17 pt, che l'altezza
    /// del box sia almeno 24 pt e che la stringa d'errore più lunga stia nella fascia.
    ///
    /// Misura headless: `rpn-layout` non dipende da toolkit grafici (AppKit/GTK/Win32 GDI+);
    /// la misura headless usa una stima conservativa della metrica tipografica proporzionale
    /// sans-serif (avanzamento tipico dei font di sistema ~0.41..0.50 em per carattere, dove
    /// su macOS AppKit misura esattamente 359.62 pt per 52 caratteri a 17 pt = 0.407 em/char).
    #[test]
    fn test_fase_9e3_error_notice_font_size_and_headless_fascia_fit() {
        const {
            assert!(
                FONT_SIZE_ERROR_NOTICE >= 17.0,
                "Il corpo del messaggio d'errore deve essere almeno 17 pt"
            );
            assert!(
                ERROR_NOTICE_BOX_HEIGHT >= 24.0,
                "L'altezza del rettangolo della fascia d'errore deve essere almeno 24 pt"
            );
        }

        // Stringa più lunga prodotta da RpnError::StackUnderflow: 52 caratteri
        let longest_msg = "stack insufficiente per '÷': richiesti 2, presenti 0";
        let char_count = longest_msg.chars().count();
        assert_eq!(char_count, 52);

        // Larghezza utile nella fascia: larghezza display (496 pt) meno i due margini da 16 pt (32 pt)
        let display_w = crate::geometry::DISPLAY_WIDTH_STANDARD; // 496.0
        let fascia_w = display_w - 2.0 * DISPLAY_MARGIN_HORIZONTAL as f64; // 464.0 pt

        // Metrica headless conservativa (0.50 em/carattere)
        let em_factor_conservative = 0.50_f64;
        let headless_estimated_w =
            char_count as f64 * FONT_SIZE_ERROR_NOTICE as f64 * em_factor_conservative;

        println!(
            "Fase 9e3 (headless): corpo={:.1}pt, caratteri={}, stima_conservativa={:.2}pt, fascia_utile={:.2}pt",
            FONT_SIZE_ERROR_NOTICE, char_count, headless_estimated_w, fascia_w
        );

        assert!(
            headless_estimated_w <= fascia_w,
            "La stima headless del messaggio d'errore ({headless_estimated_w:.2}pt) supera la fascia ({fascia_w:.2}pt)"
        );
    }
}
