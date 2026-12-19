//! Sonda UI nativa per macOS della calcolatrice RPN (`objc2-app-kit`).
//!
//! Mostra una singola finestra con widget AppKit di sistema (display multi-riga,
//! riga di capsule per lo stack e tastierino con supporto scientifico e registri)
//! collegati direttamente al motore `rpn_core::Engine`.
//!
//! Vedi `DESIGN.md`, §9 e decisioni D3, D9, D10, D12, D15, D16, D17.

#[cfg(not(target_os = "macos"))]
use rpn_core as _;
#[cfg(not(target_os = "macos"))]
use rpn_layout as _;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("rpn-app: solo macOS");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    macos::main();
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject, Sel};
    use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
    #[cfg(test)]
    use objc2_app_kit::NSAttributedStringNSStringDrawing;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
        NSAutoresizingMaskOptions, NSBackingStoreType, NSBezelStyle, NSBox, NSBoxType, NSButton,
        NSColor, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventModifierFlags,
        NSFont, NSFontAttributeName, NSFontWeightRegular, NSForegroundColorAttributeName,
        NSLineBreakMode, NSMenu, NSMenuItem, NSMutableParagraphStyle,
        NSParagraphStyleAttributeName, NSPasteboard, NSPasteboardTypeString, NSResponder,
        NSTextAlignment, NSTextField, NSView, NSWindow, NSWindowDelegate, NSWindowStyleMask,
    };
    use objc2_foundation::{
        MainThreadMarker, NSAttributedString, NSMutableAttributedString, NSNotification, NSObject,
        NSObjectNSDelayedPerforming, NSObjectProtocol, NSPoint, NSRange, NSRect, NSSize, NSString,
        NSUserDefaults, ns_string,
    };
    #[allow(unused_imports)]
    pub use rpn_core::parse_int_buffer;
    pub use rpn_core::{
        AngleMode, Base, Command, DisplayFormat, DisplayStyle, Engine, NumberMode, Op, Value,
        format_register_value, int_value_for_bits, parse_register_value,
    };
    pub use rpn_layout::*;

    /// Larghezza base di riferimento del contenuto della finestra a scala 1x (Fase 10c).
    ///
    /// E' la larghezza della finestra dalla tavola (`WINDOW_WIDTH_STANDARD`, 528): i tasti
    /// vanno da x=16 a x=512 e il margine destro di 16 pt sta dentro i 528. Un 512 scritto a
    /// mano qui rimpiccioliva la finestra di 16 pt appena la si ridimensionava, facendo
    /// sparire il margine destro.
    pub const BASE_CONTENT_WIDTH: f64 = WINDOW_WIDTH_STANDARD;

    /// Altezza base di riferimento del contenuto della finestra standard a scala 1x (Fase 10c).
    pub const BASE_CONTENT_HEIGHT: f64 = 660.0;

    /// Calcola il fattore di scala dell'interfaccia a partire dalle dimensioni del contenuto della finestra.
    ///
    /// L'aspetto dell'interfaccia è bloccato sulle proporzioni base:
    /// la scala risultante è `min(w / 528.0, h / 660.0)`, con clamping all'intervallo `[Scale::MIN, Scale::MAX]`.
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
        let base_h = match mode {
            ViewMode::Standard => 660.0,
            ViewMode::Scientific => 780.0,
            ViewMode::Programmer => 840.0,
        };
        let factor = (w / BASE_CONTENT_WIDTH).min(h / base_h);
        Scale::new(factor)
    }

    /// Converte un `rpn_layout::scale::Rect` geometrico puro in un `NSRect` di AppKit/Foundation.
    #[inline]
    #[must_use]
    pub fn to_nsrect(r: Rect) -> NSRect {
        NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.width, r.height))
    }

    /// Calcola il rettangolo geometrico scalato per la specifica di un pulsante.
    #[inline]
    #[must_use]
    pub fn frame_per(spec: &ButtonSpec, scale: Scale) -> Rect {
        Rect::new(
            scale.apply(spec.x),
            scale.apply(spec.y),
            scale.apply(spec.width),
            scale.apply(spec.height),
        )
    }

    /// Restituisce la dimensione del font scalata per la dimensione base specificata.
    #[allow(dead_code)]
    #[inline]
    #[must_use]
    pub fn scaled_font_size(base_pt: f64, scale: Scale) -> f64 {
        scale.apply(base_pt)
    }

    /// Calcola il rettangolo geometrico scalato per una riga del display (X, Y, Z o T).
    #[must_use]
    pub fn display_row_frame(mode: ViewMode, row_idx: usize, scale: Scale) -> Rect {
        let display_width = if mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = mode.display_rows();
        let y = display_rows[row_idx.min(3)];
        Rect::new(
            scale.apply(16.0),
            scale.apply(y),
            scale.apply(display_width),
            scale.apply(31.0),
        )
    }

    /// Calcola il rettangolo geometrico scalato per l'etichetta identificativa di riga (X:, Y:, Z:, T:).
    #[must_use]
    pub fn display_label_frame(mode: ViewMode, row_idx: usize, scale: Scale) -> Rect {
        let display_rows = mode.display_rows();
        let y = display_rows[row_idx.min(3)];
        Rect::new(
            scale.apply(20.0),
            scale.apply(y),
            scale.apply(32.0),
            scale.apply(31.0),
        )
    }

    /// Calcola il rettangolo geometrico scalato per l'etichetta del contatore dello stack (`STACK: n`).
    #[must_use]
    pub fn stack_label_frame(mode: ViewMode, scale: Scale) -> Rect {
        let display_width = if mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = mode.display_rows();
        let y = display_rows[3] + 31.0 + 4.0;
        Rect::new(
            scale.apply(16.0),
            scale.apply(y),
            scale.apply(display_width - 20.0),
            scale.apply(18.0),
        )
    }

    /// Calcola il rettangolo geometrico scalato per l'etichetta dell'indicatore di memoria (`M`).
    #[must_use]
    pub fn memory_label_frame(mode: ViewMode, scale: Scale) -> Rect {
        let display_width = if mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = mode.display_rows();
        let y = display_rows[3] + 31.0 + 4.0;
        Rect::new(
            scale.apply(16.0),
            scale.apply(y),
            scale.apply(display_width),
            scale.apply(18.0),
        )
    }

    /// Calcola il rettangolo geometrico scalato per l'etichetta dell'indicatore di formato (es. `FIX 2`).
    #[must_use]
    pub fn format_label_frame(mode: ViewMode, scale: Scale) -> Rect {
        let display_width = if mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = mode.display_rows();
        let y = display_rows[3] + 31.0 + 4.0;
        Rect::new(
            scale.apply(16.0),
            scale.apply(y),
            scale.apply(display_width - 100.0),
            scale.apply(18.0),
        )
    }

    /// Calcola il rettangolo geometrico scalato per l'etichetta della fascia del messaggio d'errore.
    #[must_use]
    pub fn error_label_frame(mode: ViewMode, scale: Scale) -> Rect {
        let display_width = if mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = mode.display_rows();
        let y = display_rows[3] + 31.0 + 4.0;
        Rect::new(
            scale.apply(16.0),
            scale.apply(y),
            scale.apply(display_width),
            scale.apply(ERROR_NOTICE_BOX_HEIGHT as f64),
        )
    }

    /// Calcola il rettangolo geometrico scalato per uno dei separatori orizzontali del display.
    #[must_use]
    pub fn separator_frame(mode: ViewMode, sep_idx: usize, scale: Scale) -> Rect {
        let display_width = if mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_base_y = mode.display_base_y();
        let sep_y = display_base_y + (sep_idx + 1) as f64 * 31.0;
        Rect::new(
            scale.apply(16.0),
            scale.apply(sep_y),
            scale.apply(display_width),
            scale.apply(1.0).max(1.0),
        )
    }

    /// Configura l'aspect ratio e i limiti minimo/massimo di dimensione della finestra per la vista specificata.
    pub fn update_window_aspect_and_limits(window: &NSWindow, mode: ViewMode) {
        let base_h = match mode {
            ViewMode::Standard => 660.0,
            ViewMode::Scientific => 780.0,
            ViewMode::Programmer => 840.0,
        };
        window.setContentAspectRatio(NSSize::new(BASE_CONTENT_WIDTH, base_h));
        let min_s = Scale::MIN;
        let max_s = Scale::MAX;
        window.setContentMinSize(NSSize::new(BASE_CONTENT_WIDTH * min_s, base_h * min_s));
        window.setContentMaxSize(NSSize::new(BASE_CONTENT_WIDTH * max_s, base_h * max_s));
    }

    /// Misura la larghezza renderizzata di una stringa con NSFont di dimensione specificata.
    #[cfg(test)]
    #[must_use]
    pub fn measure_text_width(text: &str, font_size: f64) -> f64 {
        let text_ns = NSString::from_str(text);
        let len = text_ns.length();
        let attr =
            NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &text_ns);
        let font = NSFont::systemFontOfSize(font_size);
        unsafe {
            attr.addAttribute_value_range(NSFontAttributeName, &font, NSRange::new(0, len));
        }
        attr.size().width
    }

    /// Larghezza misurata del testo più lungo del commutatore («Prog») con font 11 pt.
    #[cfg(test)]
    #[must_use]
    pub fn measured_prog_width() -> f64 {
        measure_text_width("Prog", TOGGLE_BUTTON_FONT_SIZE)
    }

    /// Larghezza misurata del testo «Grad» con font 11 pt.
    #[cfg(test)]
    #[allow(dead_code)]
    #[must_use]
    pub fn measured_grad_width() -> f64 {
        measure_text_width("Grad", TOGGLE_BUTTON_FONT_SIZE)
    }

    /// Larghezza del pulsante commutatore vista calcolata dinamicamente sulla larghezza di «Prog» più margine.
    #[cfg(test)]
    #[must_use]
    pub fn toggle_button_width() -> f64 {
        (measured_prog_width() + TOGGLE_BUTTON_MARGIN).ceil()
    }

    /// Verifica se l'apparenza specificata è scura (DarkAqua o variante VibrantDark).
    #[must_use]
    pub fn is_dark_appearance(appearance: &NSAppearance) -> bool {
        appearance.name().to_string().contains("Dark")
    }

    /// Colore giallo sRGB fisso (`#ffcc00` da rpn_layout::design::SECOND_BUTTON_REST_BG) per il tasto `2º`.
    /// Rimane sempre giallo brillante anche quando la finestra perde il focus.
    #[must_use]
    pub fn second_button_color() -> Retained<NSColor> {
        let (r, g, b) = SECOND_BUTTON_REST_BG.to_srgb_f64();
        NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
    }

    /// Colore scuro di sistema personalizzato `#1e1e1e` per il tasto `2º` (variante scura).
    #[must_use]
    pub fn second_button_dark_color() -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            DARK_SECOND_RED,
            DARK_SECOND_GREEN,
            DARK_SECOND_BLUE,
            1.0,
        )
    }

    /// Colore per lo stato attivo del tasto `2º` sotto apparenza chiara (variante chiara `#424242`).
    #[must_use]
    pub fn second_button_light_active_color() -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            LIGHT_SECOND_ACTIVE_RED,
            LIGHT_SECOND_ACTIVE_GREEN,
            LIGHT_SECOND_ACTIVE_BLUE,
            1.0,
        )
    }

    /// Risolve il colore del bezel per il tasto `2º` attivo data un'apparenza:
    /// - se l'apparenza è scura, restituisce la variante scura `#1e1e1e`;
    /// - se l'apparenza è chiara, restituisce la variante chiara `#424242`.
    #[must_use]
    pub fn second_button_active_color_for_appearance(
        appearance: &NSAppearance,
    ) -> Retained<NSColor> {
        if is_dark_appearance(appearance) {
            second_button_dark_color()
        } else {
            second_button_light_active_color()
        }
    }

    /// Colore per il testo della funzione secondaria sotto apparenza chiara (`#856900`).
    #[must_use]
    pub fn second_label_light_color() -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(
            LIGHT_SECOND_LABEL_RED,
            LIGHT_SECOND_LABEL_GREEN,
            LIGHT_SECOND_LABEL_BLUE,
            1.0,
        )
    }

    /// Colore per il testo della funzione secondaria sotto apparenza scura (`systemYellowColor`).
    #[must_use]
    pub fn second_label_dark_color() -> Retained<NSColor> {
        NSColor::systemYellowColor()
    }

    /// Risolve il colore di base per il testo della funzione secondaria data un'apparenza:
    /// - se l'apparenza è scura, restituisce `systemYellowColor`;
    /// - se l'apparenza è chiara, restituisce la variante ocra scura `#856900`.
    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn second_label_color_for_appearance(appearance: &NSAppearance) -> Retained<NSColor> {
        if is_dark_appearance(appearance) {
            second_label_dark_color()
        } else {
            second_label_light_color()
        }
    }

    /// Crea il titolo attribuito per il tasto `2º`:
    /// - a riposo (`is_active == false`): testo scuro `#1e1e1e` su sfondo giallo;
    /// - attivo (`is_active == true`): testo giallo `#f7d51d` su sfondo bezel attivo.
    #[must_use]
    pub fn second_button_attributed_title(is_active: bool) -> Retained<NSAttributedString> {
        let title_ns = NSString::from_str("2º");
        let len = title_ns.length();
        let attr = NSMutableAttributedString::initWithString(
            NSMutableAttributedString::alloc(),
            &title_ns,
        );
        let font = NSFont::boldSystemFontOfSize(13.0);
        let color = if is_active {
            second_button_color()
        } else {
            second_button_dark_color()
        };
        let para = NSMutableParagraphStyle::new();
        para.setAlignment(NSTextAlignment::Center);

        unsafe {
            let full_range = NSRange::new(0, len);
            attr.addAttribute_value_range(NSFontAttributeName, &font, full_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &color, full_range);
            attr.addAttribute_value_range(NSParagraphStyleAttributeName, &para, full_range);
        }

        Retained::into_super(attr)
    }

    /// Aggiorna l'aspetto visivo del tasto `2º`:
    /// - a riposo: bezel giallo `#f7d51d`, testo scuro `#1e1e1e`;
    /// - attivo: inversione con bezel risolto per l'apparenza corrente (variante scura `#1e1e1e` o chiara `#424242`),
    ///   e testo giallo `#f7d51d`.
    pub fn update_second_button_appearance(button: &NSButton, is_active: bool) {
        let (bezel, attr_title) = if is_active {
            let eff = button.effectiveAppearance();
            let active_color = second_button_active_color_for_appearance(&eff);
            (active_color, second_button_attributed_title(true))
        } else {
            (second_button_color(), second_button_attributed_title(false))
        };
        button.setBezelColor(Some(&bezel));
        button.setAttributedTitle(&attr_title);
        if let Some(key) = button.downcast_ref::<RpnKeyButton>() {
            let eff = button.effectiveAppearance();
            let app = if is_dark_appearance(&eff) {
                ThemeAppearance::Dark
            } else {
                ThemeAppearance::Light
            };
            let state = if is_active {
                KeyVisualState::Active
            } else {
                KeyVisualState::Rest
            };
            key.ivars().style.set(role_style(key.role(), app, state));
            // NON si ridipinge qui lo sfondo: chi arma il 2º lo fa passando dal lampo, e
            // ridipingere adesso cancellerebbe il lampo stesso (difeso da
            // test_tutte_le_scorciatoie_accendono_il_lampo_in_tutte_le_viste). Il disarmo ha il
            // suo ridipinto in disarm_second_function (fase 9m2h).
            if let Some(layer) = key.layer() {
                let style = key.style();
                if let Some(bordo) = style.border {
                    layer.setBorderWidth(style.border_width as f64);
                    layer.setBorderColor(Some(&key_color(bordo).CGColor()));
                } else {
                    layer.setBorderWidth(0.0);
                }
            }
        }
    }

    /// Crea il titolo attribuito per il tasto dell'angolo che mostra tutti e tre gli stati (`deg`, `rad`, `grad`),
    /// con quello attivo evidenziato in grassetto e contrasto.
    /// In modalità non scientifica (Standard o Programmatore) l'intero tasto assume tonalità grigia,
    /// pur mantenendo lo stato attivo distinguibile e il tasto pienamente funzionante.
    #[must_use]
    pub fn angle_button_attributed_title(
        view: ViewMode,
        mode: AngleMode,
        is_dark: bool,
    ) -> Retained<NSAttributedString> {
        // Mostra SOLO la modalita' corrente (DEG, RAD, GRAD), come fa gia' la GTK: le tre
        // parole insieme non entravano nel tasto a una misura leggibile, e rimpicciolirle
        // per farle stare era peggio del problema. Indicazione di Stefano, 8/12/2026.
        let text = angle_button_title(mode);
        let text_ns = NSString::from_str(text);
        let len = text_ns.length();
        let attr =
            NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &text_ns);
        // La misura viene dalla tavola: era fissata a 9.5 e il testo, piu' largo del tasto,
        // veniva tagliato da AppKit con i puntini di sospensione.
        // Una sola modalita' mostrata: il grassetto non serve piu' a distinguere la voce
        // attiva fra tre.
        let normal_font = NSFont::systemFontOfSize(ANGLE_BUTTON_FONT_SIZE);
        let para = NSMutableParagraphStyle::new();
        para.setAlignment(NSTextAlignment::Center);

        let is_sci = view == ViewMode::Scientific;
        let text_color = if is_sci {
            if is_dark {
                NSColor::whiteColor()
            } else {
                NSColor::blackColor()
            }
        } else {
            // Grigio (solo il colore) quando la modalità non è scientifica, ma funzionante
            NSColor::colorWithSRGBRed_green_blue_alpha(0.557, 0.557, 0.576, 1.0)
        };

        unsafe {
            let full_range = NSRange::new(0, len);
            attr.addAttribute_value_range(NSFontAttributeName, &normal_font, full_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &text_color, full_range);
            attr.addAttribute_value_range(NSParagraphStyleAttributeName, &para, full_range);
        }

        Retained::into_super(attr)
    }

    /// Aggiorna l'aspetto visivo del tasto dell'angolo.
    pub fn update_angle_button_appearance(
        button: &NSButton,
        view: ViewMode,
        mode: AngleMode,
        is_dark: bool,
    ) {
        let attr = angle_button_attributed_title(view, mode, is_dark);
        button.setAttributedTitle(&attr);
        let spec = angle_button_spec_for_mode(view, mode);
        button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
    }

    pub const PREF_KEY_VIEW_MODE: &str = "view_mode";
    pub const PREF_KEY_ANGLE_MODE: &str = "angle_mode";
    pub const PREF_KEY_PROGRAMMER_BASE: &str = "programmer_base";
    pub const PREF_KEY_DISPLAY_FORMAT: &str = "display_format";
    pub const PREF_KEY_DISPLAY_DECIMALS: &str = "display_decimals";
    pub const PREF_KEY_DISPLAY_MAX_DENOMINATOR: &str = "display_max_denominator";
    pub const PREF_KEY_SCALE: &str = "scale";
    pub const PREF_KEY_REGISTERS: &str = "registers";
    pub const PREF_KEY_REGISTER_PREFIX: &str = "register_";

    #[must_use]
    pub const fn display_format_as_str(format: DisplayFormat) -> &'static str {
        match format {
            DisplayFormat::Norm => "norm",
            DisplayFormat::Fix => "fix",
            DisplayFormat::Sci => "sci",
            DisplayFormat::Eng => "eng",
            DisplayFormat::Frac => "frac",
        }
    }

    #[must_use]
    pub fn display_format_from_str_lossy(s: &str) -> DisplayFormat {
        match s.trim().to_ascii_lowercase().as_str() {
            "fix" => DisplayFormat::Fix,
            "sci" => DisplayFormat::Sci,
            "eng" => DisplayFormat::Eng,
            "frac" => DisplayFormat::Frac,
            _ => DisplayFormat::Norm,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    #[must_use]
    pub fn display_style_from_str_lossy(s: &str) -> DisplayStyle {
        let mut tokens: Vec<&str> = s.split_whitespace().collect();
        if tokens.is_empty() {
            return DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            };
        }
        if tokens[0].eq_ignore_ascii_case("format")
            || tokens[0].eq_ignore_ascii_case("display_format")
        {
            tokens.remove(0);
        }
        if tokens.is_empty() {
            return DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            };
        }
        let (fmt, has_fmt) = match tokens[0].trim().to_ascii_lowercase().as_str() {
            "norm" => (DisplayFormat::Norm, true),
            "fix" => (DisplayFormat::Fix, true),
            "sci" => (DisplayFormat::Sci, true),
            "eng" => (DisplayFormat::Eng, true),
            "frac" => (DisplayFormat::Frac, true),
            _ => (DisplayFormat::Norm, false),
        };
        if !has_fmt {
            return DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            };
        }
        if fmt == DisplayFormat::Frac {
            if tokens.len() > 1 {
                let den_idx = if tokens.len() >= 3
                    && [10, 100, 1000, 10000].contains(&tokens[2].parse::<u16>().unwrap_or(0))
                {
                    2
                } else {
                    1
                };
                match tokens[den_idx].parse::<u16>() {
                    Ok(d) if [10, 100, 1000, 10000].contains(&d) => DisplayStyle {
                        format: DisplayFormat::Frac,
                        decimals: 4,
                        max_denominator: d,
                    },
                    _ => DisplayStyle {
                        format: DisplayFormat::Norm,
                        decimals: 4,
                        max_denominator: 1000,
                    },
                }
            } else {
                DisplayStyle {
                    format: DisplayFormat::Frac,
                    decimals: 4,
                    max_denominator: 1000,
                }
            }
        } else if tokens.len() > 1 {
            match tokens[1].parse::<u8>() {
                Ok(d) if d <= 9 => {
                    let max_den = if tokens.len() > 2 {
                        tokens[2]
                            .parse::<u16>()
                            .ok()
                            .filter(|d| [10, 100, 1000, 10000].contains(d))
                            .unwrap_or(1000)
                    } else {
                        1000
                    };
                    DisplayStyle {
                        format: fmt,
                        decimals: d,
                        max_denominator: max_den,
                    }
                }
                _ => DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                },
            }
        } else {
            DisplayStyle {
                format: fmt,
                decimals: 4,
                max_denominator: 1000,
            }
        }
    }

    /// Restituisce il nome della suite `NSUserDefaults` isolata per il thread corrente.
    /// Il formato è `it.smanelli.rpn.tests.<id del thread>`, garantendo che due test
    /// in parallelo non possano mai condividere lo stesso archivio.
    #[cfg(test)]
    #[must_use]
    pub fn test_suite_name() -> String {
        let thread_id = std::thread::current().id();
        let id_str = format!("{thread_id:?}");
        let digits: String = id_str.chars().filter(|c| c.is_ascii_digit()).collect();
        let id = if digits.is_empty() {
            let clean: String = id_str.chars().filter(|c| c.is_alphanumeric()).collect();
            if clean.is_empty() {
                "default".to_string()
            } else {
                clean
            }
        } else {
            digits
        };
        format!("it.smanelli.rpn.tests.{id}")
    }

    /// Restituisce l'archivio `NSUserDefaults` da utilizzare:
    /// - In produzione (`#[cfg(not(test))]`): `NSUserDefaults::standardUserDefaults()`,
    ///   mantenendo esattamente l'accesso globale dell'applicazione;
    /// - Nei test (`#[cfg(test)]`): una suite dedicata e isolata per ciascun thread
    ///   (`it.smanelli.rpn.tests.<id del thread>`), garantendo che test concorrenti
    ///   non possano interferire reciprocamente né alterare le preferenze reali dell'utente.
    #[must_use]
    pub fn prefs_store() -> Retained<NSUserDefaults> {
        #[cfg(not(test))]
        {
            NSUserDefaults::standardUserDefaults()
        }
        #[cfg(test)]
        {
            let suite_ns = NSString::from_str(&test_suite_name());
            NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&suite_ns))
                .expect("impossibile inizializzare suite NSUserDefaults di test")
        }
    }

    /// Salva la modalità della vista in `NSUserDefaults`.
    pub fn save_pref_view_mode(mode: ViewMode) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_VIEW_MODE);
        let val = NSString::from_str(mode.as_str());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la modalità della vista da `NSUserDefaults` con fallback sicuro a `Standard`.
    #[must_use]
    pub fn load_pref_view_mode() -> ViewMode {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_VIEW_MODE);
        defaults.stringForKey(&key).map_or(ViewMode::Standard, |s| {
            ViewMode::from_str_lossy(&s.to_string())
        })
    }

    /// Salva l'unità di misura degli angoli in `NSUserDefaults`.
    pub fn save_pref_angle_mode(mode: AngleMode) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_ANGLE_MODE);
        let val = NSString::from_str(angle_mode_as_str(mode));
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge l'unità di misura degli angoli da `NSUserDefaults` con fallback sicuro a `Deg`.
    #[must_use]
    pub fn load_pref_angle_mode() -> AngleMode {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_ANGLE_MODE);
        defaults.stringForKey(&key).map_or(AngleMode::Deg, |s| {
            angle_mode_from_str_lossy(&s.to_string())
        })
    }

    /// Salva la base di calcolo della vista programmatore in `NSUserDefaults`.
    pub fn save_pref_programmer_base(base: Base) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_PROGRAMMER_BASE);
        let val = NSString::from_str(base_as_str(base));
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la base della vista programmatore da `NSUserDefaults` con fallback sicuro a `Hex`.
    #[must_use]
    pub fn load_pref_programmer_base() -> Base {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_PROGRAMMER_BASE);
        defaults
            .stringForKey(&key)
            .map_or(Base::Hex, |s| base_from_str_lossy(&s.to_string()))
    }

    /// Salva lo stile di visualizzazione (formato, decimali e denominatore massimo) in `NSUserDefaults`.
    pub fn save_pref_display_style(style: DisplayStyle) {
        let defaults = prefs_store();
        let key_fmt = NSString::from_str(PREF_KEY_DISPLAY_FORMAT);
        let val_fmt = NSString::from_str(display_format_as_str(style.format));
        let key_dec = NSString::from_str(PREF_KEY_DISPLAY_DECIMALS);
        let val_dec = NSString::from_str(&style.decimals.to_string());
        let key_den = NSString::from_str(PREF_KEY_DISPLAY_MAX_DENOMINATOR);
        let val_den = NSString::from_str(&style.max_denominator.to_string());
        unsafe {
            defaults.setObject_forKey(Some(&val_fmt), &key_fmt);
            defaults.setObject_forKey(Some(&val_dec), &key_dec);
            defaults.setObject_forKey(Some(&val_den), &key_den);
        }
    }

    /// Rilegge lo stile di visualizzazione da `NSUserDefaults` con fallback a `Norm 4 1000`.
    #[must_use]
    pub fn load_pref_display_style() -> DisplayStyle {
        let defaults = prefs_store();
        let key_fmt = NSString::from_str(PREF_KEY_DISPLAY_FORMAT);
        let key_dec = NSString::from_str(PREF_KEY_DISPLAY_DECIMALS);
        let key_den = NSString::from_str(PREF_KEY_DISPLAY_MAX_DENOMINATOR);

        let format = defaults
            .stringForKey(&key_fmt)
            .map_or(DisplayFormat::Norm, |s| {
                display_format_from_str_lossy(&s.to_string())
            });

        let decimals = defaults.stringForKey(&key_dec).map_or(4, |s| {
            s.to_string()
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|&d| d <= 9)
                .unwrap_or(4)
        });

        let max_denominator = defaults.stringForKey(&key_den).map_or(1000, |s| {
            s.to_string()
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|&d| [10, 100, 1000, 10000].contains(&d))
                .unwrap_or(1000)
        });

        DisplayStyle {
            format,
            decimals,
            max_denominator,
        }
    }

    /// Salva i dieci registri di memoria in `NSUserDefaults`.
    pub fn save_pref_registers(registers: [Value; 10]) {
        let defaults = prefs_store();
        for (i, val) in registers.iter().enumerate() {
            let key = NSString::from_str(&format!("{PREF_KEY_REGISTER_PREFIX}{i}"));
            let val_str = NSString::from_str(&format_register_value(val));
            unsafe { defaults.setObject_forKey(Some(&val_str), &key) };
        }
    }

    /// Rilegge i dieci registri di memoria da `NSUserDefaults` con fallback sicuro a `Real(0.0)`.
    #[must_use]
    pub fn load_pref_registers() -> [Value; 10] {
        let defaults = prefs_store();
        let mut registers = [Value::Real(0.0); 10];
        let key_all = NSString::from_str(PREF_KEY_REGISTERS);
        if let Some(all_str) = defaults.stringForKey(&key_all) {
            for (i, token) in all_str.to_string().split_whitespace().enumerate() {
                if i < registers.len() {
                    registers[i] = parse_register_value(token);
                }
            }
        }
        for (i, reg) in registers.iter_mut().enumerate() {
            let key = NSString::from_str(&format!("{PREF_KEY_REGISTER_PREFIX}{i}"));
            if let Some(ns_str) = defaults.stringForKey(&key) {
                *reg = parse_register_value(&ns_str.to_string());
            }
        }
        registers
    }

    /// Modalità di aspetto dell'applicazione (Sistema -> Chiaro -> Scuro).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum AppearanceMode {
        #[default]
        System,
        Light,
        Dark,
    }

    impl AppearanceMode {
        #[must_use]
        pub fn cycle(self) -> Self {
            match self {
                Self::System => Self::Light,
                Self::Light => Self::Dark,
                Self::Dark => Self::System,
            }
        }

        #[must_use]
        pub const fn as_str(self) -> &'static str {
            match self {
                Self::System => "system",
                Self::Light => "light",
                Self::Dark => "dark",
            }
        }

        #[must_use]
        pub fn from_str_lossy(s: &str) -> Self {
            match s.trim().to_ascii_lowercase().as_str() {
                "light" | "chiaro" => Self::Light,
                "dark" | "scuro" => Self::Dark,
                _ => Self::System,
            }
        }

        #[must_use]
        pub const fn menu_title(self) -> &'static str {
            match self {
                Self::System => "Aspetto: Sistema",
                Self::Light => "Aspetto: Chiaro",
                Self::Dark => "Aspetto: Scuro",
            }
        }
    }

    pub const PREF_KEY_APPEARANCE: &str = "appearance";

    /// Salva la modalità dell'aspetto in `NSUserDefaults`.
    pub fn save_pref_appearance(mode: AppearanceMode) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_APPEARANCE);
        let val = NSString::from_str(mode.as_str());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge la modalità dell'aspetto da `NSUserDefaults` con fallback sicuro a `System`.
    #[must_use]
    pub fn load_pref_appearance() -> AppearanceMode {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_APPEARANCE);
        defaults
            .stringForKey(&key)
            .map_or(AppearanceMode::System, |s| {
                AppearanceMode::from_str_lossy(&s.to_string())
            })
    }

    /// Salva il fattore di scala in `NSUserDefaults`.
    pub fn save_pref_scale(scale: f64) {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_SCALE);
        let val = NSString::from_str(&Scale::new(scale).factor().to_string());
        unsafe { defaults.setObject_forKey(Some(&val), &key) };
    }

    /// Rilegge il fattore di scala da `NSUserDefaults` con fallback sicuro a 1.0 (e clamping con Scale::new).
    #[must_use]
    pub fn load_pref_scale() -> f64 {
        let defaults = prefs_store();
        let key = NSString::from_str(PREF_KEY_SCALE);
        defaults.stringForKey(&key).map_or(1.0, |s| {
            s.to_string()
                .trim()
                .parse::<f64>()
                .map(|f| Scale::new(f).factor())
                .unwrap_or(1.0)
        })
    }

    /// Applica l'aspetto specificato all'applicazione:
    /// - `System`: `setAppearance(None)` (segui il tema di macOS)
    /// - `Light`: `appearanceNamed(NSAppearanceNameAqua)`
    /// - `Dark`: `appearanceNamed(NSAppearanceNameDarkAqua)`
    pub fn apply_appearance(app: &NSApplication, mode: AppearanceMode) {
        match mode {
            AppearanceMode::System => {
                app.setAppearance(None);
            }
            AppearanceMode::Light => {
                let app_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameAqua) };
                app.setAppearance(app_aqua.as_deref());
            }
            AppearanceMode::Dark => {
                let app_dark = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) };
                app.setAppearance(app_dark.as_deref());
            }
        }
    }

    /// Stato di attesa per i comandi con argomento (STO, STO+op e RCL).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingState {
        None,
        Store,
        StoreOp(Op),
        Recall,
    }

    /// Esito della pressione di un tasto durante l'attesa di un registro.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingOutcome {
        Execute(Command),
        CancelAndClear,
        CancelAndIgnore,
        Continue,
    }

    impl PendingState {
        /// Gestisce un'azione durante l'attesa del registro.
        #[must_use]
        pub fn handle_key(self, action: &str) -> Option<(PendingOutcome, PendingState)> {
            match self {
                PendingState::None => None,
                PendingState::Store => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::Store(reg)),
                            PendingState::None,
                        ))
                    }
                    "+" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Add))),
                    "-" | "−" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Sub))),
                    "*" | "×" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Mul))),
                    "/" | "÷" => Some((PendingOutcome::Continue, PendingState::StoreOp(Op::Div))),
                    "C" | "Clear" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                    _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
                },
                PendingState::StoreOp(op) => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::StoreOp { op, register: reg }),
                            PendingState::None,
                        ))
                    }
                    "C" | "Clear" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                    _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
                },
                PendingState::Recall => match action {
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        let reg = (action.as_bytes()[0] - b'0') as usize;
                        Some((
                            PendingOutcome::Execute(Command::Recall(reg)),
                            PendingState::None,
                        ))
                    }
                    "C" | "Clear" => Some((PendingOutcome::CancelAndClear, PendingState::None)),
                    _ => Some((PendingOutcome::CancelAndIgnore, PendingState::None)),
                },
            }
        }
    }

    /// Crea il titolo attribuito a due righe per un tasto scientifico con il fattore di scala specificato:
    /// funzione livello 2 (14 pt * scale, giallo a contrasto garantito WCAG AA, sopra) e funzione livello 1 (21 pt * scale, sotto).
    #[must_use]
    pub fn make_scientific_attributed_title_scaled(
        top_text: &str,
        bot_text: &str,
        is_second: bool,
        is_dark: bool,
        scale: Scale,
    ) -> Retained<NSAttributedString> {
        let top_ns = NSString::from_str(top_text);
        let bot_ns = NSString::from_str(bot_text);
        let top_len = top_ns.length();
        let bot_len = bot_ns.length();

        let full_text = format!("{top_text}\n{bot_text}");
        let full_ns = NSString::from_str(&full_text);

        let attr =
            NSMutableAttributedString::initWithString(NSMutableAttributedString::alloc(), &full_ns);

        let para = NSMutableParagraphStyle::new();
        para.setAlignment(NSTextAlignment::Center);
        para.setLineBreakMode(NSLineBreakMode::ByWordWrapping);

        let full_range = NSRange::new(0, top_len + 1 + bot_len);
        let top_range = NSRange::new(0, top_len);
        let bot_range = NSRange::new(top_len + 1, bot_len);

        let top_font_size = scale.apply(FONT_SIZE_DUAL_SECONDARY as f64);
        let bot_font_size = scale.apply(FONT_SIZE_DUAL_PRIMARY as f64);

        let (font_top, color_top, font_bot, color_bot) = if is_second {
            let ft = NSFont::boldSystemFontOfSize(top_font_size);
            let ct = if is_dark {
                second_label_dark_color()
            } else {
                second_label_light_color()
            };
            let fb = NSFont::systemFontOfSize(bot_font_size);
            let cb = NSColor::labelColor().colorWithAlphaComponent(0.45);
            (ft, ct, fb, cb)
        } else {
            let ft = NSFont::systemFontOfSize(top_font_size);
            let ct = if is_dark {
                second_label_dark_color().colorWithAlphaComponent(DARK_SECOND_REST_ALPHA)
            } else {
                second_label_light_color().colorWithAlphaComponent(LIGHT_SECOND_REST_ALPHA)
            };
            let fb = NSFont::systemFontOfSize(bot_font_size);
            let cb = NSColor::labelColor();
            (ft, ct, fb, cb)
        };

        unsafe {
            attr.addAttribute_value_range(NSParagraphStyleAttributeName, &para, full_range);
            attr.addAttribute_value_range(NSFontAttributeName, &font_top, top_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &color_top, top_range);
            attr.addAttribute_value_range(NSFontAttributeName, &font_bot, bot_range);
            attr.addAttribute_value_range(NSForegroundColorAttributeName, &color_bot, bot_range);
        }

        Retained::into_super(attr)
    }

    /// Crea il titolo attribuito a due righe per un tasto scientifico:
    /// funzione livello 2 (14 pt, giallo a contrasto garantito WCAG AA, sopra) e funzione livello 1 (21 pt, sotto).
    /// Lo scambio di enfasi (colore e peso) dipende da `is_second`:
    /// - `is_second == false`: livello 1 a colore pieno, livello 2 giallo di sistema attenuato (~70% opacità in scuro, 100% in chiaro per contrasto >= 4.5);
    /// - `is_second == true`: livello 2 giallo di sistema/ocra scuro pieno e in grassetto, livello 1 attenuato (~45% opacità).
    #[allow(dead_code)]
    #[must_use]
    pub fn make_scientific_attributed_title(
        top_text: &str,
        bot_text: &str,
        is_second: bool,
        is_dark: bool,
    ) -> Retained<NSAttributedString> {
        make_scientific_attributed_title_scaled(top_text, bot_text, is_second, is_dark, Scale::ONE)
    }

    /// Crea il titolo attribuito a due righe per un tasto scientifico risolvendo l'apparenza e la scala specificate.
    #[must_use]
    pub fn make_scientific_attributed_title_for_appearance_scaled(
        top_text: &str,
        bot_text: &str,
        is_second: bool,
        appearance: &NSAppearance,
        scale: Scale,
    ) -> Retained<NSAttributedString> {
        make_scientific_attributed_title_scaled(
            top_text,
            bot_text,
            is_second,
            is_dark_appearance(appearance),
            scale,
        )
    }

    /// Crea il titolo attribuito a due righe per un tasto scientifico risolvendo l'apparenza specificata.
    #[must_use]
    pub fn make_scientific_attributed_title_for_appearance(
        top_text: &str,
        bot_text: &str,
        is_second: bool,
        appearance: &NSAppearance,
    ) -> Retained<NSAttributedString> {
        make_scientific_attributed_title_for_appearance_scaled(
            top_text,
            bot_text,
            is_second,
            appearance,
            Scale::ONE,
        )
    }

    /// Riferimenti alle voci del menu Formato numerico per aggiornare le spunte.
    #[derive(Debug)]
    pub struct FormatMenuItems {
        pub norm: Retained<NSMenuItem>,
        pub fix: Retained<NSMenuItem>,
        pub sci: Retained<NSMenuItem>,
        pub eng: Retained<NSMenuItem>,
        pub frac: Retained<NSMenuItem>,
        pub decimals: [Retained<NSMenuItem>; 10],
        pub denominators: Vec<Retained<NSMenuItem>>,
    }

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnController`.
    ///
    /// Lo stato è racchiuso in `RefCell` perché le action arrivano tramite riferimento condiviso `&self`.
    pub(crate) struct ControllerIvars {
        pub(crate) engine: RefCell<Engine>,
        pub(crate) buffer: RefCell<String>,
        pub(crate) pending: RefCell<PendingState>,
        pub(crate) view_mode: RefCell<ViewMode>,
        pub(crate) second_function: RefCell<bool>,
        pub(crate) display_x: Retained<NSTextField>,
        pub(crate) display_y: Retained<NSTextField>,
        pub(crate) display_z: Retained<NSTextField>,
        pub(crate) display_t: Retained<NSTextField>,
        pub(crate) display_label_x: Retained<NSTextField>,
        pub(crate) display_label_y: Retained<NSTextField>,
        pub(crate) display_label_z: Retained<NSTextField>,
        pub(crate) display_label_t: Retained<NSTextField>,
        pub(crate) stack_label: Retained<NSTextField>,
        pub(crate) format_indicator_label: Retained<NSTextField>,
        pub(crate) memory_label: Retained<NSTextField>,
        pub(crate) error_label: Retained<NSTextField>,
        pub(crate) error_message: RefCell<Option<String>>,
        pub(crate) format_menu_items: RefCell<Option<FormatMenuItems>>,
        pub(crate) window: RefCell<Option<Retained<NSWindow>>>,
        pub(crate) toggle_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) second_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) angle_button: RefCell<Option<Retained<NSButton>>>,
        pub(crate) scientific_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) keypad_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) capsule_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) memory_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) separators: RefCell<Vec<Retained<NSBox>>>,
        pub(crate) programmer_hex_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) programmer_bit_op_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) programmer_base_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) programmer_bit_buttons: RefCell<Vec<Retained<NSButton>>>,
        pub(crate) view_mode_menu_item: RefCell<Option<Retained<NSMenuItem>>>,
        pub(crate) scale: RefCell<Scale>,
        pub(crate) appearance_mode: RefCell<AppearanceMode>,
        pub(crate) appearance_menu_item: RefCell<Option<Retained<NSMenuItem>>>,
    }

    define_class!(
        // SAFETY:
        // - `NSObject` non impone requisiti di sottoclasse non rispettati.
        // - `RpnController` non implementa `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnController"]
        #[ivars = ControllerIvars]
        pub(crate) struct RpnController;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnController {}

        // SAFETY: `NSApplicationDelegate` non ha requisiti di sicurezza particolari.
        unsafe impl NSApplicationDelegate for RpnController {
            #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
            fn application_should_terminate_after_last_window_closed(
                &self,
                _sender: &NSApplication,
            ) -> bool {
                true
            }
        }

        // SAFETY: `NSWindowDelegate` non ha requisiti di sicurezza particolari.
        unsafe impl NSWindowDelegate for RpnController {
            #[unsafe(method(windowDidResize:))]
            fn window_did_resize(&self, _notification: &NSNotification) {
                self.handle_window_resize();
            }

            #[unsafe(method(windowDidEndLiveResize:))]
            fn window_did_end_live_resize(&self, _notification: &NSNotification) {
                self.handle_window_end_live_resize();
            }
        }

        impl RpnController {
            /// Action per tutti i pulsanti operativi standard (tastierino, capsule, bit op).
            #[unsafe(method(pressed:))]
            fn pressed(&self, sender: &NSButton) {
                let tag = sender.tag() as usize;
                if tag < SCI_SLOTS.len() && sender.action() == Some(sel!(pressedSci:)) {
                    let is_second = *self.ivars().second_function.borrow();
                    if let Some(action) = scientific_action_for_slot(tag, is_second) {
                        self.handle_action(action);
                        return;
                    }
                }
                if let Some(key) = sender.downcast_ref::<RpnKeyButton>() {
                    self.handle_action(key.ivars().action);
                    return;
                }
                let title = sender.title().to_string();
                if tag == BACKSPACE_BUTTON_INDEX || title == "⌫" || title.contains('⌫') {
                    self.handle_action("⌫");
                    return;
                }
                if tag == DIGIT_1_BUTTON_INDEX || title == "1" || title.contains('1') {
                    self.handle_action("1");
                    return;
                }
                if tag == DIGIT_2_BUTTON_INDEX || title == "2" || title.contains('2') {
                    self.handle_action("2");
                    return;
                }
                self.handle_action(&title);
            }

            /// Action per i 12 tasti scientifici: risolve l'azione dallo slot e dal livello corrente, mai dal titolo.
            #[unsafe(method(pressedSci:))]
            fn pressed_sci_action(&self, sender: &NSButton) {
                let tag = sender.tag() as usize;
                let is_second = *self.ivars().second_function.borrow();
                if let Some(action) = scientific_action_for_slot(tag, is_second) {
                    self.handle_action(action);
                }
            }

            /// Action per i tasti esadecimali A-F.
            #[unsafe(method(pressedHex:))]
            fn pressed_hex_action(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                if title == "C" {
                    self.handle_action("C_hex");
                } else {
                    self.handle_action(&title);
                }
            }

            /// Action per i tasti di selezione base (HEX, DEC, OCT, BIN).
            #[unsafe(method(pressedBase:))]
            fn pressed_base_action(&self, sender: &NSButton) {
                let title = sender.title().to_string();
                self.handle_base_action(&title);
            }

            /// Action per i 64 bit della parola.
            #[unsafe(method(pressedBit:))]
            fn pressed_bit_action(&self, sender: &NSButton) {
                let bit = sender.tag() as u8;
                self.handle_bit_click(bit);
            }

            /// Action per commutare ciclicamente la vista (Standard -> Scientifica -> Programmatore -> Standard).
            #[unsafe(method(toggleView:))]
            fn toggle_view_action(&self, _sender: Option<&AnyObject>) {
                self.handle_action("toggle_view");
            }

            /// Action per commutare la vista (compatibilità con menu/selettori esistenti).
            #[unsafe(method(toggleScientific:))]
            fn toggle_scientific_action(&self, _sender: Option<&AnyObject>) {
                self.handle_action("toggle_view");
            }

            /// Action per commutare la seconda funzione (2º).
            #[unsafe(method(toggleSecondFunction:))]
            fn toggle_second_function_action(&self, _sender: Option<&AnyObject>) {
                self.handle_action("2º");
            }

            /// Action per commutare gradi e radianti (Deg / Rad).
            #[unsafe(method(toggleAngleMode:))]
            fn toggle_angle_mode_action(&self, _sender: Option<&AnyObject>) {
                self.handle_action("deg_rad_toggle");
            }

            /// Action per commutare ciclicamente l'aspetto (Sistema -> Chiaro -> Scuro -> Sistema).
            #[unsafe(method(toggleAppearance:))]
            fn toggle_appearance_action(&self, _sender: Option<&AnyObject>) {
                self.toggle_appearance();
            }

            /// Action per impostare il formato numerico Norm.
            #[unsafe(method(selectFormatNorm:))]
            fn select_format_norm_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_norm();
            }

            /// Action per impostare il formato numerico Fix.
            #[unsafe(method(selectFormatFix:))]
            fn select_format_fix_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_fix();
            }

            /// Action per impostare il formato numerico Sci.
            #[unsafe(method(selectFormatSci:))]
            fn select_format_sci_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_sci();
            }

            /// Action per impostare il formato numerico Eng.
            #[unsafe(method(selectFormatEng:))]
            fn select_format_eng_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_eng();
            }

            /// Action per impostare il formato numerico Frac.
            #[unsafe(method(selectFormatFrac:))]
            fn select_format_frac_action(&self, _sender: Option<&AnyObject>) {
                self.select_format_frac();
            }

            /// Action per impostare il denominatore massimo tramite tag del menu item.
            #[unsafe(method(selectDenominator:))]
            fn select_denominator_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    if tag > 0 {
                        self.select_denominator(tag as u16);
                    }
                }
            }

            /// Action per impostare i decimali tramite tag del menu item (0..=9).
            #[unsafe(method(selectDecimals:))]
            fn select_decimals_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    let d = (tag.max(0) as usize).min(9) as u8;
                    self.select_decimals(d);
                }
            }

            /// Action per la conversione gradi/ore in ore.minuti.secondi (→HMS).
            #[unsafe(method(convertToHms:))]
            fn convert_to_hms_action(&self, _sender: Option<&AnyObject>) {
                self.convert_to_hms();
            }

            /// Action per la conversione ore.minuti.secondi in ore/gradi decimali (→H).
            #[unsafe(method(convertToH:))]
            fn convert_to_h_action(&self, _sender: Option<&AnyObject>) {
                self.convert_to_h();
            }

            /// Action per applicare una conversione del catalogo tramite tag del menu item.
            #[unsafe(method(applyConversion:))]
            fn apply_conversion_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    if tag >= 0 && tag <= u16::MAX as isize {
                        self.apply_conversion(tag as u16);
                    }
                }
            }

            /// Action per inserire una costante del catalogo tramite tag del menu item.
            #[unsafe(method(applyConstant:))]
            fn apply_constant_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    if tag >= 0 && tag <= u16::MAX as isize {
                        self.apply_constant(tag as u16);
                    }
                }
            }
        }
    );

    /// Insieme dei riferimenti alle viste gestite per il ridimensionamento dinamico.
    pub struct AttachedViews {
        pub window: Option<Retained<NSWindow>>,
        pub toggle_button: Retained<NSButton>,
        pub second_button: Retained<NSButton>,
        pub angle_button: Retained<NSButton>,
        pub scientific_buttons: Vec<Retained<NSButton>>,
        pub keypad_buttons: Vec<Retained<NSButton>>,
        pub capsule_buttons: Vec<Retained<NSButton>>,
        pub memory_buttons: Vec<Retained<NSButton>>,
        pub separators: Vec<Retained<NSBox>>,
        pub programmer_hex_buttons: Vec<Retained<NSButton>>,
        pub programmer_bit_op_buttons: Vec<Retained<NSButton>>,
        pub programmer_base_buttons: Vec<Retained<NSButton>>,
        pub programmer_bit_buttons: Vec<Retained<NSButton>>,
        pub view_mode_menu_item: Option<Retained<NSMenuItem>>,
        pub appearance_menu_item: Option<Retained<NSMenuItem>>,
    }

    /// Calcola le quattro righe di testo per il display (X in basso, Y, Z, T sopra).
    ///
    /// Se il buffer non è vuoto, la riga X mostra il contenuto del buffer.
    /// Se il sollevamento è disabilitato (es. dopo ENTER o CLX), il valore digitato
    /// sostituirà la cima dello stack anziché impilarla; di conseguenza la vista
    /// dello stack viene spostata di un livello verso l'alto (Y = stack[len-2], ecc.),
    /// evitando di mostrare un livello duplicato prima che venga consolidato.
    #[must_use]
    pub fn compute_display_rows(
        engine: &Engine,
        buffer: &str,
        pending: PendingState,
    ) -> (String, String, String, String) {
        let stack = engine.stack();
        let len = stack.len();

        match pending {
            PendingState::Store => {
                let x = "STO _".to_string();
                let y = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::StoreOp(op) => {
                let sym = match op {
                    Op::Add => "+",
                    Op::Sub => "-",
                    Op::Mul => "*",
                    Op::Div => "/",
                    _ => "+",
                };
                let x = format!("STO{sym} _");
                let y = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::Recall => {
                let x = "RCL _".to_string();
                let y = if len >= 1 {
                    engine.format_value(&stack[len - 1])
                } else {
                    String::new()
                };
                let z = if len >= 2 {
                    engine.format_value(&stack[len - 2])
                } else {
                    String::new()
                };
                let t = if len >= 3 {
                    engine.format_value(&stack[len - 3])
                } else {
                    String::new()
                };
                (x, y, z, t)
            }
            PendingState::None => {
                let entry_disp = engine.entry_display();
                let effective_buf = entry_disp.as_deref().unwrap_or(buffer);
                if !effective_buf.is_empty() {
                    let x = effective_buf.to_string();
                    let (y, z, t) = if engine.lift_enabled() {
                        let y = if len >= 1 {
                            engine.format_value(&stack[len - 1])
                        } else {
                            String::new()
                        };
                        let z = if len >= 2 {
                            engine.format_value(&stack[len - 2])
                        } else {
                            String::new()
                        };
                        let t = if len >= 3 {
                            engine.format_value(&stack[len - 3])
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    } else {
                        let y = if len >= 2 {
                            engine.format_value(&stack[len - 2])
                        } else {
                            String::new()
                        };
                        let z = if len >= 3 {
                            engine.format_value(&stack[len - 3])
                        } else {
                            String::new()
                        };
                        let t = if len >= 4 {
                            engine.format_value(&stack[len - 4])
                        } else {
                            String::new()
                        };
                        (y, z, t)
                    };
                    (x, y, z, t)
                } else {
                    let x = if len >= 1 {
                        engine.format_value(&stack[len - 1])
                    } else {
                        String::new()
                    };
                    let y = if len >= 2 {
                        engine.format_value(&stack[len - 2])
                    } else {
                        String::new()
                    };
                    let z = if len >= 3 {
                        engine.format_value(&stack[len - 3])
                    } else {
                        String::new()
                    };
                    let t = if len >= 4 {
                        engine.format_value(&stack[len - 4])
                    } else {
                        String::new()
                    };
                    (x, y, z, t)
                }
            }
        }
    }

    /// Ivars di un tasto del tastierino: il ruolo e lo stile del suo aspetto a riposo.
    pub(crate) struct KeyButtonIvars {
        role: KeyRole,
        style: std::cell::Cell<KeyStyle>,
        /// L'azione che questo tasto esegue: serve a far lampeggiare il tasto giusto
        /// quando la stessa azione arriva da una scorciatoia di tastiera.
        action: &'static str,
        /// L'azione del livello 2º, per i tasti bivalenti (es. il tasto «sin» col 2º fa sin⁻¹).
        second_action: std::cell::Cell<Option<&'static str>>,
    }

    define_class!(
        // SAFETY:
        // - `NSButton` non impone requisiti di sottoclasse non rispettati.
        // - `RpnKeyButton` non implementa `Drop`.
        #[unsafe(super(NSButton))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnKeyButton"]
        #[ivars = KeyButtonIvars]
        pub(crate) struct RpnKeyButton;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnKeyButton {}

        impl RpnKeyButton {
            /// Alla pressione lo sfondo scende al colore «premuto» del ruolo, poi si lascia
            /// tracciare a `NSButton` (che al rilascio invia l'azione) e il lampo si spegne
            /// `KEY_PRESS_FLASH_MS` dopo.
            ///
            /// Perche' qui e non in `pressed:`: l'azione di un `NSButton` arriva al
            /// **rilascio**, quindi dipingere li' darebbe un lampo dopo il dito, non sotto.
            #[unsafe(method(mouseDown:))]
            fn mouse_down(&self, event: &NSEvent) {
                self.press_feedback();
                let _: () = unsafe { msg_send![super(self), mouseDown: event] };
                self.schedule_restore();
            }

            /// Riporta lo sfondo al colore di riposo del ruolo.
            #[unsafe(method(restoreKeyPress))]
            fn restore_key_press(&self) {
                self.release_feedback();
            }
        }
    );

    /// Converte un colore della tavolozza condivisa nel colore AppKit corrispondente.
    #[must_use]
    pub fn key_color(rgb: Rgb) -> Retained<NSColor> {
        let (r, g, b) = rgb.to_srgb_f64();
        NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
    }

    impl RpnKeyButton {
        /// Costruisce un tasto che si dipinge da solo col colore del suo ruolo, senza
        /// collegare titolo, target e azione: cosi' il disegno e il lampo di pressione
        /// si possono provare senza montare la finestra intera.
        pub fn bare(
            role: KeyRole,
            style: KeyStyle,
            action: &'static str,
            frame: NSRect,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(KeyButtonIvars {
                role,
                style: std::cell::Cell::new(style),
                action,
                second_action: std::cell::Cell::new(None),
            });
            let button: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
            button.apply_style();
            button
        }

        /// Costruisce un tasto del tastierino completo di titolo, target e azione.
        pub fn new_key(
            role: KeyRole,
            style: KeyStyle,
            tasto: &'static str,
            spec: &ButtonSpec,
            target: &RpnController,
            action: Sel,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let frame = NSRect::new(
                NSPoint::new(spec.x, spec.y),
                NSSize::new(spec.width, spec.height),
            );
            let button = Self::bare(role, style, tasto, frame, mtm);
            button.setTitle(&NSString::from_str(spec.title));
            unsafe {
                button.setTarget(Some(target));
                button.setAction(Some(action));
            }
            button.setBezelStyle(NSBezelStyle::FlexiblePush);
            button
        }

        /// Applica lo stile del ruolo: sfondo dal layer, raggio, bordo e colore del testo.
        ///
        /// Il bordo nativo e' grigio e ignora `setBezelColor`: senza questo gli operatori
        /// avrebbero la scritta arancione su sfondo grigio e l'Enter non si distinguerebbe.
        fn apply_style(&self) {
            let style = self.ivars().style.get();
            self.setBordered(false);
            self.setWantsLayer(true);
            if let Some(layer) = self.layer() {
                layer.setBackgroundColor(Some(&key_color(style.background).CGColor()));
                layer.setCornerRadius(corner_radius_for_role(self.ivars().role) as f64);
                if let Some(bordo) = style.border {
                    layer.setBorderWidth(style.border_width as f64);
                    layer.setBorderColor(Some(&key_color(bordo).CGColor()));
                } else {
                    // Uno stato puo' avere il bordo e l'altro no (tema chiaro): senza questo
                    // il bordo resterebbe attaccato al tasto.
                    layer.setBorderWidth(0.0);
                }
            }
            self.setContentTintColor(Some(&key_color(style.text)));
        }

        /// L'azione che questo tasto esegue.
        #[cfg_attr(not(test), allow(dead_code))]
        pub(crate) fn action(&self) -> &'static str {
            self.ivars().action
        }

        /// Il ruolo visuale di questo tasto.
        #[cfg_attr(not(test), allow(dead_code))]
        pub(crate) fn role(&self) -> KeyRole {
            self.ivars().role
        }

        /// Lo stile corrente di questo tasto.
        #[cfg_attr(not(test), allow(dead_code))]
        pub(crate) fn style(&self) -> KeyStyle {
            self.ivars().style.get()
        }

        /// Registra l'azione che questo tasto esegue col 2º armato.
        pub(crate) fn set_second_action(&self, action: &'static str) {
            self.ivars().second_action.set(Some(action));
        }

        /// Vero se e' questo il tasto che esegue quell'azione, a un livello o all'altro.
        pub(crate) fn matches_action(&self, action: &str) -> bool {
            if self.ivars().action == action || self.ivars().second_action.get() == Some(action) {
                return true;
            }
            if self.ivars().action.eq_ignore_ascii_case(action) {
                return true;
            }
            if self.ivars().role == KeyRole::Angle
                && matches!(
                    action,
                    "deg_rad_toggle" | "Deg" | "Rad" | "Grad" | "DEG" | "RAD" | "GRAD"
                )
            {
                return true;
            }
            if self.ivars().role == KeyRole::Toggle
                && matches!(
                    action,
                    "toggle_view" | "view_toggle" | "Std" | "Sci" | "Prog"
                )
            {
                return true;
            }
            if self.ivars().role == KeyRole::Second && matches!(action, "2º" | "second") {
                return true;
            }
            if self.ivars().action == "C_hex" && matches!(action, "C" | "c" | "C_hex") {
                return true;
            }
            if self.ivars().action == "⌫" && matches!(action, "CLX" | "clx" | "CLx") {
                return true;
            }
            false
        }

        /// Riapplica lo stile del ruolo per lo stato dato (a riposo o attivo).
        ///
        /// Il colore non lo decide la UI: lo decide `role_style` dal ruolo e dallo stato,
        /// come per il 2º armato, la base selezionata e il bit acceso.
        pub(crate) fn set_visual_state(&self, appearance: ThemeAppearance, state: KeyVisualState) {
            self.ivars()
                .style
                .set(role_style(self.ivars().role, appearance, state));
            self.apply_style();
        }

        /// Scende al colore «premuto» del ruolo.
        pub(crate) fn press_feedback(&self) {
            self.paint_background(self.ivars().style.get().pressed_background);
        }

        /// Torna al colore di riposo del ruolo.
        pub(crate) fn release_feedback(&self) {
            self.paint_background(self.ivars().style.get().background);
        }

        /// Dipinge lo sfondo del layer col colore richiesto.
        fn paint_background(&self, color: Rgb) {
            if let Some(layer) = self.layer() {
                layer.setBackgroundColor(Some(&key_color(color).CGColor()));
            }
        }

        /// Programma il ritorno al colore di riposo dopo il lampo.
        pub(crate) fn schedule_restore(&self) {
            let delay = KEY_PRESS_FLASH_MS as f64 / 1000.0;
            unsafe {
                self.performSelector_withObject_afterDelay(sel!(restoreKeyPress), None, delay);
            }
        }
    }

    impl RpnController {
        /// Alloca e inizializza una nuova istanza di `RpnController`.
        pub fn new(
            display_rows: [Retained<NSTextField>; 4],
            initial_mode: ViewMode,
            initial_angle: AngleMode,
            initial_base: Base,
            initial_appearance: AppearanceMode,
            initial_style: DisplayStyle,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let [display_x, display_y, display_z, display_t] = display_rows;
            let mut engine = Engine::new();
            let initial_registers = load_pref_registers();
            engine.restore_registers(initial_registers);
            engine.set_angle_mode(initial_angle);
            engine.set_display_style(initial_style);
            if initial_mode == ViewMode::Programmer {
                engine.set_number_mode(NumberMode::Integer);
                engine.set_base(initial_base);
            }

            let display_rows_coords = initial_mode.display_rows();
            let label_font = NSFont::monospacedDigitSystemFontOfSize_weight(13.0, unsafe {
                objc2_app_kit::NSFontWeightRegular
            });
            let stack_font = NSFont::systemFontOfSize(11.0);
            let error_font = NSFont::systemFontOfSize(FONT_SIZE_ERROR_NOTICE as f64);
            let display_width = if initial_mode == ViewMode::Standard {
                DISPLAY_WIDTH_STANDARD
            } else {
                DISPLAY_WIDTH_SCIENTIFIC
            };

            let display_label_x = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[0]),
                    NSSize::new(32.0, 31.0),
                ),
                "X:",
                &label_font,
                mtm,
            );
            let display_label_y = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[1]),
                    NSSize::new(32.0, 31.0),
                ),
                "Y:",
                &label_font,
                mtm,
            );
            let display_label_z = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[2]),
                    NSSize::new(32.0, 31.0),
                ),
                "Z:",
                &label_font,
                mtm,
            );
            let display_label_t = create_display_label(
                NSRect::new(
                    NSPoint::new(20.0, display_rows_coords[3]),
                    NSSize::new(32.0, 31.0),
                ),
                "T:",
                &label_font,
                mtm,
            );
            let stack_label = create_stack_label(
                NSRect::new(
                    NSPoint::new(16.0, display_rows_coords[3] + 31.0 + 4.0),
                    NSSize::new(display_width - 20.0, 18.0),
                ),
                &stack_font,
                mtm,
            );
            let memory_label = create_memory_label(
                NSRect::new(
                    NSPoint::new(16.0, display_rows_coords[3] + 31.0 + 4.0),
                    NSSize::new(display_width, 18.0),
                ),
                &stack_font,
                mtm,
            );
            let has_m = engine.register(0).is_some_and(|v| !v.is_zero());
            memory_label.setHidden(!has_m);

            let format_indicator_label = create_format_label(
                NSRect::new(
                    NSPoint::new(16.0, display_rows_coords[3] + 31.0 + 4.0),
                    NSSize::new(display_width - 100.0, 18.0),
                ),
                &stack_font,
                mtm,
            );
            let indicator = initial_style.indicator_label().unwrap_or_default();
            format_indicator_label.setStringValue(&NSString::from_str(&indicator));
            format_indicator_label.setHidden(indicator.is_empty());

            let error_label = create_error_label(
                NSRect::new(
                    NSPoint::new(16.0, display_rows_coords[3] + 31.0 + 4.0),
                    NSSize::new(display_width, ERROR_NOTICE_BOX_HEIGHT as f64),
                ),
                &error_font,
                mtm,
            );

            let ivars = ControllerIvars {
                engine: RefCell::new(engine),
                buffer: RefCell::new(String::new()),
                pending: RefCell::new(PendingState::None),
                view_mode: RefCell::new(initial_mode),
                second_function: RefCell::new(false),
                display_x,
                display_y,
                display_z,
                display_t,
                display_label_x,
                display_label_y,
                display_label_z,
                display_label_t,
                stack_label,
                format_indicator_label,
                memory_label,
                error_label,
                error_message: RefCell::new(None),
                format_menu_items: RefCell::new(None),
                window: RefCell::new(None),
                toggle_button: RefCell::new(None),
                second_button: RefCell::new(None),
                angle_button: RefCell::new(None),
                scientific_buttons: RefCell::new(Vec::new()),
                keypad_buttons: RefCell::new(Vec::new()),
                capsule_buttons: RefCell::new(Vec::new()),
                memory_buttons: RefCell::new(Vec::new()),
                separators: RefCell::new(Vec::new()),
                programmer_hex_buttons: RefCell::new(Vec::new()),
                programmer_bit_op_buttons: RefCell::new(Vec::new()),
                programmer_base_buttons: RefCell::new(Vec::new()),
                programmer_bit_buttons: RefCell::new(Vec::new()),
                view_mode_menu_item: RefCell::new(None),
                scale: RefCell::new(Scale::new(load_pref_scale())),
                appearance_mode: RefCell::new(initial_appearance),
                appearance_menu_item: RefCell::new(None),
            };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: La chiamata a `init` di `NSObject` è corretta e sicura.
            unsafe { msg_send![super(this), init] }
        }

        /// Restituisce il fattore di scala geometrico corrente dell'interfaccia.
        #[allow(dead_code)]
        #[inline]
        #[must_use]
        pub fn scale(&self) -> Scale {
            *self.ivars().scale.borrow()
        }

        /// Imposta esplicitamente la scala geometrica della UI riapplicando il layout.
        #[allow(dead_code)]
        pub fn set_scale(&self, scale: Scale) {
            *self.ivars().scale.borrow_mut() = scale;
            let mode = *self.ivars().view_mode.borrow();
            self.apply_layout(mode, scale);
        }

        /// Gestisce la conclusione del ridimensionamento della finestra salvando la scala nelle preferenze.
        pub(crate) fn handle_window_end_live_resize(&self) {
            let s = self.scale().factor();
            save_pref_scale(s);
        }

        /// Gestisce l'evento di ridimensionamento della finestra ricalcolando la scala geometrica
        /// dalle dimensioni del contenuto ed eseguendo il passo di layout e ridisegno.
        pub(crate) fn handle_window_resize(&self) {
            let scale = if let Some(ref window) = *self.ivars().window.borrow() {
                let (content_w, content_h) = if let Some(content_view) = window.contentView() {
                    let bounds = content_view.bounds();
                    (bounds.size.width, bounds.size.height)
                } else {
                    let rect = window.contentLayoutRect();
                    (rect.size.width, rect.size.height)
                };
                scale_for_content_size(content_w, content_h)
            } else {
                Scale::ONE
            };
            *self.ivars().scale.borrow_mut() = scale;
            let current_mode = *self.ivars().view_mode.borrow();
            self.apply_layout(current_mode, scale);
        }

        /// Restituisce le quattro etichette di riga nell'ordine dall'alto in basso: T:, Z:, Y:, X:.
        pub fn display_labels(&self) -> [&Retained<NSTextField>; 4] {
            [
                &self.ivars().display_label_t,
                &self.ivars().display_label_z,
                &self.ivars().display_label_y,
                &self.ivars().display_label_x,
            ]
        }

        /// Restituisce il campo `STACK: n` in alto a destra.
        pub fn stack_label(&self) -> &Retained<NSTextField> {
            &self.ivars().stack_label
        }

        /// Restituisce il campo indicatore del formato numerico (visibile quando non è Norm).
        pub fn format_indicator_label(&self) -> &Retained<NSTextField> {
            &self.ivars().format_indicator_label
        }

        /// Restituisce il campo indicatore di memoria M (visibile quando il registro 0 non è zero).
        pub fn memory_label(&self) -> &Retained<NSTextField> {
            &self.ivars().memory_label
        }

        /// Restituisce il campo del messaggio d'errore nella fascia.
        #[allow(dead_code)]
        pub fn error_label(&self) -> &Retained<NSTextField> {
            &self.ivars().error_label
        }

        /// Restituisce l'eventuale messaggio d'errore corrente.
        #[allow(dead_code)]
        #[must_use]
        pub fn error_message(&self) -> Option<String> {
            self.ivars().error_message.borrow().clone()
        }

        /// Restituisce il testo visualizzato nella fascia (messaggio d'errore se attivo, altrimenti formato e stack).
        #[allow(dead_code)]
        #[must_use]
        pub fn fascia_text(&self) -> String {
            if !self.ivars().error_label.isHidden() {
                self.ivars().error_label.stringValue().to_string()
            } else {
                let count = self.ivars().engine.borrow().stack().len();
                let stack = format!("STACK: {count}");
                let indicator = self
                    .ivars()
                    .engine
                    .borrow()
                    .display_style()
                    .indicator_label()
                    .unwrap_or_default();
                if indicator.is_empty() {
                    stack
                } else {
                    format!("{indicator}  {stack}")
                }
            }
        }

        /// Collega i riferimenti alle voci del menu Formato numerico.
        pub fn attach_format_menu(&self, items: FormatMenuItems) {
            *self.ivars().format_menu_items.borrow_mut() = Some(items);
            self.update_format_menu_items();
        }

        /// Aggiorna lo stato delle spunte (checkmark) sulle voci del menu Formato numerico.
        pub fn update_format_menu_items(&self) {
            let engine = self.ivars().engine.borrow();
            let style = engine.display_style();
            if let Some(ref items) = *self.ivars().format_menu_items.borrow() {
                items.norm.setState(if style.format == DisplayFormat::Norm {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.fix.setState(if style.format == DisplayFormat::Fix {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.sci.setState(if style.format == DisplayFormat::Sci {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.eng.setState(if style.format == DisplayFormat::Eng {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                items.frac.setState(if style.format == DisplayFormat::Frac {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });

                for (d, item) in items.decimals.iter().enumerate() {
                    let is_sel = style.decimals == d as u8;
                    item.setState(if is_sel {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    });
                }

                for item in &items.denominators {
                    let tag = item.tag();
                    let is_sel = style.max_denominator as isize == tag;
                    item.setState(if is_sel {
                        NSControlStateValueOn
                    } else {
                        NSControlStateValueOff
                    });
                }
            }
        }

        /// Imposta il formato numerico (Norm, Fix, Sci, Eng, Frac) e aggiorna UI e preferenze.
        pub fn select_format(&self, format: DisplayFormat) {
            let style = {
                let mut engine = self.ivars().engine.borrow_mut();
                engine.set_display_format(format);
                engine.display_style()
            };
            save_pref_display_style(style);
            self.update_format_menu_items();
            self.update_display();
        }

        /// Imposta il denominatore massimo (10, 100, 1000, 10000) e aggiorna UI e preferenze.
        pub fn select_denominator(&self, denominator: u16) {
            let style = {
                let mut engine = self.ivars().engine.borrow_mut();
                engine.set_max_denominator(denominator);
                engine.display_style()
            };
            save_pref_display_style(style);
            self.update_format_menu_items();
            self.update_display();
        }

        /// Imposta il numero di decimali (0..=9) e aggiorna UI e preferenze.
        pub fn select_decimals(&self, decimals: u8) {
            let style = {
                let mut engine = self.ivars().engine.borrow_mut();
                engine.set_decimals(decimals);
                engine.display_style()
            };
            save_pref_display_style(style);
            self.update_format_menu_items();
            self.update_display();
        }

        pub fn select_format_norm(&self) {
            self.select_format(DisplayFormat::Norm);
        }

        pub fn select_format_fix(&self) {
            self.select_format(DisplayFormat::Fix);
        }

        pub fn select_format_sci(&self) {
            self.select_format(DisplayFormat::Sci);
        }

        pub fn select_format_eng(&self) {
            self.select_format(DisplayFormat::Eng);
        }

        pub fn select_format_frac(&self) {
            self.select_format(DisplayFormat::Frac);
        }

        pub fn convert_to_hms(&self) {
            self.handle_action("→HMS");
        }

        pub fn convert_to_h(&self) {
            self.handle_action("→H");
        }

        pub fn apply_conversion(&self, index: u16) {
            let mut pending = self.ivars().pending.borrow_mut();
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            *pending = PendingState::None;
            let push_err = Self::push_number(&mut engine, &mut buffer);
            let action_error = if push_err.is_some() {
                push_err
            } else {
                match engine.apply(Op::Conv(index)) {
                    Ok(_) => None,
                    Err(err) => Some(err.to_string()),
                }
            };
            *self.ivars().error_message.borrow_mut() = action_error;
            self.update_display_with(&engine, &buffer, *pending);
        }

        pub fn apply_constant(&self, index: u16) {
            let mut pending = self.ivars().pending.borrow_mut();
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            *pending = PendingState::None;
            let push_err = Self::push_number(&mut engine, &mut buffer);
            let action_error = if push_err.is_some() {
                push_err
            } else {
                match engine.apply(Op::Const(index)) {
                    Ok(_) => None,
                    Err(err) => Some(err.to_string()),
                }
            };
            *self.ivars().error_message.borrow_mut() = action_error;
            self.update_display_with(&engine, &buffer, *pending);
        }

        #[cfg_attr(not(test), allow(dead_code))]
        #[must_use]
        pub fn display_style(&self) -> DisplayStyle {
            self.ivars().engine.borrow().display_style()
        }

        /// L'aspetto effettivo della finestra: serve a ridipingere i tasti che cambiano
        /// stato (base scelta, bit acceso) senza ricalcolare la tavolozza a mano.
        fn key_appearance(&self) -> ThemeAppearance {
            match self.ivars().window.borrow().as_ref() {
                Some(finestra) => {
                    if is_dark_appearance(&finestra.effectiveAppearance()) {
                        ThemeAppearance::Dark
                    } else {
                        ThemeAppearance::Light
                    }
                }
                None => ThemeAppearance::Dark,
            }
        }

        /// Aggiorna il display usando lo stato attuale di engine, buffer e pending.
        pub fn update_display(&self) {
            let engine = self.ivars().engine.borrow();
            let buffer = self.ivars().buffer.borrow();
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Modalità di visualizzazione corrente.
        #[must_use]
        pub fn view_mode(&self) -> ViewMode {
            *self.ivars().view_mode.borrow()
        }

        /// Modalità di aspetto corrente.
        #[cfg_attr(not(test), allow(dead_code))]
        #[must_use]
        pub fn appearance_mode(&self) -> AppearanceMode {
            *self.ivars().appearance_mode.borrow()
        }

        /// Accende il lampo sul tasto che esegue questa azione, se e' fra quelli dipinti.
        ///
        /// Con il mouse il tasto si dipinge da solo (`mouseDown:`); una scorciatoia di
        /// tastiera non ha nessun pulsante da premere, quindi la risposta visiva gliela
        /// diamo qui: per `KEY_PRESS_FLASH_MS` il tasto sembra premuto.
        ///
        /// Se l'azione non ha un tasto dipinto (capsule, scientifici, bit: hanno ancora il
        /// bezel nativo) non si accende niente, e non e' un difetto da mascherare: quei
        /// tasti non sanno mostrare il colore «premuto» del ruolo.
        pub(crate) fn flash_press_for_action(&self, action: &str) {
            let singoli = [
                self.ivars().toggle_button.borrow().as_ref().cloned(),
                self.ivars().second_button.borrow().as_ref().cloned(),
                self.ivars().angle_button.borrow().as_ref().cloned(),
            ];
            for opt_btn in singoli.iter().flatten() {
                if opt_btn.isHidden() {
                    continue;
                }
                if let Some(key) = opt_btn.downcast_ref::<RpnKeyButton>()
                    && key.matches_action(action)
                {
                    key.press_feedback();
                    key.schedule_restore();
                    return;
                }
            }

            let gruppi = [
                self.ivars().keypad_buttons.borrow(),
                self.ivars().capsule_buttons.borrow(),
                self.ivars().scientific_buttons.borrow(),
                self.ivars().programmer_hex_buttons.borrow(),
                self.ivars().programmer_bit_op_buttons.borrow(),
                self.ivars().programmer_base_buttons.borrow(),
                self.ivars().programmer_bit_buttons.borrow(),
            ];
            for gruppo in gruppi.iter() {
                for button in gruppo.iter() {
                    if button.isHidden() {
                        continue;
                    }
                    let Some(key) = button.downcast_ref::<RpnKeyButton>() else {
                        continue;
                    };
                    if key.matches_action(action) {
                        key.press_feedback();
                        key.schedule_restore();
                        return;
                    }
                }
            }
        }

        /// Collega i riferimenti alle viste gestite per il ridimensionamento dinamico.
        pub fn attach_views(&self, views: AttachedViews) {
            *self.ivars().window.borrow_mut() = views.window;
            *self.ivars().toggle_button.borrow_mut() = Some(views.toggle_button);
            *self.ivars().second_button.borrow_mut() = Some(views.second_button);
            *self.ivars().angle_button.borrow_mut() = Some(views.angle_button);
            *self.ivars().scientific_buttons.borrow_mut() = views.scientific_buttons;
            *self.ivars().keypad_buttons.borrow_mut() = views.keypad_buttons;
            *self.ivars().capsule_buttons.borrow_mut() = views.capsule_buttons;
            *self.ivars().memory_buttons.borrow_mut() = views.memory_buttons;
            *self.ivars().separators.borrow_mut() = views.separators;
            *self.ivars().programmer_hex_buttons.borrow_mut() = views.programmer_hex_buttons;
            *self.ivars().programmer_bit_op_buttons.borrow_mut() = views.programmer_bit_op_buttons;
            *self.ivars().programmer_base_buttons.borrow_mut() = views.programmer_base_buttons;
            *self.ivars().programmer_bit_buttons.borrow_mut() = views.programmer_bit_buttons;
            *self.ivars().view_mode_menu_item.borrow_mut() = views.view_mode_menu_item;
            *self.ivars().appearance_menu_item.borrow_mut() = views.appearance_menu_item;
        }

        /// Commuta ciclicamente tra le tre viste: Base -> Scientifica -> Programmatore -> Base e salva la preferenza.
        fn toggle_view(&self) {
            let prev_mode = *self.ivars().view_mode.borrow();
            let new_mode = prev_mode.cycle();
            self.apply_view_mode(new_mode, true);
        }

        /// Applica la modalità della vista specificata riposizionando i widget, ridimensionando la finestra
        /// e aggiornando il motore. Se `save_pref` è true, memorizza la modalità su `NSUserDefaults`.
        pub(crate) fn apply_view_mode(&self, new_mode: ViewMode, save_pref: bool) {
            *self.ivars().view_mode.borrow_mut() = new_mode;

            // Se attivo, disarma il tasto 2º al cambio di vista
            self.disarm_second_function();
            if new_mode == ViewMode::Scientific {
                self.update_scientific_titles(*self.ivars().second_function.borrow());
            }

            // Commuta anche il motore: entrando in programmatore engine.set_number_mode(Integer)
            // e engine.set_base(load_pref_programmer_base()); uscendo engine.set_number_mode(Real) e engine.set_base(Dec).
            {
                let mut engine = self.ivars().engine.borrow_mut();
                if new_mode == ViewMode::Programmer {
                    engine.set_number_mode(NumberMode::Integer);
                    let base = load_pref_programmer_base();
                    engine.set_base(base);
                } else {
                    engine.set_number_mode(NumberMode::Real);
                    engine.set_base(Base::Dec);
                }
            }

            if save_pref {
                save_pref_view_mode(new_mode);
            }

            let current_scale = *self.ivars().scale.borrow();

            // 1. Finestra: ridimensiona e conserva l'angolo in alto a sinistra
            if let Some(ref window) = *self.ivars().window.borrow() {
                let target_width = current_scale.apply(new_mode.window_width());
                let target_height = current_scale.apply(new_mode.window_height());
                let old_frame = window.frame();
                let top_left = NSPoint::new(
                    old_frame.origin.x,
                    old_frame.origin.y + old_frame.size.height,
                );
                window.setContentSize(NSSize::new(target_width, target_height));
                window.setFrameTopLeftPoint(top_left);
                update_window_aspect_and_limits(window, new_mode);
            }

            self.apply_layout(new_mode, current_scale);
        }

        /// Esegue il passo di layout geometrico posizionando tutti i widget e aggiornando i font
        /// in base alla vista e al fattore di scala specificati.
        pub(crate) fn apply_layout(&self, new_mode: ViewMode, scale: Scale) {
            let is_sci = new_mode.is_scientific();
            let is_prog = new_mode.is_programmer();

            // 2. Mostra/nascondi i 12 tasti scientifici e posiziona il tasto 2º
            let sci_specs = scientific_button_specs();
            for (idx, btn) in self.ivars().scientific_buttons.borrow().iter().enumerate() {
                btn.setHidden(!is_sci);
                if is_sci && idx < sci_specs.len() {
                    let spec = &sci_specs[idx];
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                btn.setHidden(false);
                let spec = second_button_spec_for_mode(new_mode);
                btn.setFrame(to_nsrect(frame_per(&spec, scale)));
                let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                btn.setFont(Some(&btn_font));
                btn.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                update_second_button_appearance(btn, *self.ivars().second_function.borrow());
            }
            self.update_backspace_title(*self.ivars().second_function.borrow());
            self.update_digit1_title(*self.ivars().second_function.borrow());
            self.update_digit2_title(*self.ivars().second_function.borrow());

            // 3. Sposta i 20/25 tasti del tastierino
            let kp_specs = keypad_button_specs_for_mode(new_mode);
            let keypad_btns = self.ivars().keypad_buttons.borrow();
            for (idx, btn) in keypad_btns.iter().enumerate() {
                if idx < kp_specs.len() {
                    let spec = &kp_specs[idx];
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    if idx != BACKSPACE_BUTTON_INDEX
                        && idx != DIGIT_1_BUTTON_INDEX
                        && idx != DIGIT_2_BUTTON_INDEX
                    {
                        let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                        btn.setFont(Some(&btn_font));
                    }
                    btn.setHidden(false);
                } else {
                    btn.setHidden(true);
                }
            }

            // 4. Sposta le 5 capsule
            let cap_specs = capsule_button_specs_for_mode(new_mode);
            let capsule_btns = self.ivars().capsule_buttons.borrow();
            for (idx, btn) in capsule_btns.iter().enumerate() {
                if let Some(spec) = cap_specs.get(idx) {
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }

            // 4b. Sposta i 4 tasti di memoria (MS, MR, M+, M−)
            let mem_specs = memory_button_specs_for_mode(new_mode);
            let mem_btns = self.ivars().memory_buttons.borrow();
            for (idx, btn) in mem_btns.iter().enumerate() {
                if let Some(spec) = mem_specs.get(idx) {
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }

            // 5. Sposta e aggiorna il pulsante di commutazione
            let toggle_spec = toggle_button_spec(new_mode);
            if let Some(ref toggle_btn) = *self.ivars().toggle_button.borrow() {
                toggle_btn.setFrame(to_nsrect(frame_per(&toggle_spec, scale)));
                let btn_font = NSFont::systemFontOfSize(scale.apply(toggle_spec.font_size));
                toggle_btn.setFont(Some(&btn_font));
                toggle_btn.setTitle(&NSString::from_str(toggle_spec.title));
                toggle_btn.setToolTip(Some(&NSString::from_str(toggle_spec.tooltip)));
            }

            // 6. Ridimensiona e posiziona display e separatori con font scalati
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let main_font = NSFont::monospacedDigitSystemFontOfSize_weight(
                scale.apply(FONT_SIZE_DISPLAY_MAIN as f64),
                weight,
            );
            let label_font = NSFont::monospacedDigitSystemFontOfSize_weight(
                scale.apply(FONT_SIZE_DISPLAY_PREFIX as f64),
                weight,
            );
            let stack_font = NSFont::systemFontOfSize(scale.apply(FONT_SIZE_STACK_LABEL as f64));
            let format_font =
                NSFont::systemFontOfSize(scale.apply(FONT_SIZE_FORMAT_INDICATOR as f64));
            let error_font = NSFont::systemFontOfSize(scale.apply(FONT_SIZE_ERROR_NOTICE as f64));

            self.ivars()
                .display_x
                .setFrame(to_nsrect(display_row_frame(new_mode, 0, scale)));
            self.ivars().display_x.setFont(Some(&main_font));
            self.ivars()
                .display_y
                .setFrame(to_nsrect(display_row_frame(new_mode, 1, scale)));
            self.ivars().display_y.setFont(Some(&main_font));
            self.ivars()
                .display_z
                .setFrame(to_nsrect(display_row_frame(new_mode, 2, scale)));
            self.ivars().display_z.setFont(Some(&main_font));
            self.ivars()
                .display_t
                .setFrame(to_nsrect(display_row_frame(new_mode, 3, scale)));
            self.ivars().display_t.setFont(Some(&main_font));

            self.ivars()
                .display_label_x
                .setFrame(to_nsrect(display_label_frame(new_mode, 0, scale)));
            self.ivars().display_label_x.setFont(Some(&label_font));
            self.ivars()
                .display_label_y
                .setFrame(to_nsrect(display_label_frame(new_mode, 1, scale)));
            self.ivars().display_label_y.setFont(Some(&label_font));
            self.ivars()
                .display_label_z
                .setFrame(to_nsrect(display_label_frame(new_mode, 2, scale)));
            self.ivars().display_label_z.setFont(Some(&label_font));
            self.ivars()
                .display_label_t
                .setFrame(to_nsrect(display_label_frame(new_mode, 3, scale)));
            self.ivars().display_label_t.setFont(Some(&label_font));

            self.ivars()
                .stack_label
                .setFrame(to_nsrect(stack_label_frame(new_mode, scale)));
            self.ivars().stack_label.setFont(Some(&stack_font));

            self.ivars()
                .memory_label
                .setFrame(to_nsrect(memory_label_frame(new_mode, scale)));
            self.ivars().memory_label.setFont(Some(&stack_font));

            self.ivars()
                .format_indicator_label
                .setFrame(to_nsrect(format_label_frame(new_mode, scale)));
            self.ivars()
                .format_indicator_label
                .setFont(Some(&format_font));

            self.ivars()
                .error_label
                .setFrame(to_nsrect(error_label_frame(new_mode, scale)));
            self.ivars().error_label.setFont(Some(&error_font));

            for (idx, sep) in self.ivars().separators.borrow().iter().enumerate() {
                sep.setFrame(to_nsrect(separator_frame(new_mode, idx, scale)));
            }

            // 7. Mostra angle button (presente in tutte le modalità, grigio se non scientifica)
            if let Some(ref btn) = *self.ivars().angle_button.borrow() {
                btn.setHidden(false);
                let current_angle = self.ivars().engine.borrow().angle_mode();
                let angle_spec = angle_button_spec_for_mode(new_mode, current_angle);
                btn.setFrame(to_nsrect(frame_per(&angle_spec, scale)));
                let btn_font = NSFont::systemFontOfSize(scale.apply(angle_spec.font_size));
                btn.setFont(Some(&btn_font));
                let eff = btn.effectiveAppearance();
                let is_dark = is_dark_appearance(&eff);
                update_angle_button_appearance(btn, new_mode, current_angle, is_dark);
            }

            // 8. Mostra/nascondi e posiziona i widget specifici di Programmer
            let all_specs = all_button_specs();
            for (idx, btn) in self
                .ivars()
                .programmer_hex_buttons
                .borrow()
                .iter()
                .enumerate()
            {
                btn.setHidden(!is_prog);
                if is_prog && idx < 6 {
                    let spec = &all_specs[44 + idx];
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }
            for (idx, btn) in self
                .ivars()
                .programmer_bit_op_buttons
                .borrow()
                .iter()
                .enumerate()
            {
                btn.setHidden(!is_prog);
                if is_prog && idx < 9 {
                    let spec = &all_specs[50 + idx];
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }
            for (idx, btn) in self
                .ivars()
                .programmer_base_buttons
                .borrow()
                .iter()
                .enumerate()
            {
                btn.setHidden(!is_prog);
                if is_prog && idx < 4 {
                    let spec = &all_specs[59 + idx];
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }
            for (idx, btn) in self
                .ivars()
                .programmer_bit_buttons
                .borrow()
                .iter()
                .enumerate()
            {
                btn.setHidden(!is_prog);
                if is_prog && idx < 64 {
                    let spec = &all_specs[63 + idx];
                    btn.setFrame(to_nsrect(frame_per(spec, scale)));
                    let btn_font = NSFont::systemFontOfSize(scale.apply(spec.font_size));
                    btn.setFont(Some(&btn_font));
                }
            }

            // 9. Aggiorna voce di menu
            if let Some(ref menu_item) = *self.ivars().view_mode_menu_item.borrow() {
                let title = match new_mode {
                    ViewMode::Standard => "Tastierino scientifico",
                    ViewMode::Scientific => "Tastierino programmatore",
                    ViewMode::Programmer => "Tastierino standard",
                };
                menu_item.setTitle(&NSString::from_str(title));
            }

            let engine = self.ivars().engine.borrow();
            let buffer = self.ivars().buffer.borrow();
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Alias per toggle_view per compatibilità con il responder chain.
        #[allow(dead_code)]
        fn toggle_scientific(&self) {
            self.toggle_view();
        }

        /// Gestione click su un tasto base (HEX, DEC, OCT, BIN).
        pub(crate) fn handle_base_action(&self, base_name: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            let push_err = Self::push_number(&mut engine, &mut buffer);
            let base = match base_name {
                "HEX" => Base::Hex,
                "DEC" => Base::Dec,
                "OCT" => Base::Oct,
                "BIN" => Base::Bin,
                _ => return,
            };
            engine.set_base(base);
            *self.ivars().error_message.borrow_mut() = push_err;
            save_pref_programmer_base(base);
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Gestione click su uno dei 64 bit: se cima è intero, inverte il bit. Se non intero, ignora.
        pub(crate) fn handle_bit_click(&self, bit: u8) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            let push_err = Self::push_number(&mut engine, &mut buffer);
            let mut action_error = push_err;
            if action_error.is_none()
                && let Some(Value::Int(_)) = engine.top()
                && let Err(err) = engine.apply_command(Command::ToggleBit(bit))
            {
                action_error = Some(err.to_string());
            }
            *self.ivars().error_message.borrow_mut() = action_error;
            let pending = *self.ivars().pending.borrow();
            self.update_display_with(&engine, &buffer, pending);
        }

        /// Aggiorna l'enfasi visiva delle due etichette nei 12 tasti scientifici con la scala corrente.
        fn update_scientific_titles(&self, is_second: bool) {
            let scale = *self.ivars().scale.borrow();
            let sci_btns = self.ivars().scientific_buttons.borrow();
            for (idx, btn) in sci_btns.iter().enumerate() {
                if idx < SCI_SLOTS.len() {
                    let slot = &SCI_SLOTS[idx];
                    let eff = btn.effectiveAppearance();
                    let attr_title = make_scientific_attributed_title_for_appearance_scaled(
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        &eff,
                        scale,
                    );
                    btn.setAttributedTitle(&attr_title);
                }
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette del tasto ⌫ / CLX con la scala corrente.
        fn update_backspace_title(&self, is_second: bool) {
            let scale = *self.ivars().scale.borrow();
            let keypad = self.ivars().keypad_buttons.borrow();
            if keypad.len() > BACKSPACE_BUTTON_INDEX {
                let btn = &keypad[BACKSPACE_BUTTON_INDEX];
                let eff = btn.effectiveAppearance();
                let attr_title = make_scientific_attributed_title_for_appearance_scaled(
                    "CLX", "⌫", is_second, &eff, scale,
                );
                btn.setAttributedTitle(&attr_title);
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette del tasto 1 / π con la scala corrente.
        fn update_digit1_title(&self, is_second: bool) {
            let scale = *self.ivars().scale.borrow();
            let keypad = self.ivars().keypad_buttons.borrow();
            if keypad.len() > DIGIT_1_BUTTON_INDEX {
                let btn = &keypad[DIGIT_1_BUTTON_INDEX];
                let eff = btn.effectiveAppearance();
                let attr_title = make_scientific_attributed_title_for_appearance_scaled(
                    "π", "1", is_second, &eff, scale,
                );
                btn.setAttributedTitle(&attr_title);
            }
        }

        /// Aggiorna l'enfasi visiva delle due etichette del tasto 2 / e con la scala corrente.
        fn update_digit2_title(&self, is_second: bool) {
            let scale = *self.ivars().scale.borrow();
            let keypad = self.ivars().keypad_buttons.borrow();
            if keypad.len() > DIGIT_2_BUTTON_INDEX {
                let btn = &keypad[DIGIT_2_BUTTON_INDEX];
                let eff = btn.effectiveAppearance();
                let attr_title = make_scientific_attributed_title_for_appearance_scaled(
                    "e", "2", is_second, &eff, scale,
                );
                btn.setAttributedTitle(&attr_title);
            }
        }

        /// Commuta ciclicamente tra le tre modalità di aspetto: Sistema -> Chiaro -> Scuro -> Sistema,
        /// applica l'aspetto all'applicazione, aggiorna la voce di menu e salva la preferenza.
        pub fn toggle_appearance(&self) {
            let prev_mode = *self.ivars().appearance_mode.borrow();
            let new_mode = prev_mode.cycle();
            *self.ivars().appearance_mode.borrow_mut() = new_mode;
            save_pref_appearance(new_mode);

            let mtm = unsafe { objc2_foundation::MainThreadMarker::new_unchecked() };
            let app = NSApplication::sharedApplication(mtm);
            apply_appearance(&app, new_mode);

            if let Some(item) = self.ivars().appearance_menu_item.borrow().as_ref() {
                item.setTitle(&NSString::from_str(new_mode.menu_title()));
            }

            let is_second = *self.ivars().second_function.borrow();
            if let Some(second_btn) = self.ivars().second_button.borrow().as_ref() {
                update_second_button_appearance(second_btn, is_second);
            }

            self.update_scientific_titles(is_second);
            self.update_backspace_title(is_second);
            self.update_digit1_title(is_second);
            self.update_digit2_title(is_second);

            if let Some(cv) = self
                .ivars()
                .window
                .borrow()
                .as_ref()
                .and_then(|w| w.contentView())
            {
                cv.setNeedsDisplay(true);
            }
        }

        /// Commuta lo stato del tasto 2º e scambia l'enfasi delle due etichette dei 12 tasti scientifici.
        fn toggle_second_function(&self) {
            let new_state = !*self.ivars().second_function.borrow();
            *self.ivars().second_function.borrow_mut() = new_state;

            // Aggiorna lo stato di pressione e l'aspetto cromatico del tasto 2º
            if let Some(ref btn) = *self.ivars().second_button.borrow() {
                let state_val = if new_state {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                };
                btn.setState(state_val);
                update_second_button_appearance(btn, new_state);
            }

            // Aggiorna l'enfasi visiva (colore e peso) delle due etichette nei 12 tasti scientifici e nei tasti base bivalenti
            self.update_scientific_titles(new_state);
            self.update_backspace_title(new_state);
            self.update_digit1_title(new_state);
            self.update_digit2_title(new_state);
        }

        /// Riporta il tasto 2º a riposo (one-shot: Fase 9z3) e aggiorna la resa visiva dei tasti bivalenti.
        fn disarm_second_function(&self) {
            if *self.ivars().second_function.borrow() {
                *self.ivars().second_function.borrow_mut() = false;

                if let Some(ref btn) = *self.ivars().second_button.borrow() {
                    btn.setState(NSControlStateValueOff);
                    update_second_button_appearance(btn, false);
                    // Fase 9m2h: qui lo sfondo va ridipinto davvero. `update_second_button_appearance`
                    // aggiorna stile, bordo e titolo ma non il colore del layer (farlo li'
                    // cancellerebbe il lampo): al disarmo nessun timer sta per ridipingere, quindi
                    // senza questa riga il tasto restava nero con l'etichetta scura sopra.
                    if let Some(key) = btn.downcast_ref::<RpnKeyButton>() {
                        // release_feedback ridipinge lo sfondo dello stile corrente: e' lo stesso
                        // gesto che fa scadere il lampo, ma qui lo stile e' gia' quello di riposo.
                        key.release_feedback();
                    }
                }

                self.update_scientific_titles(false);
                self.update_backspace_title(false);
                self.update_digit1_title(false);
                self.update_digit2_title(false);
            }
        }

        /// Commuta ciclicamente tra Deg, Rad e Grad nel motore, memorizza la scelta e aggiorna l'etichetta del tasto.
        fn toggle_angle_mode(&self) {
            let next_mode = {
                let mut engine = self.ivars().engine.borrow_mut();
                let current = engine.angle_mode();
                let next = match current {
                    AngleMode::Deg => AngleMode::Rad,
                    AngleMode::Rad => AngleMode::Grad,
                    AngleMode::Grad => AngleMode::Deg,
                };
                engine.set_angle_mode(next);
                next
            };
            save_pref_angle_mode(next_mode);
            self.update_angle_button_display(next_mode);
        }

        /// Aggiorna l'aspetto e il tooltip del tasto del commutatore gradi/radianti/gradi centesimali.
        fn update_angle_button_display(&self, mode: AngleMode) {
            let view = *self.ivars().view_mode.borrow();
            if let Some(ref btn) = *self.ivars().angle_button.borrow() {
                let eff = btn.effectiveAppearance();
                let is_dark = is_dark_appearance(&eff);
                update_angle_button_appearance(btn, view, mode, is_dark);
            }
        }

        /// Aggiorna il testo delle 4 righe del display (X in basso, Y, Z, T sopra) e i widget della vista programmatore.
        fn update_display_with(&self, engine: &Engine, buffer: &str, pending: PendingState) {
            self.update_angle_button_display(engine.angle_mode());

            let base = engine.base();
            let (text_x, text_y, text_z, text_t) = compute_display_rows(engine, buffer, pending);

            self.ivars()
                .display_x
                .setStringValue(&NSString::from_str(&text_x));
            self.ivars()
                .display_y
                .setStringValue(&NSString::from_str(&text_y));
            self.ivars()
                .display_z
                .setStringValue(&NSString::from_str(&text_z));
            self.ivars()
                .display_t
                .setStringValue(&NSString::from_str(&text_t));

            let err_opt = self.ivars().error_message.borrow().clone();
            if let Some(ref err) = err_opt {
                let err_col = match self.key_appearance() {
                    ThemeAppearance::Dark => key_color(DARK_ERROR_TEXT),
                    ThemeAppearance::Light => key_color(LIGHT_ERROR_TEXT),
                };
                self.ivars().error_label.setTextColor(Some(&err_col));
                self.ivars()
                    .error_label
                    .setStringValue(&NSString::from_str(err));
                self.ivars().error_label.setHidden(false);

                self.ivars().stack_label.setHidden(true);
                self.ivars().format_indicator_label.setHidden(true);
                self.ivars().memory_label.setHidden(true);
            } else {
                self.ivars().error_label.setStringValue(ns_string!(""));
                self.ivars().error_label.setHidden(true);

                let count = engine.stack().len();
                self.ivars()
                    .stack_label
                    .setStringValue(&NSString::from_str(&format!("STACK: {count}")));
                self.ivars().stack_label.setHidden(false);

                let indicator = engine.display_style().indicator_label().unwrap_or_default();
                self.ivars()
                    .format_indicator_label
                    .setStringValue(&NSString::from_str(&indicator));
                self.ivars()
                    .format_indicator_label
                    .setHidden(indicator.is_empty());

                let has_m = engine.register(0).is_some_and(|v| !v.is_zero());
                self.ivars().memory_label.setHidden(!has_m);
            }

            // Aggiorna evidenziazione dei 4 tasti delle basi: lo stato attivo del ruolo,
            // non un colore scelto qui (la tavolozza decide, come per gli operatori).
            let appearance = self.key_appearance();
            let base_buttons = self.ivars().programmer_base_buttons.borrow();
            for btn in base_buttons.iter() {
                let title = btn.title().to_string();
                let is_active = matches!(
                    (title.as_str(), base),
                    ("HEX", Base::Hex)
                        | ("DEC", Base::Dec)
                        | ("OCT", Base::Oct)
                        | ("BIN", Base::Bin)
                );
                if let Some(tasto) = btn.downcast_ref::<RpnKeyButton>() {
                    let new_state = if is_active {
                        KeyVisualState::Active
                    } else {
                        KeyVisualState::Rest
                    };
                    let new_style = role_style(tasto.role(), appearance, new_state);
                    if tasto.style() != new_style {
                        tasto.set_visual_state(appearance, new_state);
                    }
                }
            }

            // Aggiorna i 64 bit della parola (MSB 63 a LSB 0)
            let bit_buttons = self.ivars().programmer_bit_buttons.borrow();
            let int_val_opt = engine
                .programmer_bit_value()
                .or_else(|| int_value_for_bits(buffer, base, engine.top().as_ref()));
            for btn in bit_buttons.iter() {
                let bit = btn.tag() as u8;
                let is_one = if let Some(val) = int_val_opt {
                    (val >> bit) & 1 == 1
                } else {
                    false
                };
                btn.setTitle(if is_one {
                    ns_string!("1")
                } else {
                    ns_string!("0")
                });
                if let Some(tasto) = btn.downcast_ref::<RpnKeyButton>() {
                    let new_state = if is_one {
                        KeyVisualState::Active
                    } else {
                        KeyVisualState::Rest
                    };
                    let new_style = role_style(tasto.role(), appearance, new_state);
                    if tasto.style() != new_style {
                        tasto.set_visual_state(appearance, new_state);
                    }
                }
            }
        }

        /// Testo attualmente mostrato sul display nella riga X (per l'azione di copia negli appunti).
        pub(crate) fn current_display_text(&self) -> String {
            let pending = *self.ivars().pending.borrow();
            let engine = self.ivars().engine.borrow();
            let buffer = self.ivars().buffer.borrow();
            let (x, _, _, _) = compute_display_rows(&engine, &buffer, pending);
            x
        }

        /// Se vi sono cifre in corso di digitazione, le finalizza nell'engine azzerando il buffer.
        /// Restituisce l'eventuale errore di finalizzazione (es. esponente fuori portata).
        #[must_use]
        fn push_number(engine: &mut Engine, buffer: &mut String) -> Option<String> {
            let err = engine.finalize_entry().err().map(|e| e.to_string());
            *buffer = engine.entry_display().unwrap_or_default();
            err
        }

        /// Gestione centralizzata dell'input (condivisa tra tastierino a video e tastiera fisica).
        pub(crate) fn handle_action(&self, action: &str) {
            // Il lampo vale per tutte le sorgenti: clic, scorciatoia, menu. Sul clic il tasto
            // e' gia' acceso da `mouseDown:`; qui si accende per chi non ha un pulsante sotto.
            self.flash_press_for_action(action);

            let mut action_error = None;
            let mut pending = self.ivars().pending.borrow_mut();
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();

            // 1. Se siamo in attesa (STO o RCL), il tasto successivo viene gestito dalla macchina a stati.
            if let Some((outcome, next_state)) = pending.handle_key(action) {
                *pending = next_state;
                match outcome {
                    PendingOutcome::Execute(cmd) => {
                        let regs_before = *engine.registers();
                        if let Err(err) = engine.apply_command(cmd) {
                            action_error = Some(err.to_string());
                        } else if matches!(cmd, Command::Store(_) | Command::StoreOp { .. })
                            || regs_before != *engine.registers()
                        {
                            save_pref_registers(*engine.registers());
                        }
                    }
                    PendingOutcome::CancelAndClear => {
                        engine.clear();
                    }
                    PendingOutcome::CancelAndIgnore => {
                        // Qualsiasi altro tasto durante l'attesa annulla l'attesa e viene ignorato.
                    }
                    PendingOutcome::Continue => {
                        // Transizione a uno stato di attesa intermedio (es. STO -> STO+).
                    }
                }
                *self.ivars().error_message.borrow_mut() = action_error;
                *buffer = engine.entry_display().unwrap_or_default();
                self.update_display_with(&engine, &buffer, *pending);
                drop(pending);
                drop(engine);
                drop(buffer);
                if action != "2º" && !Self::is_menu_action(action) {
                    self.disarm_second_function();
                }
                return;
            }

            // 2. Azioni standard a riposo (nessuna attesa)
            match action {
                "1" => {
                    let is_second = *self.ivars().second_function.borrow();
                    if is_second {
                        if let Err(err) = engine.apply(Op::Pi) {
                            action_error = Some(err.to_string());
                        }
                    } else {
                        engine.entry_digit('1');
                    }
                }
                "2" => {
                    let is_second = *self.ivars().second_function.borrow();
                    if is_second {
                        if let Err(err) = engine.apply(Op::E) {
                            action_error = Some(err.to_string());
                        }
                    } else {
                        engine.entry_digit('2');
                    }
                }
                "0" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                    if let Some(ch) = action.chars().next() {
                        engine.entry_digit(ch);
                    }
                }
                "A" | "B" | "D" | "E" | "F" => {
                    if engine.base() == Base::Hex
                        && let Some(ch) = action.chars().next()
                    {
                        engine.entry_digit(ch);
                    }
                }
                "C_hex" => {
                    if engine.base() == Base::Hex {
                        engine.entry_digit('C');
                    }
                }
                "," | "." => {
                    engine.entry_comma();
                }
                "+/−" | "neg" => {
                    if engine.digit_entry().is_empty() {
                        if let Err(err) = engine.apply(Op::Neg) {
                            action_error = Some(err.to_string());
                        }
                    } else {
                        engine.entry_toggle_sign();
                    }
                }
                "EE" | "ee" | "Exp" | "exp" => {
                    engine.entry_ee();
                }
                "enter" | "Enter" | "ENTER↑" => {
                    if let Err(err) = engine.apply(Op::Enter) {
                        action_error = Some(err.to_string());
                    }
                }
                "C" | "Clear" => {
                    engine.clear();
                }
                "⌫" | "Backspace" => {
                    let is_second = *self.ivars().second_function.borrow();
                    if is_second {
                        if let Err(err) = engine.apply(Op::ClearX) {
                            action_error = Some(err.to_string());
                        }
                    } else if !engine.digit_entry().is_empty() {
                        engine.entry_backspace();
                    } else if let Err(err) = engine.apply(Op::ClearX) {
                        action_error = Some(err.to_string());
                    }
                }
                "CLX" | "clx" | "CLx" => {
                    if let Err(err) = engine.apply(Op::ClearX) {
                        action_error = Some(err.to_string());
                    }
                }
                "STO" => {
                    if let Err(err) = engine.finalize_entry() {
                        action_error = Some(err.to_string());
                    } else {
                        *pending = PendingState::Store;
                    }
                }
                "RCL" => {
                    if let Err(err) = engine.finalize_entry() {
                        action_error = Some(err.to_string());
                    } else {
                        *pending = PendingState::Recall;
                    }
                }
                "MS" => {
                    if let Err(err) = engine.apply_command(rpn_core::Command::Store(0)) {
                        action_error = Some(err.to_string());
                    } else {
                        save_pref_registers(*engine.registers());
                    }
                }
                "MR" => {
                    if let Err(err) = engine.apply_command(rpn_core::Command::Recall(0)) {
                        action_error = Some(err.to_string());
                    }
                }
                "M+" => {
                    if let Err(err) = engine.apply_command(rpn_core::Command::StoreOp {
                        op: Op::Add,
                        register: 0,
                    }) {
                        action_error = Some(err.to_string());
                    } else {
                        save_pref_registers(*engine.registers());
                    }
                }
                "M\u{2212}" | "M-" => {
                    if let Err(err) = engine.apply_command(rpn_core::Command::StoreOp {
                        op: Op::Sub,
                        register: 0,
                    }) {
                        action_error = Some(err.to_string());
                    } else {
                        save_pref_registers(*engine.registers());
                    }
                }
                "2º" => {
                    self.toggle_second_function();
                }
                "deg_rad_toggle" | "Deg" | "Rad" | "Grad" => {
                    drop(pending);
                    drop(engine);
                    drop(buffer);
                    *self.ivars().error_message.borrow_mut() = None;
                    self.toggle_angle_mode();
                    return;
                }
                "toggle_view" | "view_toggle" | "Std" | "Sci" | "Prog" => {
                    drop(pending);
                    drop(engine);
                    drop(buffer);
                    *self.ivars().error_message.borrow_mut() = None;
                    self.toggle_view();
                    return;
                }
                "HEX" | "DEC" | "OCT" | "BIN" => {
                    drop(pending);
                    drop(engine);
                    drop(buffer);
                    *self.ivars().error_message.borrow_mut() = None;
                    self.handle_base_action(action);
                    self.flash_press_for_action(action);
                    return;
                }
                _ => {
                    if let Some(op) = action_to_op(action) {
                        if let Err(err) = engine.apply(op) {
                            action_error = Some(err.to_string());
                        }
                    } else {
                        eprintln!("rpn: tasto non riconosciuto: '{action}'");
                    }
                }
            }

            *self.ivars().error_message.borrow_mut() = action_error;
            *buffer = engine.entry_display().unwrap_or_default();
            self.update_display_with(&engine, &buffer, *pending);
            drop(pending);
            drop(engine);
            drop(buffer);
            if action != "2º"
                && !matches!(action, "deg_rad_toggle" | "Deg" | "Rad" | "Grad")
                && !Self::is_menu_action(action)
            {
                self.disarm_second_function();
            }
        }

        /// Verifica se un'azione proviene da una voce di menu e quindi non deve consumare l'armamento
        /// one-shot del tasto 2º (fase 9z3).
        ///
        /// Le sole voci di menu che passano dall'imbuto dei tasti sono le conversioni gradi/ore del menu
        /// *Formato* (`→HMS`, `→H`) e l'*Annulla*: **Angolo, Aspetto, Conversioni e Costanti hanno metodi
        /// propri** e non arrivano qui, quindi non serve escluderli. Il tasto `2º` e' escluso a parte, e il
        /// cambio di vista disarma per conto suo.
        fn is_menu_action(action: &str) -> bool {
            matches!(
                action,
                "→HMS" | "->HMS" | "hms" | "HMS" | "→H" | "->H" | "undo" | "Annulla"
            )
        }

        /// Chiamata quando un tasto premuto non è mappato; se in attesa (STO/RCL), annulla l'attesa.
        fn handle_unmapped_key(&self) {
            let mut pending = self.ivars().pending.borrow_mut();
            if *pending != PendingState::None {
                *pending = PendingState::None;
                let engine = self.ivars().engine.borrow();
                let buffer = self.ivars().buffer.borrow();
                self.update_display_with(&engine, &buffer, *pending);
            }
        }

        /// Gestione incolla: passa la stringa al motore con `eval_line`.
        /// Se il motore la rifiuta, memorizza l'errore nella fascia.
        fn paste_line(&self, text: &str) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut pending = self.ivars().pending.borrow_mut();
            *pending = PendingState::None;
            match engine.eval_line(text) {
                Ok(_) => *self.ivars().error_message.borrow_mut() = None,
                Err(err) => *self.ivars().error_message.borrow_mut() = Some(err.to_string()),
            }
            let mut buffer = self.ivars().buffer.borrow_mut();
            buffer.clear();
            self.update_display_with(&engine, &buffer, *pending);
        }

        /// Annulla l'ultima operazione effettuata nel motore.
        /// Se la storia è vuota, scrive "niente da annullare" su stderr.
        pub(crate) fn undo(&self) {
            let mut engine = self.ivars().engine.borrow_mut();
            let mut buffer = self.ivars().buffer.borrow_mut();
            let mut pending = self.ivars().pending.borrow_mut();
            *pending = PendingState::None;
            *self.ivars().error_message.borrow_mut() = None;
            engine.clear_entry();
            buffer.clear();
            let regs_before = *engine.registers();
            if !engine.undo() {
                eprintln!("niente da annullare");
            } else if regs_before != *engine.registers() {
                save_pref_registers(*engine.registers());
            }
            self.update_display_with(&engine, &buffer, *pending);
        }
    }

    /// Variabili d'istanza (ivars) della classe Objective-C `RpnKeyView`.
    struct KeyIvars {
        controller: Retained<RpnController>,
    }

    define_class!(
        // SAFETY:
        // - `NSView` non impone requisiti di sottoclasse non rispettati.
        // - `RpnKeyView` non implementa `Drop`.
        #[unsafe(super(NSView))]
        #[thread_kind = MainThreadOnly]
        #[name = "RpnKeyView"]
        #[ivars = KeyIvars]
        struct RpnKeyView;

        // SAFETY: `NSObjectProtocol` non ha requisiti di sicurezza particolari.
        unsafe impl NSObjectProtocol for RpnKeyView {}

        impl RpnKeyView {
            #[unsafe(method(acceptsFirstResponder))]
            fn accepts_first_responder(&self) -> bool {
                true
            }

            #[unsafe(method(keyDown:))]
            fn key_down(&self, event: &NSEvent) {
                let flags = event.modifierFlags();

                // ⌘K commuta ciclicamente la vista, ⌘⇧T commuta l'aspetto se non intercettati prima dal menu
                if flags.contains(NSEventModifierFlags::Command) {
                    if flags.contains(NSEventModifierFlags::Shift)
                        && event
                            .charactersIgnoringModifiers()
                            .is_some_and(|chars| chars.to_string().eq_ignore_ascii_case("t"))
                    {
                        self.ivars().controller.toggle_appearance();
                        return;
                    }

                    if event
                        .charactersIgnoringModifiers()
                        .is_some_and(|chars| chars.to_string().eq_ignore_ascii_case("k"))
                    {
                        self.ivars().controller.handle_action("toggle_view");
                        return;
                    }
                    // Le altre scorciatoie Command (⌘Z, ⌘C, ⌘V) passano dal menu AppKit.
                    return;
                }

                if flags.contains(NSEventModifierFlags::Control) {
                    return;
                }

                // Scorciatoie con Option (scientifico e registri): charactersIgnoringModifiers ignora Option
                if flags.contains(NSEventModifierFlags::Option) {
                    if let Some(chars) = event.charactersIgnoringModifiers() {
                        let s = chars.to_string();
                        if let Some(action) = option_key_to_action(&s) {
                            self.ivars().controller.handle_action(action);
                        } else {
                            // Se in attesa (STO/RCL), qualsiasi tasto non mappato annulla l'attesa
                            self.ivars().controller.handle_unmapped_key();
                        }
                    }
                    return;
                }

                // Tasti piani e con Shift
                if let Some(chars) = event.charactersIgnoringModifiers() {
                    let s = chars.to_string();
                    if self.ivars().controller.view_mode() == ViewMode::Programmer {
                        match s.as_str() {
                            "a" | "A" => {
                                self.ivars().controller.handle_action("A");
                                return;
                            }
                            "b" | "B" => {
                                self.ivars().controller.handle_action("B");
                                return;
                            }
                            "c" | "C" => {
                                self.ivars().controller.handle_action("C_hex");
                                return;
                            }
                            "d" | "D" => {
                                self.ivars().controller.handle_action("D");
                                return;
                            }
                            "e" | "E" => {
                                self.ivars().controller.handle_action("E");
                                return;
                            }
                            "f" | "F" => {
                                self.ivars().controller.handle_action("F");
                                return;
                            }
                            _ => {}
                        }
                    }
                    if let Some(action) = key_to_action(&s) {
                        self.ivars().controller.handle_action(action);
                    } else {
                        // Se in attesa (STO/RCL), qualsiasi tasto non mappato annulla l'attesa
                        self.ivars().controller.handle_unmapped_key();
                    }
                }
            }

            #[unsafe(method(copy:))]
            fn copy_action(&self, _sender: Option<&AnyObject>) {
                let text = self.ivars().controller.current_display_text();
                let pboard = NSPasteboard::generalPasteboard();
                pboard.clearContents();
                let ns_text = NSString::from_str(&text);
                pboard.setString_forType(&ns_text, unsafe { NSPasteboardTypeString });
            }

            #[unsafe(method(undo:))]
            fn undo_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.undo();
            }

            #[unsafe(method(paste:))]
            fn paste_action(&self, _sender: Option<&AnyObject>) {
                let pboard = NSPasteboard::generalPasteboard();
                if let Some(ns_str) = pboard.stringForType(unsafe { NSPasteboardTypeString }) {
                    let text = ns_str.to_string();
                    self.ivars().controller.paste_line(&text);
                }
            }

            #[unsafe(method(toggleScientific:))]
            fn toggle_scientific_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.handle_action("toggle_view");
            }

            #[unsafe(method(toggleSecondFunction:))]
            fn toggle_second_function_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.handle_action("2º");
            }

            #[unsafe(method(toggleAngleMode:))]
            fn toggle_angle_mode_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.handle_action("deg_rad_toggle");
            }

            #[unsafe(method(toggleAppearance:))]
            fn toggle_appearance_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.toggle_appearance();
            }

            #[unsafe(method(selectFormatNorm:))]
            fn select_format_norm_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_norm();
            }

            #[unsafe(method(selectFormatFix:))]
            fn select_format_fix_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_fix();
            }

            #[unsafe(method(selectFormatSci:))]
            fn select_format_sci_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_sci();
            }

            #[unsafe(method(selectFormatEng:))]
            fn select_format_eng_action(&self, _sender: Option<&AnyObject>) {
                self.ivars().controller.select_format_eng();
            }

            #[unsafe(method(selectDecimals:))]
            fn select_decimals_action(&self, sender: Option<&AnyObject>) {
                if let Some(obj) = sender {
                    let tag: isize = unsafe { msg_send![obj, tag] };
                    let d = (tag.max(0) as usize).min(9) as u8;
                    self.ivars().controller.select_decimals(d);
                }
            }

            #[unsafe(method(viewDidEndLiveResize))]
            fn view_did_end_live_resize(&self) {
                self.ivars().controller.handle_window_resize();
                self.ivars().controller.handle_window_end_live_resize();
            }
        }
    );

    impl RpnKeyView {
        /// Alloca e inizializza una nuova istanza di `RpnKeyView`.
        fn new(
            frame: NSRect,
            controller: Retained<RpnController>,
            mtm: MainThreadMarker,
        ) -> Retained<Self> {
            let ivars = KeyIvars { controller };
            let this = Self::alloc(mtm).set_ivars(ivars);
            // SAFETY: Inizializza `NSView` con il frame specificato.
            unsafe { msg_send![super(this), initWithFrame: frame] }
        }
    }

    /// Crea un campo `NSTextField` non editabile per una singola riga del display.
    pub fn create_display_row(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::textColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!(""));
        field
    }

    /// Crea un campo `NSTextField` per l'etichetta identificativa di riga (T:, Z:, Y:, X:).
    pub fn create_display_label(
        frame: NSRect,
        text: &str,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Left);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(&NSString::from_str(text));
        field
    }

    /// Crea un campo `NSTextField` in alto a destra per il contatore dello stack (`STACK: n`).
    pub fn create_stack_label(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!("STACK: 0"));
        field
    }

    /// Crea un campo `NSTextField` in alto a destra per l'indicatore di formato (es. `FIX 2`).
    pub fn create_format_label(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!(""));
        field
    }

    /// Crea un campo `NSTextField` in alto a destra per l'indicatore di memoria (`M`).
    pub fn create_memory_label(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Right);
        field.setTextColor(Some(&NSColor::secondaryLabelColor()));
        field.setFont(Some(font));
        field.setStringValue(ns_string!("M"));
        field
    }

    /// Crea un campo `NSTextField` centrato nella fascia per il messaggio d'errore (Fase 9e).
    pub fn create_error_label(
        frame: NSRect,
        font: &NSFont,
        mtm: MainThreadMarker,
    ) -> Retained<NSTextField> {
        let field = NSTextField::initWithFrame(NSTextField::alloc(mtm), frame);
        field.setEditable(false);
        field.setBezeled(false);
        field.setBordered(false);
        field.setDrawsBackground(false);
        field.setAlignment(NSTextAlignment::Center);
        field.setFont(Some(font));
        field.setStringValue(ns_string!(""));
        field.setHidden(true);
        field
    }

    /// Specifica per una voce del menu conversioni.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ConversionMenuItemSpec {
        pub label: String,
        pub index: u16,
        pub op: Op,
    }

    /// Specifica per un sottomenu di famiglia di conversioni.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ConversionFamilyMenuSpec {
        pub family_name: String,
        pub items: Vec<ConversionMenuItemSpec>,
    }

    /// Specifica per una voce del menu costanti.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ConstantMenuItemSpec {
        pub label: String,
        pub index: u16,
        pub op: Op,
    }

    /// Costruisce l'elenco delle voci di menu per le conversioni a partire dalle famiglie del catalogo.
    #[must_use]
    pub fn build_conversion_menu_spec(
        families: &[rpn_core::rpn_catalog::Family],
    ) -> Vec<ConversionFamilyMenuSpec> {
        let mut result = Vec::with_capacity(families.len());
        let mut fallback_idx: u16 = 0;
        for family in families {
            let mut items = Vec::with_capacity(family.conversions.len());
            for conv in family.conversions {
                let idx =
                    rpn_core::rpn_catalog::find_conversion_index(conv).unwrap_or(fallback_idx);
                items.push(ConversionMenuItemSpec {
                    label: conv.menu_label(),
                    index: idx,
                    op: Op::Conv(idx),
                });
                fallback_idx += 1;
            }
            result.push(ConversionFamilyMenuSpec {
                family_name: family.menu_title(),
                items,
            });
        }
        result
    }

    /// Costruisce l'elenco delle voci di menu per le costanti a partire dalle costanti del catalogo.
    #[must_use]
    pub fn build_constant_menu_spec(
        constants: &[rpn_core::rpn_catalog::Constant],
    ) -> Vec<ConstantMenuItemSpec> {
        let mut items = Vec::with_capacity(constants.len());
        for (i, c) in constants.iter().enumerate() {
            let idx = rpn_core::rpn_catalog::find_constant_index(c).unwrap_or(i as u16);
            items.push(ConstantMenuItemSpec {
                label: c.menu_label(),
                index: idx,
                op: Op::Const(idx),
            });
        }
        items
    }

    /// Crea il menu Conversioni con un sottomenu per ogni famiglia e una voce per ciascuna conversione.
    pub fn create_conversion_menu(
        controller: &Retained<RpnController>,
        mtm: MainThreadMarker,
    ) -> Retained<NSMenuItem> {
        let menu_item = NSMenuItem::new(mtm);
        menu_item.setTitle(ns_string!("Conversioni"));
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Conversioni"));

        let conv_specs = build_conversion_menu_spec(rpn_core::rpn_catalog::FAMILIES);
        for fam in conv_specs {
            let fam_item = NSMenuItem::new(mtm);
            let fam_title = NSString::from_str(&fam.family_name);
            fam_item.setTitle(&fam_title);
            let fam_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &fam_title);

            for item in fam.items {
                let item_title = NSString::from_str(&item.label);
                let conv_item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &item_title,
                        Some(sel!(applyConversion:)),
                        ns_string!(""),
                    )
                };
                conv_item.setTag(item.index as isize);
                unsafe { conv_item.setTarget(Some(controller)) };
                fam_menu.addItem(&conv_item);
            }

            fam_item.setSubmenu(Some(&fam_menu));
            menu.addItem(&fam_item);
        }

        menu_item.setSubmenu(Some(&menu));
        menu_item
    }

    /// Crea il menu Costanti con una voce per ciascuna costante fisica fondamentale.
    pub fn create_constant_menu(
        controller: &Retained<RpnController>,
        mtm: MainThreadMarker,
    ) -> Retained<NSMenuItem> {
        let menu_item = NSMenuItem::new(mtm);
        menu_item.setTitle(ns_string!("Costanti"));
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Costanti"));

        let const_specs = build_constant_menu_spec(rpn_core::rpn_catalog::CONSTANTS);
        for item in const_specs {
            let item_title = NSString::from_str(&item.label);
            let const_item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &item_title,
                    Some(sel!(applyConstant:)),
                    ns_string!(""),
                )
            };
            const_item.setTag(item.index as isize);
            unsafe { const_item.setTarget(Some(controller)) };
            menu.addItem(&const_item);
        }

        menu_item.setSubmenu(Some(&menu));
        menu_item
    }

    /// Crea il sottomenu Formato numerico con le voci Norm, Fix, Sci, Eng e i decimali 0..=9.
    pub fn create_format_menu(
        controller: &Retained<RpnController>,
        mtm: MainThreadMarker,
    ) -> (Retained<NSMenuItem>, Retained<NSMenu>) {
        let format_menu_item = NSMenuItem::new(mtm);
        format_menu_item.setTitle(ns_string!("Formato numerico"));
        let format_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Formato numerico"));

        let norm_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Norm"),
                Some(sel!(selectFormatNorm:)),
                ns_string!(""),
            )
        };
        unsafe { norm_item.setTarget(Some(controller)) };
        format_menu.addItem(&norm_item);

        let fix_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Fix"),
                Some(sel!(selectFormatFix:)),
                ns_string!(""),
            )
        };
        unsafe { fix_item.setTarget(Some(controller)) };
        format_menu.addItem(&fix_item);

        let sci_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Sci"),
                Some(sel!(selectFormatSci:)),
                ns_string!(""),
            )
        };
        unsafe { sci_item.setTarget(Some(controller)) };
        format_menu.addItem(&sci_item);

        let eng_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Eng"),
                Some(sel!(selectFormatEng:)),
                ns_string!(""),
            )
        };
        unsafe { eng_item.setTarget(Some(controller)) };
        format_menu.addItem(&eng_item);

        let frac_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Frazione"),
                Some(sel!(selectFormatFrac:)),
                ns_string!(""),
            )
        };
        unsafe { frac_item.setTarget(Some(controller)) };
        format_menu.addItem(&frac_item);

        format_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let mut den_items = Vec::with_capacity(4);
        for &den in &[10, 100, 1000, 10000] {
            let title = NSString::from_str(&den.to_string());
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &title,
                    Some(sel!(selectDenominator:)),
                    ns_string!(""),
                )
            };
            item.setTag(den as isize);
            unsafe { item.setTarget(Some(controller)) };
            format_menu.addItem(&item);
            den_items.push(item);
        }

        format_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let mut dec_items = Vec::with_capacity(10);
        for d in 0..=9 {
            let title = NSString::from_str(&d.to_string());
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &title,
                    Some(sel!(selectDecimals:)),
                    ns_string!(""),
                )
            };
            item.setTag(d as isize);
            unsafe { item.setTarget(Some(controller)) };
            format_menu.addItem(&item);
            dec_items.push(item);
        }

        let items = FormatMenuItems {
            norm: norm_item,
            fix: fix_item,
            sci: sci_item,
            eng: eng_item,
            frac: frac_item,
            decimals: [
                dec_items[0].clone(),
                dec_items[1].clone(),
                dec_items[2].clone(),
                dec_items[3].clone(),
                dec_items[4].clone(),
                dec_items[5].clone(),
                dec_items[6].clone(),
                dec_items[7].clone(),
                dec_items[8].clone(),
                dec_items[9].clone(),
            ],
            denominators: den_items,
        };
        controller.attach_format_menu(items);

        // Voci di menu per conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
        format_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let to_hms_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("→HMS"),
                Some(sel!(convertToHms:)),
                ns_string!("m"),
            )
        };
        to_hms_item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        unsafe { to_hms_item.setTarget(Some(controller)) };
        format_menu.addItem(&to_hms_item);

        let to_h_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("→H"),
                Some(sel!(convertToH:)),
                ns_string!("h"),
            )
        };
        to_h_item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        unsafe { to_h_item.setTarget(Some(controller)) };
        format_menu.addItem(&to_h_item);

        format_menu_item.setSubmenu(Some(&format_menu));
        (format_menu_item, format_menu)
    }

    /// Punto di ingresso nativo per macOS.
    pub fn main() {
        let Some(mtm) = MainThreadMarker::new() else {
            eprintln!("rpn-app: errore: non in esecuzione sul main thread");
            std::process::exit(1);
        };

        // Applicazione e politica di attivazione regolare per comparsa in primo piano da terminale.
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);

        // Aspetto persistito in NSUserDefaults: applicato subito prima di creare o mostrare la finestra.
        let saved_appearance = load_pref_appearance();
        apply_appearance(&app, saved_appearance);

        // Carica la configurazione salvata (o valori di default Standard / Deg / Hex / Norm 4)
        let saved_mode = load_pref_view_mode();
        let saved_angle = load_pref_angle_mode();
        let saved_base = load_pref_programmer_base();
        let saved_style = load_pref_display_style();

        let initial_base_y = saved_mode.display_base_y();
        let display_width = if saved_mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };
        let display_rows = saved_mode.display_rows();

        // Display: 4 righe alte 31, allineate a destra, margine interno 16,
        // font monospaziato di sistema a 22 punti.
        let weight = unsafe { NSFontWeightRegular };
        let display_font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

        let display_x = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[0]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );
        let display_y = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[1]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );
        let display_z = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[2]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );
        let display_t = create_display_row(
            NSRect::new(
                NSPoint::new(16.0, display_rows[3]),
                NSSize::new(display_width, 31.0),
            ),
            &display_font,
            mtm,
        );

        // Controller con ivars dello stato e riferimenti alle 4 righe del display.
        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            saved_mode,
            saved_angle,
            saved_base,
            saved_appearance,
            saved_style,
            mtm,
        );
        app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));

        // Barra dei menu completa con menu RPN, Modifica, Vista, Formato numerico e Finestra.
        let main_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("MainMenu"));

        // 1. Menu RPN
        let app_menu_item = NSMenuItem::new(mtm);
        let app_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("RPN"));

        let about_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Informazioni su RPN"),
                Some(sel!(orderFrontStandardAboutPanel:)),
                ns_string!(""),
            )
        };
        unsafe { about_item.setTarget(Some(&app)) };
        app_menu.addItem(&about_item);

        app_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let appearance_title = NSString::from_str(saved_appearance.menu_title());
        let appearance_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &appearance_title,
                Some(sel!(toggleAppearance:)),
                ns_string!("t"),
            )
        };
        appearance_item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        unsafe { appearance_item.setTarget(Some(&controller)) };
        app_menu.addItem(&appearance_item);

        app_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let hide_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Nascondi RPN"),
                Some(sel!(hide:)),
                ns_string!("h"),
            )
        };
        unsafe { hide_item.setTarget(Some(&app)) };
        app_menu.addItem(&hide_item);

        let quit_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Esci RPN"),
                Some(sel!(terminate:)),
                ns_string!("q"),
            )
        };
        unsafe { quit_item.setTarget(Some(&app)) };
        app_menu.addItem(&quit_item);

        app_menu_item.setSubmenu(Some(&app_menu));
        main_menu.addItem(&app_menu_item);

        // 2. Menu Modifica (Annulla, Copia e Incolla delegati alla responder chain per attivarsi con RpnKeyView)
        let edit_menu_item = NSMenuItem::new(mtm);
        let edit_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Modifica"));

        let undo_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Annulla"),
                Some(sel!(undo:)),
                ns_string!("z"),
            )
        };
        undo_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&undo_item);

        edit_menu.addItem(&NSMenuItem::separatorItem(mtm));

        let copy_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Copia"),
                Some(sel!(copy:)),
                ns_string!("c"),
            )
        };
        copy_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&copy_item);

        let paste_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Incolla"),
                Some(sel!(paste:)),
                ns_string!("v"),
            )
        };
        paste_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        edit_menu.addItem(&paste_item);

        edit_menu_item.setSubmenu(Some(&edit_menu));
        main_menu.addItem(&edit_menu_item);

        // 3. Menu Vista (Tastierino scientifico — ⌘K)
        let view_menu_item = NSMenuItem::new(mtm);
        let view_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Vista"));

        let sci_menu_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Tastierino scientifico"),
                Some(sel!(toggleScientific:)),
                ns_string!("k"),
            )
        };
        sci_menu_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        view_menu.addItem(&sci_menu_item);

        view_menu_item.setSubmenu(Some(&view_menu));
        main_menu.addItem(&view_menu_item);

        // 4. Menu Formato numerico
        let (format_menu_item, _format_menu) = create_format_menu(&controller, mtm);
        main_menu.addItem(&format_menu_item);

        // 5. Menu Conversioni
        let conversion_menu_item = create_conversion_menu(&controller, mtm);
        main_menu.addItem(&conversion_menu_item);

        // 6. Menu Costanti
        let constant_menu_item = create_constant_menu(&controller, mtm);
        main_menu.addItem(&constant_menu_item);

        // 7. Menu Finestra (Riduci e Zoom)
        let window_menu_item = NSMenuItem::new(mtm);
        let window_menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Finestra"));

        let miniaturize_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Riduci"),
                Some(sel!(performMiniaturize:)),
                ns_string!("m"),
            )
        };
        miniaturize_item.setKeyEquivalentModifierMask(NSEventModifierFlags::Command);
        window_menu.addItem(&miniaturize_item);

        let zoom_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                ns_string!("Zoom"),
                Some(sel!(performZoom:)),
                ns_string!(""),
            )
        };
        window_menu.addItem(&zoom_item);

        window_menu_item.setSubmenu(Some(&window_menu));
        main_menu.addItem(&window_menu_item);

        app.setMainMenu(Some(&main_menu));
        app.setWindowsMenu(Some(&window_menu));

        // Finestra principale con dimensioni della modalità e della scala salvate, centrata, stile Titled | Closable | Miniaturizable | Resizable.
        let saved_scale = controller.scale();
        let window_rect = NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(
                saved_scale.apply(saved_mode.window_width()),
                saved_scale.apply(saved_mode.window_height()),
            ),
        );
        let window_style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable;

        // SAFETY: Creiamo la finestra specificando le opzioni corrette di backing store e stile.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                window_rect,
                window_style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: Evita il rilascio automatico quando la finestra viene chiusa fuori da un window controller.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("RPN"));
        // Colore semantico di sistema per lo sfondo della finestra.
        window.setBackgroundColor(Some(&NSColor::windowBackgroundColor()));

        update_window_aspect_and_limits(&window, saved_mode);
        let window_delegate: &ProtocolObject<dyn NSWindowDelegate> =
            ProtocolObject::from_ref(&*controller);
        window.setDelegate(Some(window_delegate));

        let Some(content_view) = window.contentView() else {
            eprintln!("rpn-app: errore: contentView mancante");
            std::process::exit(1);
        };

        // Vista per la gestione dei tasti e degli appunti: aggiunta come prima vista (la più in fondo),
        // con autoresizingMask per seguire automaticamente i bounds della contentView quando ridimensionata.
        let key_view = RpnKeyView::new(content_view.bounds(), controller.clone(), mtm);
        key_view.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content_view.addSubview(&key_view);

        // Aggiunta delle righe del display
        content_view.addSubview(&display_x);
        content_view.addSubview(&display_y);
        content_view.addSubview(&display_z);
        content_view.addSubview(&display_t);
        for lbl in controller.display_labels() {
            content_view.addSubview(lbl);
        }
        content_view.addSubview(controller.stack_label());
        content_view.addSubview(controller.memory_label());
        content_view.addSubview(controller.format_indicator_label());
        content_view.addSubview(controller.error_label());

        // Tre separatori orizzontali sottili fra le quattro righe (NSBox con NSBoxType::Separator)
        let mut separators = Vec::with_capacity(3);
        for idx in 0..3 {
            let sep_y = initial_base_y + (idx + 1) as f64 * 31.0;
            let sep = NSBox::initWithFrame(
                NSBox::alloc(mtm),
                NSRect::new(NSPoint::new(16.0, sep_y), NSSize::new(display_width, 1.0)),
            );
            sep.setBoxType(NSBoxType::Separator);
            content_view.addSubview(&sep);
            separators.push(sep);
        }

        let keypad_appearance = if is_dark_appearance(&app.effectiveAppearance()) {
            ThemeAppearance::Dark
        } else {
            ThemeAppearance::Light
        };

        // Commutatore gradi/radianti/gradi centesimali sulla riga delle capsule
        let angle_spec = angle_button_spec_for_mode(saved_mode, saved_angle);
        let angle_role = KeyRole::Angle;
        let angle_style = role_style(angle_role, keypad_appearance, KeyVisualState::Rest);
        let angle_button = RpnKeyButton::new_key(
            angle_role,
            angle_style,
            "deg_rad_toggle",
            &angle_spec,
            &controller,
            sel!(pressed:),
            mtm,
        );
        let eff = angle_button.effectiveAppearance();
        let is_dark_init = is_dark_appearance(&eff);
        update_angle_button_appearance(&angle_button, saved_mode, saved_angle, is_dark_init);
        content_view.addSubview(&angle_button);

        let mut keypad_buttons = Vec::with_capacity(25);
        let mut capsule_buttons = Vec::with_capacity(5);
        let mut scientific_buttons = Vec::with_capacity(12);
        let mut toggle_button_opt = None;
        let mut second_button_opt = None;
        let mut programmer_hex_buttons = Vec::with_capacity(6);
        let mut programmer_bit_op_buttons = Vec::with_capacity(9);
        let mut programmer_base_buttons = Vec::with_capacity(4);
        let mut programmer_bit_buttons = Vec::with_capacity(64);
        let mut memory_buttons = Vec::with_capacity(4);

        for (idx, spec) in all_button_specs().iter().enumerate() {
            if idx < 25 {
                // Keypad (25 tasti: 20 standard + 5 nella quinta colonna)
                // Fase 9w: i tasti si dipingono da soli. Il bordo nativo e' grigio e ignora
                // setBezelColor: senza questo gli operatori avevano la scritta arancione su
                // sfondo grigio e l'Enter non si distingueva.
                let role = role_for_button(spec.title, spec.is_orange);
                let style = role_style(role, keypad_appearance, KeyVisualState::Rest);
                // L'azione che il tasto esegue: e' quello che `pressed:` manda a handle_action,
                // con le due eccezioni che passano dal tag (⌫, 1 e 2 con la doppia etichetta).
                let tasto: &'static str = if idx == BACKSPACE_BUTTON_INDEX {
                    "⌫"
                } else if idx == DIGIT_1_BUTTON_INDEX {
                    "1"
                } else if idx == DIGIT_2_BUTTON_INDEX {
                    "2"
                } else {
                    spec.title
                };
                let button = RpnKeyButton::new_key(
                    role,
                    style,
                    tasto,
                    spec,
                    &controller,
                    sel!(pressed:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                if idx == BACKSPACE_BUTTON_INDEX {
                    button.setTag(BACKSPACE_BUTTON_INDEX as isize);
                    let eff = app.effectiveAppearance();
                    let attr_title =
                        make_scientific_attributed_title_for_appearance("CLX", "⌫", false, &eff);
                    if let Some(cell) = button.cell() {
                        cell.setWraps(true);
                    }
                    button.setAttributedTitle(&attr_title);
                } else if idx == DIGIT_1_BUTTON_INDEX {
                    button.setTag(DIGIT_1_BUTTON_INDEX as isize);
                    let eff = app.effectiveAppearance();
                    let attr_title =
                        make_scientific_attributed_title_for_appearance("π", "1", false, &eff);
                    if let Some(cell) = button.cell() {
                        cell.setWraps(true);
                    }
                    button.setAttributedTitle(&attr_title);
                } else if idx == DIGIT_2_BUTTON_INDEX {
                    button.setTag(DIGIT_2_BUTTON_INDEX as isize);
                    let eff = app.effectiveAppearance();
                    let attr_title =
                        make_scientific_attributed_title_for_appearance("e", "2", false, &eff);
                    if let Some(cell) = button.cell() {
                        cell.setWraps(true);
                    }
                    button.setAttributedTitle(&attr_title);
                } else if idx >= 20 {
                    button.setTag(idx as isize);
                    button.setHidden(saved_mode != ViewMode::Standard);
                }
                content_view.addSubview(&button);
                keypad_buttons.push(button.into_super());
            } else if idx < 30 {
                // Capsule (5 tasti): dipinte per ruolo come il tastierino, cosi' anche la
                // scorciatoia accende la capsula che ha eseguito l'azione.
                let ruolo = KeyRole::Capsule;
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    spec.title,
                    spec,
                    &controller,
                    sel!(pressed:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                content_view.addSubview(&button);
                capsule_buttons.push(button.into_super());
            } else if idx < 42 {
                // Scientifici (12 tasti)
                let sci_idx = idx - 30;
                let slot = &SCI_SLOTS[sci_idx];
                let eff = app.effectiveAppearance();
                let attr_title = make_scientific_attributed_title_for_appearance(
                    slot.level2_title,
                    slot.level1_title,
                    false,
                    &eff,
                );
                let ruolo = KeyRole::Scientific;
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    slot.level1_title,
                    spec,
                    &controller,
                    sel!(pressedSci:),
                    mtm,
                );
                // Col 2º armato questo tasto esegue l'azione inversa: il lampo deve
                // riconoscere tutte e due.
                button.set_second_action(slot.level2_title);
                button.setTag(sci_idx as isize);
                if let Some(cell) = button.cell() {
                    cell.setWraps(true);
                }
                button.setAttributedTitle(&attr_title);
                button.setToolTip(Some(&NSString::from_str(slot.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                scientific_buttons.push(button.into_super());
            } else if idx == 42 {
                // Commutatore vista (Std/Sci/Prog, 1 tasto accanto a Deg/Rad)
                let toggle_spec = toggle_button_spec(saved_mode);
                let toggle_role = KeyRole::Toggle;
                let toggle_style = role_style(toggle_role, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    toggle_role,
                    toggle_style,
                    "toggle_view",
                    &toggle_spec,
                    &controller,
                    sel!(pressed:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(toggle_spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(toggle_spec.tooltip)));
                content_view.addSubview(&button);
                toggle_button_opt = Some(button.into_super());
            } else if idx == 43 {
                // Tasto seconda funzione (2º, 1 tasto): modificatore giallo a due stati
                let sec_spec = second_button_spec_for_mode(saved_mode);
                let sec_role = KeyRole::Second;
                let sec_style = role_style(sec_role, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    sec_role,
                    sec_style,
                    "2º",
                    &sec_spec,
                    &controller,
                    sel!(pressed:),
                    mtm,
                );
                update_second_button_appearance(&button, false);
                button.setToolTip(Some(&NSString::from_str(sec_spec.tooltip)));
                button.setHidden(false);
                content_view.addSubview(&button);
                second_button_opt = Some(button.into_super());
            } else if idx < 50 {
                // Tasti esadecimali (6 tasti: A-F), dipinti per ruolo come il tastierino
                let ruolo = role_for_button(spec.title, spec.is_orange);
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                // La C esadecimale azzera: e' l'azione "C_hex", non "C".
                let tasto: &'static str = if spec.title == "C" {
                    "C_hex"
                } else {
                    spec.title
                };
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    tasto,
                    spec,
                    &controller,
                    sel!(pressedHex:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_hex_buttons.push(button.into_super());
            } else if idx < 59 {
                // Operazioni sui bit (9 tasti)
                let ruolo = role_for_button(spec.title, spec.is_orange);
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    spec.title,
                    spec,
                    &controller,
                    sel!(pressed:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_bit_op_buttons.push(button.into_super());
            } else if idx < 63 {
                // Tasti basi numeriche (4 tasti: HEX, DEC, OCT, BIN): la base scelta e' lo
                // stato attivo del ruolo, e la dipinge `role_style`
                let ruolo = KeyRole::ProgrammerBase;
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    spec.title,
                    spec,
                    &controller,
                    sel!(pressedBase:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_base_buttons.push(button.into_super());
            } else if idx < 127 {
                // Parola a 64 bit (64 elementi, da bit 63 a bit 0)
                let bit_idx = (63 - (idx - 63)) as isize;
                let bit_shortcut = BIT_SHORTCUTS[idx - 63];
                let ruolo = KeyRole::ProgrammerBit;
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    bit_shortcut,
                    spec,
                    &controller,
                    sel!(pressedBit:),
                    mtm,
                );
                button.setTag(bit_idx);
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                button.setHidden(true);
                content_view.addSubview(&button);
                programmer_bit_buttons.push(button.into_super());
            } else {
                // Tasti di memoria (MS, MR, M+, M−, 4 tasti)
                let ruolo = KeyRole::Capsule;
                let stile = role_style(ruolo, keypad_appearance, KeyVisualState::Rest);
                let cat = catalog_for_view(saved_mode);
                let action_str = cat
                    .iter()
                    .find(|e| e.primary_label == spec.title)
                    .map(|e| e.primary_action.as_action_str())
                    .unwrap_or(spec.title);
                let button = RpnKeyButton::new_key(
                    ruolo,
                    stile,
                    action_str,
                    spec,
                    &controller,
                    sel!(pressed:),
                    mtm,
                );
                let btn_font = NSFont::systemFontOfSize(spec.font_size);
                button.setFont(Some(&btn_font));
                button.setToolTip(Some(&NSString::from_str(spec.tooltip)));
                let mem_y = saved_mode.memory_y();
                button.setFrame(NSRect::new(
                    NSPoint::new(spec.x, mem_y),
                    NSSize::new(spec.width, spec.height),
                ));
                content_view.addSubview(&button);
                memory_buttons.push(button.into_super());
            }
        }

        let Some(toggle_button) = toggle_button_opt else {
            eprintln!("rpn-app: errore: commutatore mancante");
            std::process::exit(1);
        };
        let Some(second_button) = second_button_opt else {
            eprintln!("rpn-app: errore: tasto 2º mancante");
            std::process::exit(1);
        };

        // Collega i widget al controller per supportare il ridimensionamento
        controller.attach_views(AttachedViews {
            window: Some(window.clone()),
            toggle_button,
            second_button,
            angle_button: angle_button.into_super(),
            scientific_buttons,
            keypad_buttons,
            capsule_buttons,
            memory_buttons,
            separators,
            programmer_hex_buttons,
            programmer_bit_op_buttons,
            programmer_base_buttons,
            programmer_bit_buttons,
            view_mode_menu_item: Some(sci_menu_item),
            appearance_menu_item: Some(appearance_item),
        });

        // Applica subito la vista salvata prima di mostrare la finestra (niente sfarfallio)
        controller.apply_view_mode(saved_mode, false);

        // Rende `key_view` primo responder prima dell'attivazione per gestire subito la tastiera.
        let key_responder: &NSResponder = &key_view;
        window.makeFirstResponder(Some(key_responder));

        window.center();
        window.makeKeyAndOrderFront(None);
        app.activate();
        app.run();
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::macos::*;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{DefinedClass, MainThreadOnly, msg_send, sel};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSAttributedStringNSStringDrawing, NSButton, NSColor, NSColorSpace, NSControlStateValueOff,
        NSControlStateValueOn, NSEventModifierFlags, NSFont, NSFontAttributeName,
        NSForegroundColorAttributeName, NSMenuItem,
    };
    use objc2_foundation::{
        MainThreadMarker, NSAttributedString, NSDate, NSPoint, NSRect, NSRunLoop, NSSize, NSString,
        ns_string,
    };
    use rpn_core::{AngleMode, Base, Command, Engine, Op, Value};
    use std::collections::HashSet;
    use std::sync::{Arc, Barrier};
    use std::thread;

    fn font_at_index(attr: &NSAttributedString, index: usize) -> Retained<NSFont> {
        let obj = unsafe {
            attr.attribute_atIndex_effectiveRange(NSFontAttributeName, index, std::ptr::null_mut())
        };
        obj.expect("font presente")
            .downcast::<NSFont>()
            .expect("downcast a NSFont")
    }

    fn color_at_index(attr: &NSAttributedString, index: usize) -> Retained<NSColor> {
        let obj = unsafe {
            attr.attribute_atIndex_effectiveRange(
                NSForegroundColorAttributeName,
                index,
                std::ptr::null_mut(),
            )
        };
        obj.expect("colore presente")
            .downcast::<NSColor>()
            .expect("downcast a NSColor")
    }

    /// Legge il colore di sfondo che il tasto ha davvero sul layer, in componenti sRGB.
    ///
    /// Si rilegge il valore **applicato**, non la costante: un test che confronta la
    /// tavolozza con sé stessa passa anche quando il colore non arriva al pulsante.
    fn layer_background(button: &RpnKeyButton) -> (f64, f64, f64) {
        let layer = button.layer().expect("il tasto deve avere un layer");
        let cg = layer
            .backgroundColor()
            .expect("il layer deve avere un colore di sfondo");
        let color = NSColor::colorWithCGColor(&cg).expect("NSColor dal CGColor");
        let srgb = color
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("conversione sRGB");
        (
            srgb.redComponent(),
            srgb.greenComponent(),
            srgb.blueComponent(),
        )
    }

    fn assert_color(observed: (f64, f64, f64), expected: Rgb, contesto: &str) {
        let atteso = (
            expected.r as f64 / 255.0,
            expected.g as f64 / 255.0,
            expected.b as f64 / 255.0,
        );
        assert!(
            (observed.0 - atteso.0).abs() < 1e-3
                && (observed.1 - atteso.1).abs() < 1e-3
                && (observed.2 - atteso.2).abs() < 1e-3,
            "{contesto}: atteso {:?}, letto {:?}",
            atteso,
            observed
        );
    }

    /// Il colore di un bit: acceso e' lo stato attivo del ruolo, spento e' il riposo.
    fn assert_bit_color(button: &RpnKeyButton, acceso: bool, contesto: &str) {
        let atteso = role_style(
            KeyRole::ProgrammerBit,
            ThemeAppearance::Dark,
            if acceso {
                KeyVisualState::Active
            } else {
                KeyVisualState::Rest
            },
        )
        .background;
        assert_color(layer_background(button), atteso, contesto);
    }

    #[test]
    fn test_pressione_tasto_illumina_il_ruolo_e_torna_a_riposo() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let frame = NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(92.0, 76.0));
        for (role, nome) in [
            (KeyRole::Operator, "operatore"),
            (KeyRole::Digit, "cifra"),
            (KeyRole::Clear, "clear"),
        ] {
            let style = role_style(role, ThemeAppearance::Dark, KeyVisualState::Rest);
            let button = RpnKeyButton::bare(role, style, "÷", frame, mtm);

            assert_color(
                layer_background(&button),
                style.background,
                &format!("{nome} a riposo"),
            );

            button.press_feedback();
            assert_color(
                layer_background(&button),
                style.pressed_background,
                &format!("{nome} premuto"),
            );
            assert_ne!(
                style.background, style.pressed_background,
                "{nome}: a riposo e premuto devono essere due colori diversi, o il lampo non si vede"
            );

            button.release_feedback();
            assert_color(
                layer_background(&button),
                style.background,
                &format!("{nome} dopo il lampo"),
            );
        }
    }

    #[test]
    fn test_scorciatoia_accende_il_lampo_del_tasto_giusto() {
        // Il percorso vero della tastiera: keyDown -> key_to_action -> handle_action.
        // Se il lampo restasse attaccato al solo `mouseDown:`, questo test cadrebbe.
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0));
            let display_x = create_display_row(rect, &font, mtm);
            let display_y = create_display_row(rect, &font, mtm);
            let display_z = create_display_row(rect, &font, mtm);
            let display_t = create_display_row(rect, &font, mtm);

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            let frame = NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(92.0, 76.0));
            let stile_sette =
                role_style(KeyRole::Digit, ThemeAppearance::Dark, KeyVisualState::Rest);
            let sette = RpnKeyButton::bare(KeyRole::Digit, stile_sette, "7", frame, mtm);
            let stile_diviso = role_style(
                KeyRole::Operator,
                ThemeAppearance::Dark,
                KeyVisualState::Rest,
            );
            let diviso = RpnKeyButton::bare(KeyRole::Operator, stile_diviso, "÷", frame, mtm);

            let dummy = NSButton::new(mtm);
            controller.attach_views(AttachedViews {
                window: None,
                toggle_button: dummy.clone(),
                second_button: dummy.clone(),
                angle_button: dummy.clone(),
                scientific_buttons: Vec::new(),
                keypad_buttons: vec![sette.clone().into_super(), diviso.clone().into_super()],
                capsule_buttons: Vec::new(),
                memory_buttons: Vec::new(),
                separators: Vec::new(),
                programmer_hex_buttons: Vec::new(),
                programmer_bit_op_buttons: Vec::new(),
                programmer_base_buttons: Vec::new(),
                programmer_bit_buttons: Vec::new(),
                view_mode_menu_item: None,
                appearance_menu_item: None,
            });

            controller.handle_action("7");
            assert_color(
                layer_background(&sette),
                stile_sette.pressed_background,
                "scorciatoia 7: il tasto 7 deve sembrare premuto",
            );
            assert_color(
                layer_background(&diviso),
                stile_diviso.background,
                "scorciatoia 7: il tasto ÷ non deve accendersi",
            );

            // E il lampo si spegne da solo, come quello del mouse.
            let attesa =
                NSDate::dateWithTimeIntervalSinceNow(KEY_PRESS_FLASH_MS as f64 / 1000.0 + 0.25);
            NSRunLoop::currentRunLoop().runUntilDate(&attesa);
            assert_color(
                layer_background(&sette),
                stile_sette.background,
                "scorciatoia 7: dopo il ritardo il tasto deve tornare a riposo",
            );
        })
    }

    #[test]
    fn test_lampo_di_pressione_si_spegne_dopo_il_ritardo() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let frame = NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(92.0, 76.0));
        let style = role_style(
            KeyRole::Operator,
            ThemeAppearance::Dark,
            KeyVisualState::Rest,
        );
        let button = RpnKeyButton::bare(KeyRole::Operator, style, "÷", frame, mtm);

        // Il lampo, programmato come alla pressione vera.
        button.press_feedback();
        button.schedule_restore();

        // Subito dopo: ancora premuto (il lampo non deve spegnersi all'istante).
        assert_color(
            layer_background(&button),
            style.pressed_background,
            "subito dopo",
        );

        // Dopo il ritardo: di nuovo a riposo.
        let attesa =
            NSDate::dateWithTimeIntervalSinceNow(KEY_PRESS_FLASH_MS as f64 / 1000.0 + 0.25);
        NSRunLoop::currentRunLoop().runUntilDate(&attesa);
        assert_color(
            layer_background(&button),
            style.background,
            "dopo il ritardo del lampo",
        );
    }

    #[test]
    fn test_base_scelta_e_lo_stato_attivo_del_ruolo() {
        // La base selezionata non e' piu' un bezelColor arancione scelto qui: e' lo stato
        // attivo del ruolo ProgrammerBase, come il 2º armato e il bit acceso.
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0));
            let controller = RpnController::new(
                [
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                ],
                ViewMode::Programmer,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            let stile_base = role_style(
                KeyRole::ProgrammerBase,
                ThemeAppearance::Dark,
                KeyVisualState::Rest,
            );
            let riquadro = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(48.0, 24.0));
            let mut basi = Vec::new();
            let mut chiavi = Vec::new();
            for titolo in ["HEX", "DEC", "OCT", "BIN"] {
                let btn =
                    RpnKeyButton::bare(KeyRole::ProgrammerBase, stile_base, titolo, riquadro, mtm);
                btn.setTitle(&NSString::from_str(titolo));
                basi.push(btn.clone().into_super());
                chiavi.push(btn);
            }

            let dummy = NSButton::new(mtm);
            controller.attach_views(AttachedViews {
                window: None,
                toggle_button: dummy.clone(),
                second_button: dummy.clone(),
                angle_button: dummy.clone(),
                scientific_buttons: Vec::new(),
                keypad_buttons: Vec::new(),
                capsule_buttons: Vec::new(),
                memory_buttons: Vec::new(),
                separators: Vec::new(),
                programmer_hex_buttons: Vec::new(),
                programmer_bit_op_buttons: Vec::new(),
                programmer_base_buttons: basi,
                programmer_bit_buttons: Vec::new(),
                view_mode_menu_item: None,
                appearance_menu_item: None,
            });

            // All'avvio la base salvata e' DEC: quella accesa, le altre a riposo.
            controller.update_display();
            let attivo = role_style(
                KeyRole::ProgrammerBase,
                ThemeAppearance::Dark,
                KeyVisualState::Active,
            )
            .background;
            assert_color(layer_background(&chiavi[1]), attivo, "DEC selezionata");
            assert_color(
                layer_background(&chiavi[0]),
                stile_base.background,
                "HEX non selezionata",
            );

            // Cambiando base si sposta lo stato attivo, come con il clic.
            controller.handle_base_action("HEX");
            controller.update_display();
            assert_color(layer_background(&chiavi[0]), attivo, "HEX selezionata");
            assert_color(
                layer_background(&chiavi[1]),
                stile_base.background,
                "DEC torna a riposo",
            );
        })
    }

    #[test]
    fn test_scorciatoia_accende_scientifici_e_capsule() {
        // I tasti scientifici e le capsule ora si dipingono per ruolo come il tastierino,
        // quindi anche le loro scorciatoie (⌥u = x², ⌥s = sin, STO, RCL) accendono il tasto.
        // Il caso che conta: col 2º il tasto scientifico esegue l'azione inversa, e il lampo
        // deve riconoscere anche quella.
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0));
            let controller = RpnController::new(
                [
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                ],
                ViewMode::Scientific,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            let frame = NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(92.0, 76.0));
            let stile_sci = role_style(
                KeyRole::Scientific,
                ThemeAppearance::Dark,
                KeyVisualState::Rest,
            );
            let sci = RpnKeyButton::bare(KeyRole::Scientific, stile_sci, "x²", frame, mtm);
            sci.set_second_action("√x");
            assert_eq!(
                sci.action(),
                "x²",
                "l'azione a riposo e' quella del livello 1"
            );
            assert!(sci.matches_action("x²"), "il livello 1 si riconosce");
            assert!(sci.matches_action("√x"), "il livello 2º si riconosce");

            let stile_cap = role_style(
                KeyRole::Capsule,
                ThemeAppearance::Dark,
                KeyVisualState::Rest,
            );
            let capsula = RpnKeyButton::bare(KeyRole::Capsule, stile_cap, "STO", frame, mtm);

            let dummy = NSButton::new(mtm);
            controller.attach_views(AttachedViews {
                window: None,
                toggle_button: dummy.clone(),
                second_button: dummy.clone(),
                angle_button: dummy.clone(),
                scientific_buttons: vec![sci.clone().into_super()],
                keypad_buttons: Vec::new(),
                capsule_buttons: vec![capsula.clone().into_super()],
                memory_buttons: Vec::new(),
                separators: Vec::new(),
                programmer_hex_buttons: Vec::new(),
                programmer_bit_op_buttons: Vec::new(),
                programmer_base_buttons: Vec::new(),
                programmer_bit_buttons: Vec::new(),
                view_mode_menu_item: None,
                appearance_menu_item: None,
            });

            controller.handle_action("√x");
            assert_color(
                layer_background(&sci),
                stile_sci.pressed_background,
                "scorciatoia del livello 2º: il tasto scientifico deve accendersi",
            );
            assert_color(
                layer_background(&capsula),
                stile_cap.background,
                "scorciatoia scientifica: la capsula non deve accendersi",
            );

            controller.handle_action("STO");
            assert_color(
                layer_background(&capsula),
                stile_cap.pressed_background,
                "scorciatoia STO: la capsula deve accendersi",
            );
        })
    }

    fn action_for_test_spec(spec: &ButtonSpec, mode: ViewMode) -> &'static str {
        match spec.title {
            "2º" => "2º",
            "Std" | "Sci" | "Prog" => "toggle_view",
            "DEG" | "RAD" | "GRAD" => "deg_rad_toggle",
            "C" if mode == ViewMode::Programmer => "C_hex",
            _ if spec.shortcut.starts_with("bit ") => spec.shortcut,
            title => title,
        }
    }

    fn setup_all_buttons_for_mode(
        controller: &Retained<RpnController>,
        mode: ViewMode,
        mtm: MainThreadMarker,
    ) -> Vec<Retained<RpnKeyButton>> {
        let appearance = ThemeAppearance::Dark;
        let mut all_buttons = Vec::new();

        // 1. Tasti tastierino
        let kp_specs = keypad_button_specs_for_mode(mode);
        let mut keypad_buttons = Vec::with_capacity(kp_specs.len());
        for (idx, spec) in kp_specs.iter().enumerate() {
            let role = role_for_button(spec.title, spec.is_orange);
            let style = role_style(role, appearance, KeyVisualState::Rest);
            let tasto: &'static str = if idx == BACKSPACE_BUTTON_INDEX {
                "⌫"
            } else if idx == DIGIT_1_BUTTON_INDEX {
                "1"
            } else if idx == DIGIT_2_BUTTON_INDEX {
                "2"
            } else {
                spec.title
            };
            let button =
                RpnKeyButton::new_key(role, style, tasto, spec, controller, sel!(pressed:), mtm);
            if idx == BACKSPACE_BUTTON_INDEX {
                button.set_second_action("CLX");
            } else if idx == DIGIT_1_BUTTON_INDEX {
                button.set_second_action("π");
            } else if idx == DIGIT_2_BUTTON_INDEX {
                button.set_second_action("e");
            }
            all_buttons.push(button.clone());
            keypad_buttons.push(button.into_super());
        }

        // 2. Capsule
        let cap_specs = capsule_button_specs_for_mode(mode);
        let mut capsule_buttons = Vec::with_capacity(cap_specs.len());
        let cat = catalog_for_view(mode);
        for spec in cap_specs.iter() {
            let role = KeyRole::Capsule;
            let style = role_style(role, appearance, KeyVisualState::Rest);
            let action_str = cat
                .iter()
                .find(|e| e.primary_label == spec.title)
                .map(|e| e.primary_action.as_action_str())
                .unwrap_or(spec.title);
            let button = RpnKeyButton::new_key(
                role,
                style,
                action_str,
                spec,
                controller,
                sel!(pressed:),
                mtm,
            );
            all_buttons.push(button.clone());
            capsule_buttons.push(button.into_super());
        }

        // 3. Tasti memoria (non hanno scorciatoia ma fanno parte della tavola)
        let mem_specs = memory_button_specs_for_mode(mode);
        let mut memory_buttons = Vec::with_capacity(mem_specs.len());
        for spec in mem_specs.iter() {
            let role = KeyRole::Capsule;
            let style = role_style(role, appearance, KeyVisualState::Rest);
            let action_str = cat
                .iter()
                .find(|e| e.primary_label == spec.title)
                .map(|e| e.primary_action.as_action_str())
                .unwrap_or(spec.title);
            let button = RpnKeyButton::new_key(
                role,
                style,
                action_str,
                spec,
                controller,
                sel!(pressed:),
                mtm,
            );
            all_buttons.push(button.clone());
            memory_buttons.push(button.into_super());
        }

        // 4. Commutatore vista, 2º e angolo
        let toggle_spec = toggle_button_spec(mode);
        let toggle_btn = RpnKeyButton::new_key(
            KeyRole::Toggle,
            role_style(KeyRole::Toggle, appearance, KeyVisualState::Rest),
            "toggle_view",
            &toggle_spec,
            controller,
            sel!(pressed:),
            mtm,
        );
        all_buttons.push(toggle_btn.clone());

        let sec_spec = second_button_spec_for_mode(mode);
        let second_btn = RpnKeyButton::new_key(
            KeyRole::Second,
            role_style(KeyRole::Second, appearance, KeyVisualState::Rest),
            "2º",
            &sec_spec,
            controller,
            sel!(pressed:),
            mtm,
        );
        all_buttons.push(second_btn.clone());

        let angle_spec = angle_button_spec_for_mode(mode, AngleMode::Deg);
        let angle_btn = RpnKeyButton::new_key(
            KeyRole::Angle,
            role_style(KeyRole::Angle, appearance, KeyVisualState::Rest),
            "deg_rad_toggle",
            &angle_spec,
            controller,
            sel!(pressed:),
            mtm,
        );
        all_buttons.push(angle_btn.clone());

        // 5. Scientifici
        let mut scientific_buttons = Vec::new();
        if mode == ViewMode::Scientific {
            let sci_specs = scientific_button_specs();
            for (slot_idx, spec) in sci_specs.iter().enumerate() {
                let slot = &SCI_SLOTS[slot_idx];
                let role = KeyRole::Scientific;
                let style = role_style(role, appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    role,
                    style,
                    slot.level1_title,
                    spec,
                    controller,
                    sel!(pressedSci:),
                    mtm,
                );
                button.setTag(slot_idx as isize);
                button.set_second_action(slot.level2_title);
                all_buttons.push(button.clone());
                scientific_buttons.push(button.into_super());
            }
        }

        // 6. Programmatore: hex, bit op, base, bit
        let mut programmer_hex_buttons = Vec::new();
        let mut programmer_bit_op_buttons = Vec::new();
        let mut programmer_base_buttons = Vec::new();
        let mut programmer_bit_buttons = Vec::new();

        if mode == ViewMode::Programmer {
            for spec in hex_button_specs().iter() {
                let role = KeyRole::Digit;
                let style = role_style(role, appearance, KeyVisualState::Rest);
                let tasto = if spec.title == "C" {
                    "C_hex"
                } else {
                    spec.title
                };
                let button = RpnKeyButton::new_key(
                    role,
                    style,
                    tasto,
                    spec,
                    controller,
                    sel!(pressedHex:),
                    mtm,
                );
                all_buttons.push(button.clone());
                programmer_hex_buttons.push(button.into_super());
            }

            for spec in bit_op_button_specs().iter() {
                let role = KeyRole::Operator;
                let style = role_style(role, appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    role,
                    style,
                    spec.title,
                    spec,
                    controller,
                    sel!(pressed:),
                    mtm,
                );
                all_buttons.push(button.clone());
                programmer_bit_op_buttons.push(button.into_super());
            }

            for spec in base_button_specs().iter() {
                let role = KeyRole::ProgrammerBase;
                let style = role_style(role, appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    role,
                    style,
                    spec.title,
                    spec,
                    controller,
                    sel!(pressedBase:),
                    mtm,
                );
                all_buttons.push(button.clone());
                programmer_base_buttons.push(button.into_super());
            }

            for (idx, spec) in bit_row_specs().iter().enumerate() {
                let bit_idx = (63 - idx) as isize;
                let role = KeyRole::ProgrammerBit;
                let style = role_style(role, appearance, KeyVisualState::Rest);
                let button = RpnKeyButton::new_key(
                    role,
                    style,
                    BIT_SHORTCUTS[idx],
                    spec,
                    controller,
                    sel!(pressedBit:),
                    mtm,
                );
                button.setTag(bit_idx);
                all_buttons.push(button.clone());
                programmer_bit_buttons.push(button.into_super());
            }
        }

        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: toggle_btn.into_super(),
            second_button: second_btn.into_super(),
            angle_button: angle_btn.into_super(),
            scientific_buttons,
            keypad_buttons,
            capsule_buttons,
            memory_buttons,
            separators: Vec::new(),
            programmer_hex_buttons,
            programmer_bit_op_buttons,
            programmer_base_buttons,
            programmer_bit_buttons,
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        all_buttons
    }

    #[test]
    fn test_tutte_le_scorciatoie_accendono_il_lampo_in_tutte_le_viste() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0));

            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let controller = RpnController::new(
                    [
                        create_display_row(rect, &font, mtm),
                        create_display_row(rect, &font, mtm),
                        create_display_row(rect, &font, mtm),
                        create_display_row(rect, &font, mtm),
                    ],
                    mode,
                    AngleMode::Deg,
                    Base::Dec,
                    AppearanceMode::System,
                    DisplayStyle::default(),
                    mtm,
                );

                let all_buttons = setup_all_buttons_for_mode(&controller, mode, mtm);
                let table_buttons = buttons_for_view(mode);

                for btn in &table_buttons {
                    if btn.shortcut.is_empty() {
                        continue;
                    }

                    controller.apply_view_mode(mode, false);

                    let action = action_for_test_spec(btn, mode);
                    let target_btn = all_buttons
                        .iter()
                        .find(|b| {
                            let frame = b.frame();
                            (frame.origin.x - btn.x).abs() < 1e-3
                                && (frame.origin.y - btn.y).abs() < 1e-3
                        })
                        .unwrap_or_else(|| {
                            // Diagnosi: elenca i pulsanti creati sulla stessa riga, cosi' il
                            // messaggio dice DOVE sono finiti, non solo dove li cercavamo.
                            let mut stessa_riga: Vec<String> = all_buttons
                                .iter()
                                .map(|b| b.frame())
                                .filter(|f| (f.origin.y - btn.y).abs() < 1.0)
                                .map(|f| format!("x={:.1}", f.origin.x))
                                .collect();
                            stessa_riga.sort();
                            panic!(
                                "In {mode:?}, non trovato il pulsante '{}' alle coordinate ({}, {}); \
                                 sulla stessa riga (y={}) ci sono: {}",
                                btn.title,
                                btn.x,
                                btn.y,
                                btn.y,
                                stessa_riga.join(", ")
                            )
                        });

                    let style = target_btn.style();
                    assert_color(
                        layer_background(target_btn),
                        style.background,
                        &format!(
                            "{mode:?} - {}: prima del lampo deve essere a riposo",
                            btn.title
                        ),
                    );

                    controller.handle_action(action);

                    let expected_color = if btn.title == "2º" {
                        role_style(KeyRole::Second, ThemeAppearance::Dark, KeyVisualState::Rest)
                            .pressed_background
                    } else {
                        target_btn.style().pressed_background
                    };

                    assert_color(
                        layer_background(target_btn),
                        expected_color,
                        &format!(
                            "{mode:?} - {}: azione '{}' (scorciatoia '{}') deve accendere il tasto",
                            btn.title, action, btn.shortcut
                        ),
                    );

                    target_btn.release_feedback();
                }
            }
        });
    }

    #[test]
    fn test_programmatore_clic_secondo_accende_lampo_e_arma() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0));

            // 1. Programmatore: clic 2º accende il lampo e arma lo stato (fase 9m2f: ⌫ ha seconda funzione CLX)
            let controller_prog = RpnController::new(
                [
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                ],
                ViewMode::Programmer,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            let buttons_prog =
                setup_all_buttons_for_mode(&controller_prog, ViewMode::Programmer, mtm);
            let sec_btn_prog = buttons_prog
                .iter()
                .find(|b| b.action() == "2º")
                .expect("tasto 2º presente");
            let style_prog = sec_btn_prog.style();

            controller_prog.handle_action("2º");
            assert_color(
                layer_background(sec_btn_prog),
                style_prog.pressed_background,
                "nel programmatore il tasto 2º deve accendersi",
            );
            assert!(
                *controller_prog.ivars().second_function.borrow(),
                "nel programmatore il tasto 2º deve armare lo stato (fase 9m2f)"
            );
            sec_btn_prog.release_feedback();

            // 2. Standard: clic 2º accende il lampo e arma lo stato
            let controller_std = RpnController::new(
                [
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                ],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            let buttons_std = setup_all_buttons_for_mode(&controller_std, ViewMode::Standard, mtm);
            let sec_btn_std = buttons_std
                .iter()
                .find(|b| b.action() == "2º")
                .expect("tasto 2º presente");
            let style_std = sec_btn_std.style();

            controller_std.handle_action("2º");
            assert_color(
                layer_background(sec_btn_std),
                style_std.pressed_background,
                "nello standard il tasto 2º deve accendersi",
            );
            assert!(
                *controller_std.ivars().second_function.borrow(),
                "nello standard il tasto 2º deve armare lo stato"
            );
            sec_btn_std.release_feedback();

            // 3. Scientifica: clic 2º accende il lampo e arma lo stato
            let controller_sci = RpnController::new(
                [
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                    create_display_row(rect, &font, mtm),
                ],
                ViewMode::Scientific,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            let buttons_sci =
                setup_all_buttons_for_mode(&controller_sci, ViewMode::Scientific, mtm);
            let sec_btn_sci = buttons_sci
                .iter()
                .find(|b| b.action() == "2º")
                .expect("tasto 2º presente");
            let style_sci = sec_btn_sci.style();

            controller_sci.handle_action("2º");
            assert_color(
                layer_background(sec_btn_sci),
                style_sci.pressed_background,
                "nella scientifica il tasto 2º deve accendersi",
            );
            assert!(
                *controller_sci.ivars().second_function.borrow(),
                "nella scientifica il tasto 2º deve armare lo stato"
            );
            sec_btn_sci.release_feedback();
        });
    }

    #[test]
    fn test_il_tasto_sovrascrive_mousedown() {
        // Il lampo parte da `mouseDown:`: se la sottoclasse non registrasse il proprio
        // metodo, il tasto userebbe quello di NSButton e alla pressione non cambierebbe
        // niente — un difetto che nessun confronto di colori prenderebbe.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let style = role_style(
            KeyRole::Operator,
            ThemeAppearance::Dark,
            KeyVisualState::Rest,
        );
        let frame = NSRect::new(NSPoint::new(16.0, 16.0), NSSize::new(92.0, 76.0));
        let button = RpnKeyButton::bare(KeyRole::Operator, style, "÷", frame, mtm);

        let classe = objc2::runtime::AnyClass::get(c"RpnKeyButton").expect("classe registrata");
        assert!(
            std::ptr::eq(AnyObject::class(&button), classe),
            "il tasto deve essere un'istanza della classe che dichiara mouseDown:"
        );
        let propria = classe
            .instance_method(sel!(mouseDown:))
            .expect("mouseDown: nella classe del tasto")
            .implementation() as usize;
        let ereditata = objc2::runtime::AnyClass::get(c"NSButton")
            .expect("NSButton registrata")
            .instance_method(sel!(mouseDown:))
            .expect("mouseDown: in NSButton")
            .implementation() as usize;
        assert_ne!(
            propria, ereditata,
            "RpnKeyButton deve avere un mouseDown: proprio, o il lampo di pressione non parte"
        );
    }

    #[test]
    fn test_button_counts_scientific_and_programmer() {
        let sci_buttons = buttons_for_view(ViewMode::Scientific);
        assert_eq!(
            sci_buttons.len(),
            49,
            "La vista scientifica deve avere esattamente 49 pulsanti (25 tastierino + 5 capsule + 4 memoria + 12 scientifici + 1 commutatore sci + 1 tasto 2º + 1 tasto angolo)"
        );

        let prog_buttons = buttons_for_view(ViewMode::Programmer);
        assert_eq!(
            prog_buttons.len(),
            115,
            "La vista programmatore deve avere esattamente 115 pulsanti (26 tastierino [20 std + 6 hex] + 9 operazioni bit + 5 capsule + 4 memoria + 4 basi + 64 parola bit + 1 commutatore + 1 tasto 2º + 1 tasto angolo)"
        );

        let std_buttons = buttons_for_view(ViewMode::Standard);
        assert_eq!(
            std_buttons.len(),
            37,
            "La vista standard deve avere esattamente 37 pulsanti (25 tastierino + 5 capsule + 4 memoria + 1 commutatore + 1 tasto 2º + 1 tasto angolo)"
        );

        // Verifica che ogni pulsante abbia titolo, tooltip con em-dash e scorciatoia
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            for btn in buttons_for_view(mode) {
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
            }
        }

        // Verifica che i 12 tasti scientifici portino esattamente due etichette distinte ciascuno
        assert_eq!(
            SCI_SLOTS.len(),
            12,
            "Devono esserci esattamente 12 slot scientifici"
        );
        for slot in &SCI_SLOTS {
            assert!(
                !slot.level1_title.is_empty(),
                "Slot {} deve avere un'etichetta per il livello 1",
                slot.slot + 1
            );
            assert!(
                !slot.level2_title.is_empty(),
                "Slot {} deve avere un'etichetta per il livello 2",
                slot.slot + 1
            );
            assert_ne!(
                slot.level1_title,
                slot.level2_title,
                "Slot {} deve avere etichette distinte per i due livelli",
                slot.slot + 1
            );
            assert!(
                slot.tooltip.contains(slot.level1_desc),
                "Tooltip dello slot {} deve citare la funzione livello 1",
                slot.slot + 1
            );
            assert!(
                slot.tooltip.contains(slot.level2_desc),
                "Tooltip dello slot {} deve citare la funzione livello 2",
                slot.slot + 1
            );
            assert!(
                slot.tooltip.contains(" · con 2º: "),
                "Tooltip dello slot {} deve contenere il separatore ' · con 2º: '",
                slot.slot + 1
            );
        }
    }

    #[test]
    fn test_scientific_slot_action_resolution_independent_of_title() {
        assert_eq!(
            SCI_SLOTS.len(),
            12,
            "Devono esserci esattamente 12 slot scientifici"
        );
        for slot_idx in 0..12 {
            // Risoluzione azione livello 1
            let act1 = scientific_action_for_slot(slot_idx, false)
                .expect("Azione livello 1 deve essere definita");
            let op1 =
                action_to_op(act1).expect("Azione livello 1 deve mappare su un'operazione valida");

            // Risoluzione azione livello 2
            let act2 = scientific_action_for_slot(slot_idx, true)
                .expect("Azione livello 2 deve essere definita");
            let op2 =
                action_to_op(act2).expect("Azione livello 2 deve mappare su un'operazione valida");

            // scientific_op_for_slot deve restituire le medesime operazioni
            assert_eq!(scientific_op_for_slot(slot_idx, false), Some(op1));
            assert_eq!(scientific_op_for_slot(slot_idx, true), Some(op2));

            // I due livelli devono essere distinti
            assert_ne!(act1, act2);
            assert_ne!(op1, op2);

            // Prova che il titolo multilinea a video ("sin⁻¹\nsin") NON può essere risolto
            // da action_to_op: la risoluzione del clic DEVE usare slot + livello, mai il titolo.
            let displayed_multiline_title = format!("{act2}\n{act1}");
            assert!(
                action_to_op(&displayed_multiline_title).is_none(),
                "Il titolo visualizzato a due righe '{displayed_multiline_title}' non deve essere risolvibile da action_to_op"
            );
        }
    }

    #[test]
    fn test_second_button_yellow_and_spec() {
        let spec = second_button_spec(true);
        assert_eq!(spec.title, "2º");
        assert_eq!(spec.shortcut, "⌥2");
        assert!(
            spec.tooltip
                .contains("seconda funzione: inverte i tasti scientifici — ⌥2")
        );
        assert_eq!(spec.x, 16.0);
        assert_eq!(spec.y, SECOND_BUTTON_Y);
        assert_eq!(spec.width, SECOND_BUTTON_WIDTH);
        assert_eq!(spec.height, SECOND_BUTTON_HEIGHT);

        // Specifica per vista standard (sopra il tasto di divisione)
        let spec_std = second_button_spec(false);
        assert_eq!(spec_std.title, "2º");
        assert_eq!(spec_std.shortcut, "⌥2");
        assert!(
            spec_std
                .tooltip
                .contains("seconda funzione: attiva CLX — ⌥2")
        );
        assert_eq!(spec_std.x, BASE_SECOND_BUTTON_X);
        assert_eq!(spec_std.y, BASE_SECOND_BUTTON_Y);
        assert_eq!(spec_std.width, BASE_SECOND_BUTTON_WIDTH);
        assert_eq!(spec_std.height, BASE_SECOND_BUTTON_HEIGHT);

        // Verifica costanti RGB dello scuro di contrasto #1e1e1e
        assert_eq!(DARK_SECOND_RED, 0.1176);
        assert_eq!(DARK_SECOND_GREEN, 0.1176);
        assert_eq!(DARK_SECOND_BLUE, 0.1176);

        let mtm = unsafe { objc2_foundation::MainThreadMarker::new_unchecked() };
        let button = NSButton::new(mtm);
        let dark_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) };
        button.setAppearance(dark_aqua.as_deref());
        button.setFrame(NSRect::new(
            NSPoint::new(spec.x, spec.y),
            NSSize::new(spec.width, spec.height),
        ));

        // 1. Verifica che il frame coincida esattamente con il rettangolo 40x28 a y = 524
        let frame = button.frame();
        assert_eq!(frame.origin.x, 16.0);
        assert_eq!(frame.origin.y, 560.0);
        assert_eq!(frame.size.width, 40.0);
        assert_eq!(frame.size.height, 28.0);

        // Colore giallo sRGB fisso atteso
        let expected_yellow = second_button_color()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB system yellow");

        // 2. A riposo: bezel giallo di sistema Apple, testo scuro #1e1e1e
        update_second_button_appearance(&button, false);
        let color_rest = button.bezelColor().expect("bezelColor a riposo");
        let srgb_rest = color_rest
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("conversione sRGB bezel a riposo");
        assert!(
            (srgb_rest.redComponent() - expected_yellow.redComponent()).abs() < 1e-4,
            "Red a riposo: {} != {}",
            srgb_rest.redComponent(),
            expected_yellow.redComponent()
        );
        assert!(
            (srgb_rest.greenComponent() - expected_yellow.greenComponent()).abs() < 1e-4,
            "Green a riposo: {} != {}",
            srgb_rest.greenComponent(),
            expected_yellow.greenComponent()
        );
        assert!(
            (srgb_rest.blueComponent() - expected_yellow.blueComponent()).abs() < 1e-4,
            "Blue a riposo: {} != {}",
            srgb_rest.blueComponent(),
            expected_yellow.blueComponent()
        );

        // Verifica colore del testo attribuito a riposo: scuro #1e1e1e
        let title_rest = button.attributedTitle();
        let text_color_rest = color_at_index(&title_rest, 0)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB testo a riposo");
        assert!((text_color_rest.redComponent() - DARK_SECOND_RED).abs() < 1e-3);
        assert!((text_color_rest.greenComponent() - DARK_SECOND_GREEN).abs() < 1e-3);
        assert!((text_color_rest.blueComponent() - DARK_SECOND_BLUE).abs() < 1e-3);

        // 3. Attivo: inversione completa — bezel scuro #1e1e1e, testo giallo di sistema Apple
        update_second_button_appearance(&button, true);
        let color_active = button.bezelColor().expect("bezelColor attivo");
        let r_active = color_active.redComponent();
        let g_active = color_active.greenComponent();
        let b_active = color_active.blueComponent();
        assert!(
            (r_active - DARK_SECOND_RED).abs() < 1e-3,
            "Red attivo: {r_active} != {DARK_SECOND_RED}"
        );
        assert!(
            (g_active - DARK_SECOND_GREEN).abs() < 1e-3,
            "Green attivo: {g_active} != {DARK_SECOND_GREEN}"
        );
        assert!(
            (b_active - DARK_SECOND_BLUE).abs() < 1e-3,
            "Blue attivo: {b_active} != {DARK_SECOND_BLUE}"
        );

        // Verifica colore del testo attribuito attivo: giallo di sistema Apple
        let title_active = button.attributedTitle();
        let text_color_active = color_at_index(&title_active, 0)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB testo attivo");
        assert!(
            (text_color_active.redComponent() - expected_yellow.redComponent()).abs() < 1e-4,
            "Red testo attivo: {} != {}",
            text_color_active.redComponent(),
            expected_yellow.redComponent()
        );
        assert!(
            (text_color_active.greenComponent() - expected_yellow.greenComponent()).abs() < 1e-4,
            "Green testo attivo: {} != {}",
            text_color_active.greenComponent(),
            expected_yellow.greenComponent()
        );
        assert!(
            (text_color_active.blueComponent() - expected_yellow.blueComponent()).abs() < 1e-4,
            "Blue testo attivo: {} != {}",
            text_color_active.blueComponent(),
            expected_yellow.blueComponent()
        );

        // 4. Verifica inversione netta tra i due stati
        assert!((srgb_rest.redComponent() - r_active).abs() > 0.5);
        assert!((srgb_rest.greenComponent() - g_active).abs() > 0.5);
    }

    #[test]
    fn test_no_button_overlaps_all_views() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let width = mode.window_width();
            let height = mode.window_height();
            let buttons = buttons_for_view(mode);

            // Verifica che ogni pulsante stia dentro la finestra
            for btn in &buttons {
                assert!(
                    btn.x >= 0.0,
                    "Pulsante '{}' in {:?} esce a sinistra: x = {}",
                    btn.title,
                    mode,
                    btn.x
                );
                assert!(
                    btn.x + btn.width <= width,
                    "Pulsante '{}' in {:?} esce a destra: x + w = {} > {}",
                    btn.title,
                    mode,
                    btn.x + btn.width,
                    width
                );
                assert!(
                    btn.y >= 0.0,
                    "Pulsante '{}' in {:?} esce in basso: y = {}",
                    btn.title,
                    mode,
                    btn.y
                );
                assert!(
                    btn.y + btn.height <= height,
                    "Pulsante '{}' in {:?} esce in alto: y + h = {} > {}",
                    btn.title,
                    mode,
                    btn.y + btn.height,
                    height
                );
            }

            // Verifica che nessuna coppia di pulsanti si intersechi
            for i in 0..buttons.len() {
                for j in (i + 1)..buttons.len() {
                    let b1 = &buttons[i];
                    let b2 = &buttons[j];

                    let intersects = b1.x < b2.x + b2.width
                        && b1.x + b1.width > b2.x
                        && b1.y < b2.y + b2.height
                        && b1.y + b1.height > b2.y;

                    assert!(
                        !intersects,
                        "Sovrapposizione rilevata in vista {:?} tra '{}' ({}, {}, {}, {}) e '{}' ({}, {}, {}, {})",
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
    fn test_base_buttons_exist_and_tooltips() {
        let bases = base_button_specs();
        assert_eq!(bases.len(), 4, "Devono esserci esattamente 4 tasti base");
        let titles: Vec<&str> = bases.iter().map(|b| b.title).collect();
        assert_eq!(titles, vec!["HEX", "DEC", "OCT", "BIN"]);

        for btn in &bases {
            assert!(!btn.title.is_empty());
            assert!(!btn.tooltip.is_empty());
            assert!(
                btn.tooltip.contains(" — "),
                "Tooltip deve contenere em-dash nel formato 'descrizione — scorciatoia': {}",
                btn.tooltip
            );
            assert!(!btn.shortcut.is_empty());
        }
    }

    #[test]
    fn test_bit_row_has_64_elements() {
        let bits = bit_row_specs();
        assert_eq!(
            bits.len(),
            64,
            "La parola a 64 bit deve avere esattamente 64 elementi"
        );

        for (idx, btn) in bits.iter().enumerate() {
            let bit_idx = 63 - idx;
            assert!(
                btn.tooltip.contains(&format!("bit {bit_idx}")),
                "Tooltip deve contenere 'bit {bit_idx}': {}",
                btn.tooltip
            );
            assert!(
                btn.tooltip.contains(" — "),
                "Tooltip deve contenere em-dash: {}",
                btn.tooltip
            );
            assert_eq!(btn.width, BIT_BUTTON_WIDTH);
            assert_eq!(btn.height, 22.0);
            assert_eq!(btn.y, 564.0);
        }
    }

    #[test]
    fn test_scientific_two_levels_and_no_shortcut_collisions() {
        let l1 = scientific_button_specs_level(false);
        let l2 = scientific_button_specs_level(true);

        assert_eq!(l1.len(), 12, "Livello 1 deve avere esattamente 12 tasti");
        assert_eq!(l2.len(), 12, "Livello 2 deve avere esattamente 12 tasti");

        let mut shortcuts_l1 = HashSet::new();
        let mut shortcuts_l2 = HashSet::new();

        for i in 0..12 {
            let b1 = &l1[i];
            let b2 = &l2[i];

            // Posizioni fisiche identiche tra i due livelli
            assert_eq!(
                (b1.x, b1.y, b1.width, b1.height),
                (b2.x, b2.y, b2.width, b2.height),
                "La posizione fisica del tasto {} deve coincidere tra i due livelli",
                i + 1
            );

            // Titoli diversi
            assert_ne!(
                b1.title,
                b2.title,
                "Il titolo del tasto {} deve cambiare tra i livelli",
                i + 1
            );

            // Entrambi mappano su operazioni RPN valide
            assert!(
                action_to_op(b1.title).is_some(),
                "Livello 1 '{}' deve mappare su un'operazione valida",
                b1.title
            );
            assert!(
                action_to_op(b2.title).is_some(),
                "Livello 2 '{}' deve mappare su un'operazione valida",
                b2.title
            );

            // Tooltip nel formato richiesto
            assert!(b1.tooltip.contains(" — "));
            assert!(b2.tooltip.contains(" — "));

            // Scorciatoie
            assert!(
                shortcuts_l1.insert(b1.shortcut),
                "Scorciatoia duplicata in livello 1: {}",
                b1.shortcut
            );
            assert!(
                shortcuts_l2.insert(b2.shortcut),
                "Scorciatoia duplicata in livello 2: {}",
                b2.shortcut
            );
        }

        // Verifica che le scorciatoie del livello 2 non collidano con quelle del livello 1
        let intersection: Vec<_> = shortcuts_l1.intersection(&shortcuts_l2).copied().collect();
        assert!(
            intersection.is_empty(),
            "Le scorciatoie del livello 2 non devono collidere con quelle del livello 1: {:?}",
            intersection
        );

        // Verifica unicità globale di tutte le scorciatoie Option registrate nell'app
        let all_option_keys = [
            // Livello 1 (12)
            "u", "3", "w", "d", "x", "s", "c", "t", "h", "o", "z", "i", // Livello 2 (12)
            "q", "b", "y", "g", "l", "j", "k", "v", "4", "5", "6", "f",
            // Costanti e notazione (3)
            "p", "e", "n", // Registri (2)
            "m", "r", // Tasto 2º (1)
            "2", // Tasto Angolo (1)
            "a",
        ];
        let mut seen = HashSet::new();
        for key in all_option_keys {
            assert!(seen.insert(key), "Scorciatoia Option duplicata: {key}");
            assert!(
                option_key_to_action(key).is_some(),
                "Tasto Option '{key}' non mappato"
            );
        }
        assert_eq!(
            seen.len(),
            31,
            "Devono esserci esattamente 31 scorciatoie Option distinte"
        );
    }

    #[test]
    fn test_angle_button_exists_and_tooltip() {
        let deg_spec = angle_button_spec(AngleMode::Deg);
        assert_eq!(deg_spec.title, "DEG");
        assert!(deg_spec.tooltip.contains("radianti"));
        assert_eq!(deg_spec.shortcut, "⌥A");
        assert_eq!(deg_spec.x, 108.0);
        assert_eq!(deg_spec.y, 560.0);
        assert_eq!(deg_spec.width, 40.0);
        assert_eq!(deg_spec.height, 28.0);

        let rad_spec = angle_button_spec(AngleMode::Rad);
        assert_eq!(rad_spec.title, "RAD");
        assert!(rad_spec.tooltip.contains("gradi centesimali"));
        assert_eq!(rad_spec.shortcut, "⌥A");
        assert_eq!(rad_spec.x, 108.0);
        assert_eq!(rad_spec.y, 560.0);
        assert_eq!(rad_spec.width, 40.0);
        assert_eq!(rad_spec.height, 28.0);

        let grad_spec = angle_button_spec(AngleMode::Grad);
        assert_eq!(grad_spec.title, "GRAD");
        assert!(grad_spec.tooltip.contains("gradi"));
        assert_eq!(grad_spec.shortcut, "⌥A");
        assert_eq!(grad_spec.x, 108.0);
        assert_eq!(grad_spec.y, 560.0);
        assert_eq!(grad_spec.width, 40.0);
        assert_eq!(grad_spec.height, 28.0);

        // La scritta del commutatore deve ENTRARE nel tasto. A 9,5 punti era piu' larga dei
        // 64 punti disponibili e AppKit la tagliava con i puntini di sospensione: la misura
        // e' quella della tavola e il test la controlla, cosi' non puo' sfuggire di nuovo.
        let larghezza_angolo =
            measure_text_width(angle_button_title(AngleMode::Grad), ANGLE_BUTTON_FONT_SIZE);
        assert!(
            larghezza_angolo + 6.0 <= ANGLE_BUTTON_WIDTH,
            "la scritta del commutatore misura {larghezza_angolo} px e non entra nei {ANGLE_BUTTON_WIDTH} del tasto"
        );
    }

    #[test]
    fn test_angle_button_fits_grad_text_width() {
        // Si misura la stringa che il tasto DISEGNA con il font con cui la disegna.
        // Prima si misurava il tooltip («deg rad grad» a 9,5pt = 59,30pt): non e' quello che
        // deve entrare nel tasto, ed era il motivo per cui l'angolo era largo 64 punti.
        let text_w =
            measure_text_width(angle_button_title(AngleMode::Grad), ANGLE_BUTTON_FONT_SIZE);
        assert!(
            text_w < ANGLE_BUTTON_WIDTH,
            "Il testo dell'angolo ({text_w}) deve essere minore della larghezza del pulsante ({ANGLE_BUTTON_WIDTH})"
        );
        let margin = ANGLE_BUTTON_WIDTH - text_w;
        assert!(
            margin >= 3.0,
            "Margine bezel per il testo dell'angolo deve essere almeno 3pt (trovato {margin:.2}pt)"
        );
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

        // 12 funzioni scientifiche Livello 1
        assert_eq!(action_to_op("x²"), Some(Op::Square));
        assert_eq!(action_to_op("sq"), Some(Op::Square));
        assert_eq!(action_to_op("x³"), Some(Op::Cube));
        assert_eq!(action_to_op("cube"), Some(Op::Cube));
        assert_eq!(action_to_op("xʸ"), Some(Op::Pow));
        assert_eq!(action_to_op("pow"), Some(Op::Pow));
        assert_eq!(action_to_op("10ˣ"), Some(Op::Exp10));
        assert_eq!(action_to_op("exp10"), Some(Op::Exp10));
        assert_eq!(action_to_op("eˣ"), Some(Op::Exp));
        assert_eq!(action_to_op("e^x"), Some(Op::Exp));
        assert_eq!(action_to_op("exp"), Some(Op::Exp));
        assert_eq!(action_to_op("EE"), Some(Op::Ee));
        assert_eq!(action_to_op("ee"), Some(Op::Ee));
        assert_eq!(action_to_op("Exp"), Some(Op::Ee));
        assert_eq!(action_to_op("√"), Some(Op::Sqrt));
        assert_eq!(action_to_op("√x"), Some(Op::Sqrt));
        assert_eq!(action_to_op("sqrt"), Some(Op::Sqrt));
        assert_eq!(action_to_op("∛"), Some(Op::Cbrt));
        assert_eq!(action_to_op("∛x"), Some(Op::Cbrt));
        assert_eq!(action_to_op("cbrt"), Some(Op::Cbrt));
        assert_eq!(action_to_op("ln"), Some(Op::Ln));
        assert_eq!(action_to_op("log"), Some(Op::Log10));
        assert_eq!(action_to_op("sin"), Some(Op::Sin));
        assert_eq!(action_to_op("cos"), Some(Op::Cos));
        assert_eq!(action_to_op("tan"), Some(Op::Tan));
        assert_eq!(action_to_op("sinh"), Some(Op::Sinh));
        assert_eq!(action_to_op("cosh"), Some(Op::Cosh));
        assert_eq!(action_to_op("tanh"), Some(Op::Tanh));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(action_to_op("1/x"), Some(Op::Inv));
        assert_eq!(action_to_op("inv"), Some(Op::Inv));
        assert_eq!(action_to_op("ʸ√x"), Some(Op::NthRoot));
        assert_eq!(action_to_op("yroot"), Some(Op::NthRoot));
        assert_eq!(action_to_op("π"), Some(Op::Pi));
        assert_eq!(action_to_op("pi"), Some(Op::Pi));
        assert_eq!(action_to_op("e"), Some(Op::E));
        assert_eq!(action_to_op("x!"), Some(Op::Factorial));
        assert_eq!(action_to_op("fact"), Some(Op::Factorial));
        assert_eq!(action_to_op("!"), Some(Op::Factorial));
        assert_eq!(action_to_op("sin⁻¹"), Some(Op::Asin));
        assert_eq!(action_to_op("asin"), Some(Op::Asin));
        assert_eq!(action_to_op("cos⁻¹"), Some(Op::Acos));
        assert_eq!(action_to_op("acos"), Some(Op::Acos));
        assert_eq!(action_to_op("tan⁻¹"), Some(Op::Atan));
        assert_eq!(action_to_op("atan"), Some(Op::Atan));
        assert_eq!(action_to_op("sinh⁻¹"), Some(Op::Asinh));
        assert_eq!(action_to_op("asinh"), Some(Op::Asinh));
        assert_eq!(action_to_op("cosh⁻¹"), Some(Op::Acosh));
        assert_eq!(action_to_op("acosh"), Some(Op::Acosh));
        assert_eq!(action_to_op("tanh⁻¹"), Some(Op::Atanh));
        assert_eq!(action_to_op("atanh"), Some(Op::Atanh));

        // 9 operazioni sui bit
        assert_eq!(action_to_op("NOT"), Some(Op::BitNot));
        assert_eq!(action_to_op("not"), Some(Op::BitNot));
        assert_eq!(action_to_op("~"), Some(Op::BitNot));
        assert_eq!(action_to_op("AND"), Some(Op::BitAnd));
        assert_eq!(action_to_op("and"), Some(Op::BitAnd));
        assert_eq!(action_to_op("&"), Some(Op::BitAnd));
        assert_eq!(action_to_op("OR"), Some(Op::BitOr));
        assert_eq!(action_to_op("or"), Some(Op::BitOr));
        assert_eq!(action_to_op("|"), Some(Op::BitOr));
        assert_eq!(action_to_op("XOR"), Some(Op::BitXor));
        assert_eq!(action_to_op("xor"), Some(Op::BitXor));
        assert_eq!(action_to_op("^"), Some(Op::BitXor));
        assert_eq!(action_to_op("<<"), Some(Op::Shl));
        assert_eq!(action_to_op("shl"), Some(Op::Shl));
        assert_eq!(action_to_op(">>"), Some(Op::Shr));
        assert_eq!(action_to_op("shr"), Some(Op::Shr));
        assert_eq!(action_to_op("ROL"), Some(Op::RotateLeft));
        assert_eq!(action_to_op("rol"), Some(Op::RotateLeft));
        assert_eq!(action_to_op("ROR"), Some(Op::RotateRight));
        assert_eq!(action_to_op("ror"), Some(Op::RotateRight));
        assert_eq!(action_to_op("BSWAP"), Some(Op::ByteFlip));
        assert_eq!(action_to_op("bswap"), Some(Op::ByteFlip));

        // Conversioni gradi/ore ↔ minuti/secondi (Fase 8t)
        assert_eq!(action_to_op("→HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("->HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("hms"), Some(Op::ToHms));
        assert_eq!(action_to_op("HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("→H"), Some(Op::ToH));
        assert_eq!(action_to_op("->H"), Some(Op::ToH));
        assert_eq!(action_to_op("h"), Some(Op::ToH));
        assert_eq!(action_to_op("H"), Some(Op::ToH));

        assert_eq!(action_to_op("LSTx"), Some(Op::LastX));
        assert_eq!(action_to_op("lastx"), Some(Op::LastX));
        assert_eq!(action_to_op("CLX"), Some(Op::ClearX));
        assert_eq!(action_to_op("clx"), Some(Op::ClearX));

        // 4 operazioni calcolo combinatorio, modulo e variazione percentuale (Fase 8q)
        assert_eq!(action_to_op("Mod"), Some(Op::Mod));
        assert_eq!(action_to_op("MOD"), Some(Op::Mod));
        assert_eq!(action_to_op("mod"), Some(Op::Mod));
        assert_eq!(action_to_op("nPr"), Some(Op::Perm));
        assert_eq!(action_to_op("npr"), Some(Op::Perm));
        assert_eq!(action_to_op("nCr"), Some(Op::Comb));
        assert_eq!(action_to_op("ncr"), Some(Op::Comb));
        assert_eq!(action_to_op("Δ%"), Some(Op::PercentChange));
        assert_eq!(action_to_op("dpct"), Some(Op::PercentChange));

        assert_eq!(action_to_op("0"), None);
        assert_eq!(action_to_op("Enter"), Some(Op::Enter));
        assert_eq!(action_to_op("enter"), Some(Op::Enter));
        assert_eq!(action_to_op("Clear"), Some(Op::Clear));
        assert_eq!(action_to_op("clear"), Some(Op::Clear));
        assert_eq!(action_to_op("C"), None);
        assert_eq!(action_to_op("⌫"), None);
        assert_eq!(action_to_op("STO"), None);
        assert_eq!(action_to_op("RCL"), None);
        assert_eq!(action_to_op("2º"), None);
        assert_eq!(action_to_op("deg_rad_toggle"), None);
    }

    #[test]
    fn test_orange_operators() {
        let buttons = all_button_specs();
        let orange_titles: Vec<&str> = buttons
            .iter()
            .filter(|b| b.is_orange)
            .map(|b| b.title)
            .collect();

        assert_eq!(
            orange_titles,
            vec!["Enter", "+", "−", "×", "÷"],
            "Esattamente i 5 operatori a destra devono essere arancioni"
        );
    }

    #[test]
    fn test_fase_9z_label_measurements_and_button_fit() {
        let clear_w = measure_text_width("Clear", 24.0);
        let enter_w = measure_text_width("Enter", 18.0);
        let mod_w = measure_text_width("Mod", 21.0);
        let clx_w = measure_text_width("CLX", 14.0);
        // L'angolo e' l'unico tasto della riga in alto che non aveva la sua misura qui.
        // Si misura la stringa che il tasto DISEGNA («GRAD», il suo stato piu' lungo) con il
        // font con cui la disegna: misurare il tooltip («deg rad grad», 59,30pt a 9,5pt) e'
        // l'errore che aveva gonfiato il tasto a 64 punti per un testo che non ci sta sopra.
        let angle_w =
            measure_text_width(angle_button_title(AngleMode::Grad), ANGLE_BUTTON_FONT_SIZE);

        println!("FASE_9Z_MEASUREMENTS:");
        println!(
            "Clear (24pt): text_w={clear_w:.2}pt, btn_w_std=92.0pt (margin={:.2}pt), btn_w_prog=76.0pt (margin={:.2}pt)",
            92.0 - clear_w,
            76.0 - clear_w
        );
        println!(
            "Enter (18pt): text_w={enter_w:.2}pt, btn_w=160.0pt (margin={:.2}pt)",
            160.0 - enter_w
        );
        println!(
            "Mod (21pt): text_w={mod_w:.2}pt, btn_w=76.0pt (margin={:.2}pt)",
            76.0 - mod_w
        );
        println!(
            "CLX (14pt): text_w={clx_w:.2}pt, btn_w_prog=76.0pt (margin={:.2}pt)",
            76.0 - clx_w
        );
        println!(
            "Angolo (12pt, stringa disegnata): text_w={angle_w:.2}pt, btn_w={ANGLE_BUTTON_WIDTH}pt (margin={:.2}pt)",
            ANGLE_BUTTON_WIDTH - angle_w
        );

        assert!(
            clear_w < 76.0,
            "Clear deve entrare nel tasto da 76pt del programmatore"
        );
        assert!(
            clear_w < 92.0,
            "Clear deve entrare nel tasto da 92pt di standard/sci"
        );
        assert!(enter_w < 160.0, "Enter deve entrare nel tasto da 160pt");
        assert!(mod_w < 76.0, "Mod deve entrare nel tasto da 76pt");
        assert!(clx_w < 76.0, "CLX deve entrare nel tasto da 76pt");
    }

    #[test]
    fn test_fase_9e3_error_notice_measurements_and_fascia_fit() {
        // Stringa d'errore più lunga da RpnError::StackUnderflow { op: Op::Div, needed: 2, found: 0 }
        let longest_msg = "stack insufficiente per '÷': richiesti 2, presenti 0";
        assert_eq!(longest_msg.chars().count(), 52);

        let body = FONT_SIZE_ERROR_NOTICE as f64;
        let text_w = measure_text_width(longest_msg, body);

        // Larghezza del display meno i due margini orizzontali da 16 punti
        let display_w = DISPLAY_WIDTH_STANDARD; // 496.0 pt
        let margins = 2.0 * DISPLAY_MARGIN_HORIZONTAL as f64; // 32.0 pt
        let fascia_avail_w = display_w - margins; // 464.0 pt

        println!("FASE_9E3_ERROR_NOTICE_MEASUREMENTS:");
        println!(
            "Messaggio più lungo ({} caratteri, corpo {:.1}pt): text_w={:.2}pt, fascia_avail_w={:.2}pt, margine={:.2}pt",
            longest_msg.chars().count(),
            body,
            text_w,
            fascia_avail_w,
            fascia_avail_w - text_w
        );

        assert!(
            text_w <= fascia_avail_w,
            "Il messaggio d'errore più lungo deve stare nella fascia: text_w={text_w:.2}pt > fascia_avail_w={fascia_avail_w:.2}pt a corpo {body:.1}pt"
        );
    }

    #[test]
    fn test_keypad_and_stack_geometry() {
        // Finestra standard, scientifica e programmatore
        assert_eq!(WINDOW_WIDTH_STANDARD, 528.0);
        assert_eq!(WINDOW_WIDTH_SCIENTIFIC, 528.0);
        assert_eq!(WINDOW_WIDTH_PROGRAMMER, 528.0);
        // Fase 9m2g: la riga di memoria entra in quella delle capsule, la finestra perde 36 punti
        assert_eq!(WINDOW_HEIGHT_STANDARD, 660.0);
        assert_eq!(WINDOW_HEIGHT_SCIENTIFIC, 780.0);
        assert_eq!(WINDOW_HEIGHT_PROGRAMMER, 840.0);
        assert_eq!(WINDOW_HEIGHT, 660.0);

        // Colonne tastierino
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 117.0, 218.0, 319.0, 420.0]);
        assert_eq!(KEYPAD_COLS_SCIENTIFIC, [16.0, 117.0, 218.0, 319.0, 420.0]);
        assert_eq!(SCI_COLS, [16.0, 100.0, 184.0, 268.0, 352.0, 436.0]);

        // Dimensioni tastierino
        let keypad = keypad_button_specs(false);
        assert_eq!(keypad.len(), 25);
        for btn in &keypad {
            if btn.title == "Enter" {
                assert_eq!(btn.width, 160.0);
            } else if btn.y == 16.0 {
                // Riga in basso: quattro celle da 76 piu' l'enter da due.
                assert_eq!(btn.width, KEYPAD_BOTTOM_BUTTON_WIDTH);
            } else {
                // Righe sopra: cinque colonne da 92 che arrivano al bordo destro.
                assert_eq!(btn.width, KEYPAD_BUTTON_WIDTH);
            }
            assert_eq!(btn.height, 76.0);
            assert!(btn.y >= 16.0 && btn.y <= 352.0);
        }

        // Specifiche e geometria capsule (y = 440.0 in base, y = 524.0 in scientifica/programmatore)
        // Fase 9m2g: larghezza 38 e passo 6 per far entrare i quattro tasti di memoria sulla riga.
        assert_eq!(CAPSULE_WIDTH, 38.0);
        assert_eq!(CAPSULE_HEIGHT, 28.0);
        assert_eq!(CAPSULE_FONT_SIZE, 12.0);

        let std_caps = capsule_button_specs(false);
        assert_eq!(std_caps.len(), 5);
        for cap in &std_caps {
            assert_eq!(cap.width, 38.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 440.0);
            assert!(!cap.is_orange);
        }
        assert_eq!(std_caps[0].x, 154.0);
        assert_eq!(std_caps[4].x, 330.0);

        let sci_caps = capsule_button_specs(true);
        assert_eq!(sci_caps.len(), 5);
        for cap in &sci_caps {
            assert_eq!(cap.width, 38.0);
            assert_eq!(cap.height, 28.0);
            assert_eq!(cap.font_size, 12.0);
            assert_eq!(cap.y, 560.0);
        }
        assert_eq!(sci_caps[0].x, 154.0);
        assert_eq!(sci_caps[4].x, 330.0);

        // Commutatore sulla riga superiore
        let toggle_std = toggle_button_spec(ViewMode::Standard);
        assert_eq!(toggle_std.title, "Std");
        assert_eq!(toggle_std.width, 40.0);
        assert_eq!(toggle_std.height, 28.0);
        assert_eq!(toggle_std.y, 440.0);
        assert_eq!(toggle_std.x, 62.0);

        let toggle_sci = toggle_button_spec(ViewMode::Scientific);
        assert_eq!(toggle_sci.title, "Sci");
        assert_eq!(toggle_sci.width, 40.0);
        assert_eq!(toggle_sci.height, 28.0);
        assert_eq!(toggle_sci.y, 560.0);
        assert_eq!(toggle_sci.x, 62.0);

        let toggle_prog = toggle_button_spec(ViewMode::Programmer);
        assert_eq!(toggle_prog.title, "Prog");
        assert_eq!(toggle_prog.width, 40.0);
        assert_eq!(toggle_prog.height, 28.0);
        assert_eq!(toggle_prog.y, 524.0);
        assert_eq!(toggle_prog.x, 62.0);

        // Tasto 2º (primo tasto a sinistra, x = 16.0 su tutte le viste)
        let second_sci = second_button_spec(true);
        assert_eq!(second_sci.title, "2º");
        assert_eq!(second_sci.x, 16.0);
        assert_eq!(second_sci.y, 560.0);
        assert_eq!(second_sci.width, 40.0);
        assert_eq!(second_sci.height, 28.0);

        let second_std = second_button_spec(false);
        assert_eq!(second_std.title, "2º");
        assert_eq!(second_std.x, 16.0);
        assert_eq!(second_std.y, 440.0);
        assert_eq!(second_std.width, 40.0);
        assert_eq!(second_std.height, 28.0);

        // 12 Tasti scientifici (fascia orizzontale 2 righe x 6 colonne, Fase 9n)
        let sci_btns = scientific_button_specs();
        assert_eq!(sci_btns.len(), 12);
        for btn in &sci_btns {
            assert_eq!(btn.width, SCI_BUTTON_WIDTH);
            assert_eq!(btn.height, SCI_BUTTON_HEIGHT);
            assert!(btn.x >= 16.0 && btn.x <= 436.0);
            assert!(btn.y == SCI_ROW_1_Y || btn.y == SCI_ROW_2_Y);
        }

        // 6 Tasti esadecimali A-F in colonna 1 (x = 100.0)
        let hex_btns = hex_button_specs();
        assert_eq!(hex_btns.len(), 6);
        for btn in &hex_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 76.0);
            assert_eq!(btn.x, 100.0);
            assert!(btn.y >= 16.0 && btn.y <= 436.0);
        }

        // 9 Tasti operazioni sui bit in colonna 0 (x = 16.0)
        let bit_op_btns = bit_op_button_specs();
        assert_eq!(bit_op_btns.len(), 9);
        for btn in &bit_op_btns {
            assert_eq!(btn.width, 76.0);
            assert_eq!(btn.height, 42.0);
            assert_eq!(btn.x, 16.0);
            assert!(btn.y >= 66.0 && btn.y <= 466.0);
        }
    }

    #[test]
    fn test_key_to_action_mappings() {
        for c in '0'..='9' {
            let s = c.to_string();
            assert_eq!(key_to_action(&s), Some(s.as_str()));
        }
        assert_eq!(key_to_action(","), Some(","));
        assert_eq!(key_to_action("."), Some("."));
        assert_eq!(key_to_action("\r"), Some("Enter"));
        assert_eq!(key_to_action("\n"), Some("Enter"));
        assert_eq!(key_to_action("\u{3}"), Some("Enter"));
        assert_eq!(key_to_action("+"), Some("+"));
        assert_eq!(key_to_action("-"), Some("−"));
        assert_eq!(key_to_action("*"), Some("×"));
        assert_eq!(key_to_action("/"), Some("÷"));
        assert_eq!(key_to_action("%"), Some("%"));
        assert_eq!(key_to_action("&"), Some("AND"));
        assert_eq!(key_to_action("|"), Some("OR"));
        assert_eq!(key_to_action("^"), Some("XOR"));
        assert_eq!(key_to_action("~"), Some("NOT"));
        assert_eq!(key_to_action("\u{1b}"), Some("Clear"));
        assert_eq!(key_to_action("\u{8}"), Some("⌫"));
        assert_eq!(key_to_action("\u{7f}"), Some("⌫"));
        assert_eq!(key_to_action("n"), Some("+/−"));
        assert_eq!(key_to_action("y"), Some("x↔y"));
        // Fase Exp-scorciatoia: la "x" in chiaro e' passata al tasto della notazione
        // scientifica, che ora si chiama "Exp". Il chord option+x resta e^x (verificato
        // piu' sotto in option_key_to_action).
        assert_eq!(key_to_action("x"), Some("Exp"));
        assert_eq!(key_to_action("l"), Some("LSTx"));
        assert_eq!(key_to_action("L"), Some("LSTx"));
        assert_eq!(key_to_action("d"), None);
        assert_eq!(key_to_action("D"), Some("drop"));
        assert_eq!(key_to_action("r"), Some("R↓"));
        assert_eq!(key_to_action("R"), Some("R↑"));
        assert_eq!(key_to_action("m"), Some("Mod"));
        assert_eq!(key_to_action("M"), Some("Mod"));
        assert_eq!(key_to_action("C"), Some("nCr"));
        assert_eq!(key_to_action("P"), Some("nPr"));

        assert_eq!(key_to_action("q"), None);
        assert_eq!(key_to_action("a"), None);
    }

    #[test]
    fn test_option_key_mappings() {
        // 12 funzioni scientifiche Livello 1
        assert_eq!(option_key_to_action("u"), Some("x²"));
        assert_eq!(option_key_to_action("U"), Some("x²"));
        assert_eq!(option_key_to_action("3"), Some("x³"));
        assert_eq!(option_key_to_action("w"), Some("xʸ"));
        assert_eq!(option_key_to_action("W"), Some("xʸ"));
        assert_eq!(option_key_to_action("d"), Some("10ˣ"));
        assert_eq!(option_key_to_action("D"), Some("10ˣ"));
        assert_eq!(option_key_to_action("x"), Some("eˣ"));
        assert_eq!(option_key_to_action("X"), Some("eˣ"));
        assert_eq!(option_key_to_action("s"), Some("sin"));
        assert_eq!(option_key_to_action("S"), Some("sin"));
        assert_eq!(option_key_to_action("c"), Some("cos"));
        assert_eq!(option_key_to_action("C"), Some("cos"));
        assert_eq!(option_key_to_action("t"), Some("tan"));
        assert_eq!(option_key_to_action("T"), Some("tan"));
        assert_eq!(option_key_to_action("h"), Some("sinh"));
        assert_eq!(option_key_to_action("H"), Some("sinh"));
        assert_eq!(option_key_to_action("o"), Some("cosh"));
        assert_eq!(option_key_to_action("O"), Some("cosh"));
        assert_eq!(option_key_to_action("z"), Some("tanh"));
        assert_eq!(option_key_to_action("Z"), Some("tanh"));
        assert_eq!(option_key_to_action("i"), Some("1/x"));
        assert_eq!(option_key_to_action("I"), Some("1/x"));

        // 12 funzioni scientifiche Livello 2
        assert_eq!(option_key_to_action("q"), Some("√x"));
        assert_eq!(option_key_to_action("Q"), Some("√x"));
        assert_eq!(option_key_to_action("b"), Some("∛x"));
        assert_eq!(option_key_to_action("B"), Some("∛x"));
        assert_eq!(option_key_to_action("y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("Y"), Some("ʸ√x"));
        assert_eq!(option_key_to_action("g"), Some("log"));
        assert_eq!(option_key_to_action("G"), Some("log"));
        assert_eq!(option_key_to_action("l"), Some("ln"));
        assert_eq!(option_key_to_action("L"), Some("ln"));
        assert_eq!(option_key_to_action("j"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("J"), Some("sin⁻¹"));
        assert_eq!(option_key_to_action("k"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("K"), Some("cos⁻¹"));
        assert_eq!(option_key_to_action("v"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("V"), Some("tan⁻¹"));
        assert_eq!(option_key_to_action("4"), Some("sinh⁻¹"));
        assert_eq!(option_key_to_action("5"), Some("cosh⁻¹"));
        assert_eq!(option_key_to_action("6"), Some("tanh⁻¹"));
        assert_eq!(option_key_to_action("f"), Some("x!"));
        assert_eq!(option_key_to_action("F"), Some("x!"));

        // Costanti e notazione (seconda funzione di 1 e 2, tasto EE)
        assert_eq!(option_key_to_action("p"), Some("π"));
        assert_eq!(option_key_to_action("P"), Some("π"));
        assert_eq!(option_key_to_action("e"), Some("e"));
        assert_eq!(option_key_to_action("E"), Some("e"));
        assert_eq!(option_key_to_action("n"), Some("EE"));
        assert_eq!(option_key_to_action("N"), Some("EE"));

        // 2 comandi di registro
        assert_eq!(option_key_to_action("m"), Some("STO"));
        assert_eq!(option_key_to_action("M"), Some("STO"));
        assert_eq!(option_key_to_action("r"), Some("RCL"));
        assert_eq!(option_key_to_action("R"), Some("RCL"));

        // Tasto 2º
        assert_eq!(option_key_to_action("2"), Some("2º"));

        // Commutatore gradi/radianti
        assert_eq!(option_key_to_action("a"), Some("deg_rad_toggle"));
        assert_eq!(option_key_to_action("A"), Some("deg_rad_toggle"));

        // Variazione percentuale (tasto Δ%, quinta colonna)
        assert_eq!(option_key_to_action("%"), Some("Δ%"));

        // Tasti non mappati
        assert_eq!(option_key_to_action("1"), None);
        assert_eq!(option_key_to_action("7"), None);
    }

    #[test]
    fn test_pending_state_machine() {
        // 1. STO -> cifra -> Command::Store(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Store.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Store(digit)));
        }

        // 2. STO -> operazione (+, -, *, /) -> cifra -> Command::StoreOp { op, register }
        let store_ops = [
            ("+", Op::Add),
            ("-", Op::Sub),
            ("−", Op::Sub),
            ("*", Op::Mul),
            ("×", Op::Mul),
            ("/", Op::Div),
            ("÷", Op::Div),
        ];
        for (sym, op) in store_ops {
            let (outcome, next) = PendingState::Store.handle_key(sym).expect("gestito");
            assert_eq!(outcome, PendingOutcome::Continue);
            assert_eq!(next, PendingState::StoreOp(op));

            // Dallo stato StoreOp: cifra -> Command::StoreOp
            for digit in 0..=9 {
                let key = digit.to_string();
                let (digit_outcome, digit_next) = next.handle_key(&key).expect("gestito");
                assert_eq!(digit_next, PendingState::None);
                assert_eq!(
                    digit_outcome,
                    PendingOutcome::Execute(Command::StoreOp {
                        op,
                        register: digit,
                    })
                );
            }

            // Dallo stato StoreOp: Esc ("C") -> annullata con azzeramento
            let (c_outcome, c_next) = next.handle_key("C").expect("gestito");
            assert_eq!(c_next, PendingState::None);
            assert_eq!(c_outcome, PendingOutcome::CancelAndClear);

            // Dallo stato StoreOp: altro tasto -> annullata e tasto ignorato
            for other in &["enter", "x↔y", "dup", "drop", "+", "q", "invalid"] {
                let (oth_outcome, oth_next) = next.handle_key(other).expect("gestito");
                assert_eq!(oth_next, PendingState::None);
                assert_eq!(oth_outcome, PendingOutcome::CancelAndIgnore);
            }
        }

        // 3. RCL -> cifra -> Command::Recall(n)
        for digit in 0..=9 {
            let key = digit.to_string();
            let (outcome, next) = PendingState::Recall.handle_key(&key).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::Execute(Command::Recall(digit)));
        }

        // 4. STO -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Store.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // RCL -> Esc ("C") -> annullata con azzeramento
        let (outcome, next) = PendingState::Recall.handle_key("C").expect("gestito");
        assert_eq!(next, PendingState::None);
        assert_eq!(outcome, PendingOutcome::CancelAndClear);

        // 5. STO -> altro tasto non operazione -> annullata e tasto ignorato
        for other in &["enter", "x↔y", "dup", "drop", "invalid", "q", "10"] {
            let (outcome, next) = PendingState::Store.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }

        // RCL -> altro tasto -> annullata e tasto ignorato
        for other in &[
            "+", "−", "×", "÷", "enter", "x↔y", "dup", "drop", "invalid", "q",
        ] {
            let (outcome, next) = PendingState::Recall.handle_key(other).expect("gestito");
            assert_eq!(next, PendingState::None);
            assert_eq!(outcome, PendingOutcome::CancelAndIgnore);
        }
    }

    #[test]
    fn test_commutatore_cycles_three_views() {
        let mut mode = ViewMode::Standard;
        assert!(!mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 660.0);
        let spec_std = toggle_button_spec(mode);
        assert_eq!(spec_std.title, "Std");
        assert_eq!(spec_std.x, 62.0);
        assert_eq!(spec_std.y, 440.0);
        assert_eq!(spec_std.height, 28.0);

        mode = mode.cycle();
        assert!(mode.is_scientific());
        assert!(!mode.is_programmer());
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 780.0);
        let spec_sci = toggle_button_spec(mode);
        assert_eq!(spec_sci.title, "Sci");
        assert_eq!(spec_sci.x, 62.0);
        assert_eq!(spec_sci.y, 560.0);
        assert_eq!(spec_sci.height, 28.0);

        mode = mode.cycle();
        assert!(!mode.is_scientific());
        assert!(mode.is_programmer());
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 840.0);
        let spec_prog = toggle_button_spec(mode);
        assert_eq!(spec_prog.title, "Prog");
        assert_eq!(spec_prog.x, 62.0);
        assert_eq!(spec_prog.y, 524.0);
        assert_eq!(spec_prog.height, 28.0);

        mode = mode.cycle();
        assert_eq!(mode, ViewMode::Standard);
        assert_eq!(mode.window_width(), 528.0);
        assert_eq!(mode.window_height(), 660.0);
        assert_eq!(toggle_button_spec(mode).title, "Std");
    }

    #[test]
    fn test_view_geometry_rules() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            // 1. Per ogni vista: capsule_y == top_del_gruppo_piu_alto + 12
            let top_keypad = match mode {
                ViewMode::Standard => {
                    let k = keypad_button_specs(false);
                    k.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                }
                ViewMode::Scientific => {
                    let s = scientific_button_specs();
                    s.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                }
                ViewMode::Programmer => {
                    let h = hex_button_specs();
                    h.iter().map(|b| b.y + b.height).fold(0.0, f64::max)
                }
            };
            assert_eq!(
                mode.capsule_y(),
                top_keypad + 12.0,
                "Regola 1 fallita in {:?}: capsule_y ({}) != top_del_gruppo_piu_alto ({}) + 12",
                mode,
                mode.capsule_y(),
                top_keypad
            );
            let caps = capsule_button_specs_for_mode(mode);
            assert_eq!(
                caps[0].y,
                mode.capsule_y(),
                "capsule_button_specs per {:?} non coincide con capsule_y",
                mode
            );

            // 2. Per ogni vista: display_y_bottom == top_del_gruppo_sotto + 12
            // Dalla 9m2, in Standard e Scientifica il gruppo piu' alto sotto il display non e' piu'
            // la riga delle capsule ma la riga dei tasti di memoria (476..504 in Standard): la base
            // del display sta 12 punti sopra la loro cima (476 + 28 + 12 = 516).
            // Nel Programmatore la specifica dava la riga di memoria per gratis, contando i 52 punti
            // fra la riga dei bit (564..608) e la base del display (660) -- ma in quella fascia ci
            // stanno gia' i quattro tasti base (620..648). Le due righe condividono quindi la fascia
            // a y = 612..640, con i tasti base stretti da 118 a 76 punti di larghezza, e la base del
            // display resta inchiodata a 660: il vincolo vero e' che le restino almeno 12 punti sopra
            // la riga sotto, non esattamente 12.
            let expected_display_bottom = match mode {
                ViewMode::Standard | ViewMode::Scientific => {
                    mode.memory_y() + MEMORY_BUTTON_HEIGHT + 12.0
                }
                ViewMode::Programmer => {
                    let row_top = base_button_specs()
                        .iter()
                        .map(|b| b.y + b.height)
                        .fold(mode.memory_y() + MEMORY_BUTTON_HEIGHT, f64::max);
                    assert!(
                        mode.display_base_y() >= row_top + 12.0,
                        "Regola 2 in Programmatore: la base del display ({}) deve stare almeno 12 \
                         punti sopra la riga sotto ({}), non ci sta",
                        mode.display_base_y(),
                        row_top
                    );
                    660.0
                }
            };
            assert_eq!(
                mode.display_base_y(),
                expected_display_bottom,
                "Regola 2 fallita in {:?}: display_base_y ({}) != atteso ({})",
                mode,
                mode.display_base_y(),
                expected_display_bottom
            );

            // 3. Per ogni vista: window_height == display_y_top + 31 + 56
            let display_rows = mode.display_rows();
            let display_y_top = display_rows[3];
            assert_eq!(
                mode.window_height(),
                display_y_top + 31.0 + 56.0,
                "Regola 3 fallita in {:?}: window_height ({}) != display_y_top ({}) + 31 + 56",
                mode,
                mode.window_height(),
                display_y_top
            );
        }
    }

    #[test]
    fn test_scientific_attributed_title_font_sizes_and_colors() {
        let expected_yellow = NSColor::systemYellowColor()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB system yellow");

        let expected_light_ochre = second_label_light_color()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB light second label");

        for is_dark in [false, true] {
            let (expected_r, expected_g, expected_b, expected_rest_alpha) = if is_dark {
                (
                    expected_yellow.redComponent(),
                    expected_yellow.greenComponent(),
                    expected_yellow.blueComponent(),
                    DARK_SECOND_REST_ALPHA,
                )
            } else {
                (
                    expected_light_ochre.redComponent(),
                    expected_light_ochre.greenComponent(),
                    expected_light_ochre.blueComponent(),
                    LIGHT_SECOND_REST_ALPHA,
                )
            };

            for slot in &SCI_SLOTS {
                let top_len = NSString::from_str(slot.level2_title).length();
                let bot_start = top_len + 1; // dopo il carattere '\n'

                // --- STATO 1: A riposo (is_second == false) ---
                let title_rest = make_scientific_attributed_title(
                    slot.level2_title,
                    slot.level1_title,
                    false,
                    is_dark,
                );

                // Secondaria (top, range 0..top_len):
                // - font dimensione 14.0 regolare
                // - colore conforme all'apparenza (attenuato in scuro, pieno in chiaro)
                let font_top_rest = font_at_index(&title_rest, 0);
                assert_eq!(
                    font_top_rest.pointSize(),
                    14.0,
                    "Font secondaria a riposo per '{}' deve essere 14 pt",
                    slot.level2_title
                );

                let color_top_rest = color_at_index(&title_rest, 0)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB secondaria a riposo");
                assert!(
                    (color_top_rest.redComponent() - expected_r).abs() < 1e-4,
                    "Colore R secondaria errato a riposo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_rest.redComponent(),
                    expected_r
                );
                assert!(
                    (color_top_rest.greenComponent() - expected_g).abs() < 1e-4,
                    "Colore G secondaria errato a riposo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_rest.greenComponent(),
                    expected_g
                );
                assert!(
                    (color_top_rest.blueComponent() - expected_b).abs() < 1e-4,
                    "Colore B secondaria errato a riposo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_rest.blueComponent(),
                    expected_b
                );
                assert!(
                    (color_top_rest.alphaComponent() - expected_rest_alpha).abs() < 1e-3,
                    "Opacità secondaria a riposo deve essere {} (trovato {}) per '{}' (dark={})",
                    expected_rest_alpha,
                    color_top_rest.alphaComponent(),
                    slot.level2_title,
                    is_dark
                );

                // Principale (bot, range bot_start..):
                // - font dimensione 21.0
                // - colore principale pieno (opacità 1.0)
                let font_bot_rest = font_at_index(&title_rest, bot_start);
                assert_eq!(
                    font_bot_rest.pointSize(),
                    21.0,
                    "Font principale a riposo per '{}' deve essere 21 pt",
                    slot.level1_title
                );

                let color_bot_rest = color_at_index(&title_rest, bot_start)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB principale a riposo");
                let expected_label_rest = NSColor::labelColor()
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB labelColor a riposo");
                assert!(
                    (color_bot_rest.alphaComponent() - expected_label_rest.alphaComponent()).abs()
                        < 1e-3,
                    "Opacità principale a riposo deve corrispondere a labelColor ({}) per '{}'",
                    expected_label_rest.alphaComponent(),
                    slot.level1_title
                );

                // --- STATO 2: Attivo (is_second == true) ---
                let title_active = make_scientific_attributed_title(
                    slot.level2_title,
                    slot.level1_title,
                    true,
                    is_dark,
                );

                // Secondaria (top):
                // - font dimensione 14.0 in grassetto
                // - colore conforme all'apparenza pieno (opacità 1.0)
                let font_top_active = font_at_index(&title_active, 0);
                assert_eq!(
                    font_top_active.pointSize(),
                    14.0,
                    "Font secondaria attiva per '{}' deve essere 14 pt",
                    slot.level2_title
                );

                let color_top_active = color_at_index(&title_active, 0)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB secondaria attiva");
                assert!(
                    (color_top_active.redComponent() - expected_r).abs() < 1e-4,
                    "Colore R secondaria errato attivo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_active.redComponent(),
                    expected_r
                );
                assert!(
                    (color_top_active.greenComponent() - expected_g).abs() < 1e-4,
                    "Colore G secondaria errato attivo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_active.greenComponent(),
                    expected_g
                );
                assert!(
                    (color_top_active.blueComponent() - expected_b).abs() < 1e-4,
                    "Colore B secondaria errato attivo per '{}' (dark={}): {} != {}",
                    slot.level2_title,
                    is_dark,
                    color_top_active.blueComponent(),
                    expected_b
                );
                assert!(
                    (color_top_active.alphaComponent() - 1.0).abs() < 1e-3,
                    "Opacità secondaria attiva deve essere 1.0 (piena enfasi) per '{}'",
                    slot.level2_title
                );

                // Principale (bot):
                // - font dimensione 21.0
                // - colore principale attenuato (~45% opacità)
                let font_bot_active = font_at_index(&title_active, bot_start);
                assert_eq!(
                    font_bot_active.pointSize(),
                    21.0,
                    "Font principale attiva per '{}' deve essere 21 pt",
                    slot.level1_title
                );

                let color_bot_active = color_at_index(&title_active, bot_start)
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("sRGB principale attiva");
                assert!(
                    (color_bot_active.alphaComponent() - 0.45).abs() < 1e-3,
                    "Opacità principale attiva deve essere ~45% (attenuata) per '{}'",
                    slot.level1_title
                );

                // Scambio netto di attenuazione tra i due stati in scuro
                if is_dark {
                    assert!(
                        color_top_active.alphaComponent() > color_top_rest.alphaComponent(),
                        "Secondaria attiva (piena) deve avere opacità maggiore di quella a riposo per '{}'",
                        slot.level2_title
                    );
                }
                assert!(
                    color_bot_rest.alphaComponent() > color_bot_active.alphaComponent(),
                    "Principale a riposo (piena) deve avere opacità maggiore di quella attiva per '{}'",
                    slot.level1_title
                );
            }
        }
    }

    #[test]
    fn test_scientific_attributed_title_dimensions_and_fit() {
        for slot in &SCI_SLOTS {
            for is_second in [false, true] {
                for is_dark in [false, true] {
                    let attr = make_scientific_attributed_title(
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                    );
                    let sz = attr.size();
                    // Ogni tasto scientifico ha larghezza 76.0 e altezza 76.0
                    assert!(
                        sz.width <= 76.0,
                        "Etichetta '{} / {}' (second={}, dark={}) eccede larghezza 76.0: {:.1}",
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                        sz.width
                    );
                    assert!(
                        sz.height <= 76.0,
                        "Etichetta '{} / {}' (second={}, dark={}) eccede altezza 76.0: {:.1}",
                        slot.level2_title,
                        slot.level1_title,
                        is_second,
                        is_dark,
                        sz.height
                    );
                }
            }
        }
    }

    #[test]
    fn test_scientific_secondary_label_contrast_wcag_aa() {
        for slot in &SCI_SLOTS {
            // 1. Apparenza chiara, a riposo: colore attenuato contro #F2F2F2 -> >= 4.5
            let title_light_rest = make_scientific_attributed_title(
                slot.level2_title,
                slot.level1_title,
                false,
                false,
            );
            let color_light_rest = color_at_index(&title_light_rest, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema chiaro a riposo");
            let (comp_r_lr, comp_g_lr, comp_b_lr) = composite_over(
                color_light_rest.redComponent(),
                color_light_rest.greenComponent(),
                color_light_rest.blueComponent(),
                color_light_rest.alphaComponent(),
                LIGHT_BUTTON_BG_RED,
                LIGHT_BUTTON_BG_GREEN,
                LIGHT_BUTTON_BG_BLUE,
            );
            let lum_comp_lr = relative_luminance(comp_r_lr, comp_g_lr, comp_b_lr);
            let lum_bg_l = relative_luminance(
                LIGHT_BUTTON_BG_RED,
                LIGHT_BUTTON_BG_GREEN,
                LIGHT_BUTTON_BG_BLUE,
            );
            let cr_light_rest = wcag_contrast_ratio(lum_comp_lr, lum_bg_l);

            // 2. Apparenza scura, a riposo: colore attenuato contro #3A3A3C -> >= 4.5
            let title_dark_rest =
                make_scientific_attributed_title(slot.level2_title, slot.level1_title, false, true);
            let color_dark_rest = color_at_index(&title_dark_rest, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema scuro a riposo");
            let (comp_r_dr, comp_g_dr, comp_b_dr) = composite_over(
                color_dark_rest.redComponent(),
                color_dark_rest.greenComponent(),
                color_dark_rest.blueComponent(),
                color_dark_rest.alphaComponent(),
                DARK_BUTTON_BG_RED,
                DARK_BUTTON_BG_GREEN,
                DARK_BUTTON_BG_BLUE,
            );
            let lum_comp_dr = relative_luminance(comp_r_dr, comp_g_dr, comp_b_dr);
            let lum_bg_d = relative_luminance(
                DARK_BUTTON_BG_RED,
                DARK_BUTTON_BG_GREEN,
                DARK_BUTTON_BG_BLUE,
            );
            let cr_dark_rest = wcag_contrast_ratio(lum_comp_dr, lum_bg_d);

            // 3. Apparenza chiara, attivo (non attenuato) contro #F2F2F2 -> >= 4.5
            let title_light_active =
                make_scientific_attributed_title(slot.level2_title, slot.level1_title, true, false);
            let color_light_active = color_at_index(&title_light_active, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema chiaro attivo");
            let (comp_r_la, comp_g_la, comp_b_la) = composite_over(
                color_light_active.redComponent(),
                color_light_active.greenComponent(),
                color_light_active.blueComponent(),
                color_light_active.alphaComponent(),
                LIGHT_BUTTON_BG_RED,
                LIGHT_BUTTON_BG_GREEN,
                LIGHT_BUTTON_BG_BLUE,
            );
            let lum_comp_la = relative_luminance(comp_r_la, comp_g_la, comp_b_la);
            let cr_light_active = wcag_contrast_ratio(lum_comp_la, lum_bg_l);

            // 4. Apparenza scura, attivo (non attenuato) contro #3A3A3C -> >= 4.5
            let title_dark_active =
                make_scientific_attributed_title(slot.level2_title, slot.level1_title, true, true);
            let color_dark_active = color_at_index(&title_dark_active, 0)
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("sRGB per colore secondaria in tema scuro attivo");
            let (comp_r_da, comp_g_da, comp_b_da) = composite_over(
                color_dark_active.redComponent(),
                color_dark_active.greenComponent(),
                color_dark_active.blueComponent(),
                color_dark_active.alphaComponent(),
                DARK_BUTTON_BG_RED,
                DARK_BUTTON_BG_GREEN,
                DARK_BUTTON_BG_BLUE,
            );
            let lum_comp_da = relative_luminance(comp_r_da, comp_g_da, comp_b_da);
            let cr_dark_active = wcag_contrast_ratio(lum_comp_da, lum_bg_d);

            if slot.level2_title == SCI_SLOTS[0].level2_title {
                println!(
                    "Contrasto misurato (WCAG 2.1) per '{}' [L2: {}, L1: {}]:",
                    slot.level2_title, slot.level2_title, slot.level1_title
                );
                println!("  1. Chiaro a riposo: {:.2}:1", cr_light_rest);
                println!("  2. Scuro a riposo:  {:.2}:1", cr_dark_rest);
                println!("  3. Chiaro attivo:   {:.2}:1", cr_light_active);
                println!("  4. Scuro attivo:    {:.2}:1", cr_dark_active);
            }

            assert!(
                cr_light_rest >= 4.5,
                "Contrasto tema chiaro a riposo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_light_rest
            );
            assert!(
                cr_dark_rest >= 4.5,
                "Contrasto tema scuro a riposo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_dark_rest
            );
            assert!(
                cr_light_active >= 4.5,
                "Contrasto tema chiaro attivo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_light_active
            );
            assert!(
                cr_dark_active >= 4.5,
                "Contrasto tema scuro attivo per '{}' ({:.2}:1) deve essere >= 4.5",
                slot.level2_title,
                cr_dark_active
            );
        }
    }

    #[test]
    fn test_view_mode_string_roundtrip_and_unknown_fallback() {
        // Roundtrip per tutti e tre i valori
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let s = mode.as_str();
            let parsed = ViewMode::from_str_lossy(s);
            assert_eq!(
                parsed, mode,
                "Roundtrip fallito per {mode:?} con stringa '{s}'"
            );
        }

        // Varianti case-insensitive e abbreviazioni
        assert_eq!(ViewMode::from_str_lossy("Standard"), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy("SCIENTIFIC"), ViewMode::Scientific);
        assert_eq!(ViewMode::from_str_lossy("sci"), ViewMode::Scientific);
        assert_eq!(ViewMode::from_str_lossy("Programmer"), ViewMode::Programmer);
        assert_eq!(ViewMode::from_str_lossy("prog"), ViewMode::Programmer);

        // Stringhe ignote, vuote o con caratteri non validi ricadono sempre su Standard
        assert_eq!(ViewMode::from_str_lossy("ignoto"), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy(""), ViewMode::Standard);
        assert_eq!(ViewMode::from_str_lossy("   "), ViewMode::Standard);
        assert_eq!(
            ViewMode::from_str_lossy("scientific_extra"),
            ViewMode::Standard
        );
        assert_eq!(ViewMode::from_str_lossy("12345"), ViewMode::Standard);
    }

    #[test]
    fn test_angle_mode_and_base_string_roundtrip_and_fallback() {
        // AngleMode roundtrip
        for mode in [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad] {
            let s = angle_mode_as_str(mode);
            let parsed = angle_mode_from_str_lossy(s);
            assert_eq!(parsed, mode);
        }
        assert_eq!(angle_mode_from_str_lossy("grad"), AngleMode::Grad);
        assert_eq!(angle_mode_from_str_lossy("grd"), AngleMode::Grad);
        assert_eq!(
            angle_mode_from_str_lossy("gradi centesimali"),
            AngleMode::Grad
        );
        assert_eq!(angle_mode_from_str_lossy("unknown"), AngleMode::Deg);
        assert_eq!(angle_mode_from_str_lossy(""), AngleMode::Deg);
        assert_eq!(angle_mode_from_str_lossy("   "), AngleMode::Deg);

        // Base roundtrip
        for base in [Base::Hex, Base::Dec, Base::Oct, Base::Bin] {
            let s = base_as_str(base);
            let parsed = base_from_str_lossy(s);
            assert_eq!(parsed, base);
        }
        assert_eq!(base_from_str_lossy("unknown"), Base::Dec);
        assert_eq!(base_from_str_lossy(""), Base::Dec);
        assert_eq!(base_from_str_lossy("   "), Base::Dec);
    }

    /// Guardia RAII che rimuove la suite isolata del thread corrente
    /// (`removePersistentDomainForName`) quando esce dallo scope, anche in caso di panic,
    /// garantendo che non resti alcuna traccia nelle preferenze persistenti.
    struct SuiteCleanupGuard {
        suite_ns: Retained<NSString>,
        suite_name: String,
    }

    impl Drop for SuiteCleanupGuard {
        fn drop(&mut self) {
            let defaults = prefs_store();
            defaults.removePersistentDomainForName(&self.suite_ns);
            if let Some(home) = std::env::var_os("HOME") {
                let plist_path = std::path::PathBuf::from(home)
                    .join("Library/Preferences")
                    .join(format!("{}.plist", self.suite_name));
                let _ = std::fs::remove_file(plist_path);
            }
        }
    }

    /// Elimina qualsiasi file `.plist` residuo generato dai test in `~/Library/Preferences`.
    /// Agisce unicamente sui file che iniziano per `it.smanelli.rpn.tests.` e terminano per `.plist`,
    /// preservando rigorosamente le preferenze dell'applicazione `it.smanelli.rpn.plist`.
    fn cleanup_all_test_plists() {
        if let Some(home) = std::env::var_os("HOME") {
            let prefs_dir = std::path::PathBuf::from(home).join("Library/Preferences");
            if let Ok(entries) = std::fs::read_dir(prefs_dir) {
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str()
                        && name.starts_with("it.smanelli.rpn.tests.")
                        && name.ends_with(".plist")
                    {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
        }
    }

    /// Helper unico per l'esecuzione di test che interagiscono con le preferenze:
    /// azzera la suite dedicata del thread all'inizio (partendo da uno stato noto e pulito)
    /// ed elimina il dominio persistente al termine dell'esecuzione tramite `SuiteCleanupGuard`.
    fn with_prefs<T>(f: impl FnOnce() -> T) -> T {
        let suite_name = test_suite_name();
        let suite_ns = NSString::from_str(&suite_name);
        let defaults = prefs_store();
        // Azzera la suite all'inizio per garantire uno stato noto privo di residui precedenti
        defaults.removePersistentDomainForName(&suite_ns);
        let _cleanup = SuiteCleanupGuard {
            suite_ns,
            suite_name,
        };
        f()
    }

    #[test]
    fn test_with_prefs_thread_isolation() {
        const NUM_THREADS: usize = 8;
        const ITERATIONS: usize = 30;

        let barrier = Arc::new(Barrier::new(NUM_THREADS));
        let mut handles = Vec::new();

        for i in 0..NUM_THREADS {
            let barrier = Arc::clone(&barrier);
            handles.push(thread::spawn(move || {
                with_prefs(|| {
                    let expected_view = match i % 3 {
                        0 => ViewMode::Standard,
                        1 => ViewMode::Scientific,
                        _ => ViewMode::Programmer,
                    };
                    let expected_angle = match i % 3 {
                        0 => AngleMode::Deg,
                        1 => AngleMode::Rad,
                        _ => AngleMode::Grad,
                    };
                    let expected_base = match i % 4 {
                        0 => Base::Hex,
                        1 => Base::Dec,
                        2 => Base::Oct,
                        _ => Base::Bin,
                    };
                    let expected_appearance = match i % 3 {
                        0 => AppearanceMode::System,
                        1 => AppearanceMode::Light,
                        _ => AppearanceMode::Dark,
                    };

                    // Sincronizza tutti i thread per iniziare i cicli concorrenti allo stesso istante
                    barrier.wait();

                    for _ in 0..ITERATIONS {
                        save_pref_view_mode(expected_view);
                        save_pref_angle_mode(expected_angle);
                        save_pref_programmer_base(expected_base);
                        save_pref_appearance(expected_appearance);

                        // Cede il controllo per favorire l'interleaving con gli altri thread
                        thread::yield_now();

                        assert_eq!(
                            load_pref_view_mode(),
                            expected_view,
                            "Isolamento ViewMode violato per thread {i}"
                        );
                        assert_eq!(
                            load_pref_angle_mode(),
                            expected_angle,
                            "Isolamento AngleMode violato per thread {i}"
                        );
                        assert_eq!(
                            load_pref_programmer_base(),
                            expected_base,
                            "Isolamento Base violato per thread {i}"
                        );
                        assert_eq!(
                            load_pref_appearance(),
                            expected_appearance,
                            "Isolamento AppearanceMode violato per thread {i}"
                        );
                    }
                });
            }));
        }

        for handle in handles {
            handle.join().expect("thread join riuscito");
        }
        cleanup_all_test_plists();
    }

    #[test]
    fn test_tests_never_touch_real_user_defaults() {
        use objc2_foundation::NSUserDefaults;

        cleanup_all_test_plists();

        // Verifica che nei test test_suite_name() sia un dominio dedicato distinto da quello dell'app
        let suite = test_suite_name();
        assert!(
            suite.starts_with("it.smanelli.rpn.tests."),
            "La suite di test deve essere isolata e iniziare per 'it.smanelli.rpn.tests.', trovato: {suite}"
        );
        assert_ne!(
            suite, "it.smanelli.rpn",
            "La suite di test non deve coincidere con il dominio dell'app"
        );

        // Fotografa il valore corrente in standardUserDefaults per verificare l'invarianza
        let std_defaults = NSUserDefaults::standardUserDefaults();
        let key_view = NSString::from_str(PREF_KEY_VIEW_MODE);
        let orig_val = std_defaults.stringForKey(&key_view).map(|s| s.to_string());

        with_prefs(|| {
            // Sceglie un valore diverso da quello originario
            let test_val = if orig_val.as_deref() == Some("scientific") {
                ViewMode::Programmer
            } else {
                ViewMode::Scientific
            };

            save_pref_view_mode(test_val);
            assert_eq!(load_pref_view_mode(), test_val);

            // Verifica che standardUserDefaults non sia stato intaccato
            let current_std_val = std_defaults.stringForKey(&key_view).map(|s| s.to_string());
            assert_eq!(
                current_std_val, orig_val,
                "save_pref_view_mode ha alterato standardUserDefaults!"
            );
        });
    }

    #[test]
    fn test_nsuserdefaults_persistence_roundtrip() {
        with_prefs(|| {
            // Salva e rilegge ViewMode
            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                save_pref_view_mode(mode);
                let loaded = load_pref_view_mode();
                assert_eq!(
                    loaded, mode,
                    "Salvataggio e lettura ViewMode fallito per {mode:?}"
                );
            }

            // Salva e rilegge AngleMode
            for angle in [AngleMode::Deg, AngleMode::Rad, AngleMode::Grad] {
                save_pref_angle_mode(angle);
                let loaded = load_pref_angle_mode();
                assert_eq!(
                    loaded, angle,
                    "Salvataggio e lettura AngleMode fallito per {angle:?}"
                );
            }

            // Salva e rilegge Base
            for base in [Base::Hex, Base::Dec, Base::Oct, Base::Bin] {
                save_pref_programmer_base(base);
                let loaded = load_pref_programmer_base();
                assert_eq!(
                    loaded, base,
                    "Salvataggio e lettura Base fallito per {base:?}"
                );
            }

            // Salva e rilegge AppearanceMode
            for app_mode in [
                AppearanceMode::System,
                AppearanceMode::Light,
                AppearanceMode::Dark,
            ] {
                save_pref_appearance(app_mode);
                let loaded = load_pref_appearance();
                assert_eq!(
                    loaded, app_mode,
                    "Salvataggio e lettura AppearanceMode fallito per {app_mode:?}"
                );
            }
        });
    }

    #[test]
    fn test_appearance_mode_string_roundtrip_and_unknown_fallback() {
        for mode in [
            AppearanceMode::System,
            AppearanceMode::Light,
            AppearanceMode::Dark,
        ] {
            let s = mode.as_str();
            let parsed = AppearanceMode::from_str_lossy(s);
            assert_eq!(
                parsed, mode,
                "Roundtrip fallito per {mode:?} con stringa '{s}'"
            );
        }

        // Varianti case-insensitive e alias italiani
        assert_eq!(
            AppearanceMode::from_str_lossy("System"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("SYSTEM"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Light"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("LIGHT"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("chiaro"),
            AppearanceMode::Light
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Chiaro"),
            AppearanceMode::Light
        );
        assert_eq!(AppearanceMode::from_str_lossy("Dark"), AppearanceMode::Dark);
        assert_eq!(AppearanceMode::from_str_lossy("DARK"), AppearanceMode::Dark);
        assert_eq!(
            AppearanceMode::from_str_lossy("scuro"),
            AppearanceMode::Dark
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("Scuro"),
            AppearanceMode::Dark
        );

        // Stringhe ignote o vuote ricadono su System
        assert_eq!(
            AppearanceMode::from_str_lossy("unknown"),
            AppearanceMode::System
        );
        assert_eq!(AppearanceMode::from_str_lossy(""), AppearanceMode::System);
        assert_eq!(
            AppearanceMode::from_str_lossy("   "),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("xyz"),
            AppearanceMode::System
        );
        assert_eq!(
            AppearanceMode::from_str_lossy("123"),
            AppearanceMode::System
        );
    }

    #[test]
    fn test_appearance_mode_cycle_and_menu_titles() {
        // Verifica ciclo a tre stati: Sistema -> Chiaro -> Scuro -> Sistema
        let s0 = AppearanceMode::System;
        let s1 = s0.cycle();
        assert_eq!(s1, AppearanceMode::Light);
        let s2 = s1.cycle();
        assert_eq!(s2, AppearanceMode::Dark);
        let s3 = s2.cycle();
        assert_eq!(s3, AppearanceMode::System);

        // Verifica titoli della voce di menu nei tre stati
        assert_eq!(AppearanceMode::System.menu_title(), "Aspetto: Sistema");
        assert_eq!(AppearanceMode::Light.menu_title(), "Aspetto: Chiaro");
        assert_eq!(AppearanceMode::Dark.menu_title(), "Aspetto: Scuro");
    }

    #[test]
    fn test_appearance_menu_item_attributes() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let title = NSString::from_str(AppearanceMode::System.menu_title());
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &title,
                Some(sel!(toggleAppearance:)),
                ns_string!("t"),
            )
        };
        item.setKeyEquivalentModifierMask(
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );

        assert_eq!(item.title().to_string(), "Aspetto: Sistema");
        assert_eq!(item.keyEquivalent().to_string(), "t");
        let mask = item.keyEquivalentModifierMask();
        assert!(mask.contains(NSEventModifierFlags::Command));
        assert!(mask.contains(NSEventModifierFlags::Shift));
        assert_eq!(item.action(), Some(sel!(toggleAppearance:)));
    }

    #[test]
    fn test_second_button_active_color_differs_by_appearance() {
        let aqua =
            unsafe { NSAppearance::appearanceNamed(NSAppearanceNameAqua) }.expect("apparenza Aqua");
        let dark_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) }
            .expect("apparenza DarkAqua");

        let color_light = second_button_active_color_for_appearance(&aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB per apparenza chiara");
        let color_dark = second_button_active_color_for_appearance(&dark_aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB per apparenza scura");

        let r_light = color_light.redComponent();
        let r_dark = color_dark.redComponent();
        let g_light = color_light.greenComponent();
        let g_dark = color_dark.greenComponent();
        let b_light = color_light.blueComponent();
        let b_dark = color_dark.blueComponent();

        // Verifica che il colore calcolato sotto le due apparenze differisca
        assert!(
            (r_light - r_dark).abs() > 0.05
                || (g_light - g_dark).abs() > 0.05
                || (b_light - b_dark).abs() > 0.05,
            "Il colore scelto per il 2º attivo deve differire fra apparenza chiara ({r_light}) e scura ({r_dark})"
        );

        // Verifica corrispondenza componenti della variante scura (#1e1e1e)
        assert!((r_dark - DARK_SECOND_RED).abs() < 1e-3);
        assert!((g_dark - DARK_SECOND_GREEN).abs() < 1e-3);
        assert!((b_dark - DARK_SECOND_BLUE).abs() < 1e-3);

        // Verifica corrispondenza componenti della variante chiara (#424242)
        assert!((r_light - LIGHT_SECOND_ACTIVE_RED).abs() < 1e-3);
        assert!((g_light - LIGHT_SECOND_ACTIVE_GREEN).abs() < 1e-3);
        assert!((b_light - LIGHT_SECOND_ACTIVE_BLUE).abs() < 1e-3);
    }

    #[test]
    fn test_second_label_color_differs_by_appearance() {
        let aqua =
            unsafe { NSAppearance::appearanceNamed(NSAppearanceNameAqua) }.expect("apparenza Aqua");
        let dark_aqua = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) }
            .expect("apparenza DarkAqua");

        let color_light = second_label_color_for_appearance(&aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB etichetta secondaria per apparenza chiara");
        let color_dark = second_label_color_for_appearance(&dark_aqua)
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB etichetta secondaria per apparenza scura");

        let r_light = color_light.redComponent();
        let r_dark = color_dark.redComponent();
        let g_light = color_light.greenComponent();
        let g_dark = color_dark.greenComponent();
        let b_light = color_light.blueComponent();
        let b_dark = color_dark.blueComponent();

        // Verifica che il colore calcolato sotto le due apparenze differisca
        assert!(
            (r_light - r_dark).abs() > 0.05
                || (g_light - g_dark).abs() > 0.05
                || (b_light - b_dark).abs() > 0.05,
            "Il colore scelto per l'etichetta 2º deve differire fra apparenza chiara ({r_light}) e scura ({r_dark})"
        );

        // Verifica corrispondenza componenti della variante chiara (#856900)
        assert!((r_light - LIGHT_SECOND_LABEL_RED).abs() < 1e-3);
        assert!((g_light - LIGHT_SECOND_LABEL_GREEN).abs() < 1e-3);
        assert!((b_light - LIGHT_SECOND_LABEL_BLUE).abs() < 1e-3);
    }

    #[test]
    fn test_controller_appearance_toggle_cycle() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);
            let display_x = create_display_row(
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );
            let display_y = create_display_row(
                NSRect::new(NSPoint::new(0.0, 31.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );
            let display_z = create_display_row(
                NSRect::new(NSPoint::new(0.0, 62.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );
            let display_t = create_display_row(
                NSRect::new(NSPoint::new(0.0, 93.0), NSSize::new(100.0, 31.0)),
                &font,
                mtm,
            );

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            let menu_item = NSMenuItem::new(mtm);
            menu_item.setTitle(&NSString::from_str(AppearanceMode::System.menu_title()));
            let dummy_btn = NSButton::new(mtm);
            controller.attach_views(AttachedViews {
                window: None,
                toggle_button: dummy_btn.clone(),
                second_button: dummy_btn.clone(),
                angle_button: dummy_btn.clone(),
                scientific_buttons: Vec::new(),
                keypad_buttons: Vec::new(),
                capsule_buttons: Vec::new(),
                memory_buttons: Vec::new(),
                separators: Vec::new(),
                programmer_hex_buttons: Vec::new(),
                programmer_bit_op_buttons: Vec::new(),
                programmer_base_buttons: Vec::new(),
                programmer_bit_buttons: Vec::new(),
                view_mode_menu_item: None,
                appearance_menu_item: Some(menu_item.clone()),
            });

            // Assicura lo stato iniziale per il test (ripristinato poi da with_prefs)
            save_pref_appearance(AppearanceMode::System);

            // 1. Iniziale: Sistema
            assert_eq!(controller.appearance_mode(), AppearanceMode::System);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Sistema");
            assert_eq!(load_pref_appearance(), AppearanceMode::System);

            // 2. Primo toggle: Chiaro
            controller.toggle_appearance();
            assert_eq!(controller.appearance_mode(), AppearanceMode::Light);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Chiaro");
            assert_eq!(load_pref_appearance(), AppearanceMode::Light);

            // 3. Secondo toggle: Scuro
            controller.toggle_appearance();
            assert_eq!(controller.appearance_mode(), AppearanceMode::Dark);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Scuro");
            assert_eq!(load_pref_appearance(), AppearanceMode::Dark);

            // 4. Terzo toggle: torna a Sistema
            controller.toggle_appearance();
            assert_eq!(controller.appearance_mode(), AppearanceMode::System);
            assert_eq!(menu_item.title().to_string(), "Aspetto: Sistema");
            assert_eq!(load_pref_appearance(), AppearanceMode::System);
        });
    }

    #[test]
    fn test_compute_display_rows_biting_case_lift_disabled_vs_enabled() {
        // Test che morde: con [5, 5], buffer "3" e sollevamento disabilitato (es. dopo ENTER),
        // le 4 righe visibili devono essere "3", "5", "", "" — NON "3", "5", "5".
        let mut e_dis = Engine::new();
        e_dis.eval_line("5 enter").expect("5 enter");
        assert_eq!(e_dis.stack(), &[Value::Real(5.0), Value::Real(5.0)]);
        assert!(!e_dis.lift_enabled());
        let (x, y, z, t) = compute_display_rows(&e_dis, "3", PendingState::None);
        assert_eq!(x, "3");
        assert_eq!(y, "5");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Con sollevamento abilitato e stack [5] con buffer "3",
        // le 4 righe visibili sono ugualmente "3", "5", "", "" (qui il 3 impila davvero).
        let mut e_en = Engine::new();
        e_en.eval_line("5").expect("5");
        assert_eq!(e_en.stack(), &[Value::Real(5.0)]);
        assert!(e_en.lift_enabled());
        let (x, y, z, t) = compute_display_rows(&e_en, "3", PendingState::None);
        assert_eq!(x, "3");
        assert_eq!(y, "5");
        assert_eq!(z, "");
        assert_eq!(t, "");

        // Con stack profondo [10, 20, 30, 30] (dopo 10 20 30 enter) e buffer "7" con lift disabilitato:
        // la riga X è "7", sotto ci sono "30", "20", "10" (la vista è shiftata di 1).
        let mut e_deep = Engine::new();
        e_deep.eval_line("10 20 30 enter").expect("10 20 30 enter");
        assert_eq!(e_deep.stack().len(), 4);
        assert!(!e_deep.lift_enabled());
        let (x, y, z, t) = compute_display_rows(&e_deep, "7", PendingState::None);
        assert_eq!(x, "7");
        assert_eq!(y, "30");
        assert_eq!(z, "20");
        assert_eq!(t, "10");
    }

    #[test]
    fn test_compute_display_rows_store_op() {
        let mut engine = Engine::new();
        engine.eval_line("10 20 30").expect("setup");
        let (x, y, z, t) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Add));
        assert_eq!(x, "STO+ _");
        assert_eq!(y, "30");
        assert_eq!(z, "20");
        assert_eq!(t, "10");

        let (x, _, _, _) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Sub));
        assert_eq!(x, "STO- _");

        let (x, _, _, _) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Mul));
        assert_eq!(x, "STO* _");

        let (x, _, _, _) = compute_display_rows(&engine, "", PendingState::StoreOp(Op::Div));
        assert_eq!(x, "STO/ _");
    }

    #[test]
    fn test_toggle_button_fits_prog_text_width() {
        let prog_w = measured_prog_width();
        assert!(
            prog_w > 20.0 && prog_w < 30.0,
            "Larghezza testo 'Prog': {}",
            prog_w
        );

        let btn_w = toggle_button_width();
        assert!(
            btn_w >= prog_w + TOGGLE_BUTTON_MARGIN,
            "Larghezza pulsante ({}) deve coprire larghezza testo ({}) + margine ({})",
            btn_w,
            prog_w,
            TOGGLE_BUTTON_MARGIN
        );
        assert!(
            btn_w >= prog_w + 12.0,
            "Pulsante commutatore ({}) deve contenere 'Prog' ({}) per intero con margine",
            btn_w,
            prog_w
        );

        // Verifica le etichette per vista corrente
        let std_spec = toggle_button_spec(ViewMode::Standard);
        assert_eq!(std_spec.title, "Std");
        assert_eq!(std_spec.x, 62.0);
        assert_eq!(std_spec.y, 440.0);
        assert_eq!(std_spec.height, 28.0);
        assert_eq!(std_spec.width, btn_w);

        let sci_spec = toggle_button_spec(ViewMode::Scientific);
        assert_eq!(sci_spec.title, "Sci");
        assert_eq!(sci_spec.x, 62.0);
        assert_eq!(sci_spec.y, 560.0);
        assert_eq!(sci_spec.height, 28.0);
        assert_eq!(sci_spec.width, btn_w);

        let prog_spec = toggle_button_spec(ViewMode::Programmer);
        assert_eq!(prog_spec.title, "Prog");
        assert_eq!(prog_spec.x, 62.0);
        assert_eq!(prog_spec.y, 524.0);
        assert_eq!(prog_spec.height, 28.0);
        assert_eq!(prog_spec.width, btn_w);
    }

    #[test]
    fn test_capsule_row_has_lstx_not_dup() {
        for scientific in [false, true] {
            let specs = capsule_button_specs(scientific);
            assert_eq!(specs.len(), 5);
            assert!(
                specs.iter().any(|b| b.title == "LSTx"),
                "La riga delle capsule deve contenere 'LSTx' (scientific: {scientific})"
            );
            assert!(
                !specs.iter().any(|b| b.title == "dup"),
                "La riga delle capsule non deve contenere 'dup' (scientific: {scientific})"
            );
            assert!(
                !specs.iter().any(|b| b.title == "R↓"),
                "La riga delle capsule non deve contenere 'R↓' (scientific: {scientific})"
            );
            assert!(
                !specs.iter().any(|b| b.title == "R↑"),
                "La riga delle capsule non deve contenere 'R↑' (scientific: {scientific})"
            );
            let titles: Vec<&str> = specs.iter().map(|b| b.title).collect();
            assert_eq!(titles, ["x⇄y", "LSTx", "drop", "STO", "RCL"]);

            let lstx = specs.iter().find(|b| b.title == "LSTx").unwrap();
            assert_eq!(lstx.width, 38.0);
            assert_eq!(lstx.height, 28.0);
            assert_eq!(lstx.shortcut, "L");
            assert!(
                lstx.tooltip.contains("richiama l'ultimo X — L"),
                "Tooltip LSTx: {}",
                lstx.tooltip
            );
        }

        // Verifica che le capsule non si sovrappongano al tasto 2º della vista base
        let base_caps = capsule_button_specs(false);
        let sec_spec = second_button_spec_for_mode(ViewMode::Standard);
        for cap in &base_caps {
            let overlap_x = cap.x < sec_spec.x + sec_spec.width && cap.x + cap.width > sec_spec.x;
            let overlap_y = cap.y < sec_spec.y + sec_spec.height && cap.y + cap.height > sec_spec.y;
            assert!(
                !(overlap_x && overlap_y),
                "La capsula '{}' si sovrappone al tasto 2º",
                cap.title
            );
        }

        assert_eq!(action_to_op("LSTx"), Some(Op::LastX));
        assert_eq!(action_to_op("lastx"), Some(Op::LastX));
        assert_eq!(key_to_action("l"), Some("LSTx"));
        assert_eq!(key_to_action("L"), Some("LSTx"));
        assert_eq!(key_to_action("d"), None);
    }

    #[test]
    fn test_backspace_and_clx_four_behavior_rows() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // Riga 1: numero in corso con cifre ("12")
        // Caso A: ⌫ normale -> toglie l'ultima cifra ("1")
        controller.handle_action("1");
        controller.handle_action("2");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "12");
        controller.handle_action("⌫");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "1");
        assert_eq!(display_x.stringValue().to_string(), "1");

        // Caso B: con 2º armato (CLX) -> X = 0 e cancella il numero, disarmando 2º (one-shot: Fase 9z3)
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("⌫");
        assert!(controller.ivars().buffer.borrow().is_empty());
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );
        assert!(
            !*controller.ivars().second_function.borrow(),
            "2º deve disarmarsi dopo un solo uso (Fase 9z3)"
        );

        // Riga 2 e 3: nessun numero in corso / senza cifre (buffer vuoto)
        // Caso C: stack con valore [42.0], ⌫ normale -> X = 0
        controller.handle_action("4");
        controller.handle_action("2");
        controller.handle_action("enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(42.0))
        );
        controller.handle_action("⌫");
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );

        // Caso D: stack con valore [99.0], 2º armato (CLX) -> X = 0
        controller.handle_action("9");
        controller.handle_action("9");
        controller.handle_action("enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(99.0))
        );
        controller.handle_action("2º");
        controller.handle_action("⌫");
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );

        // Caso E: azione diretta CLX con buffer -> azzera e X = 0
        controller.handle_action("7");
        controller.handle_action("CLX");
        assert!(controller.ivars().buffer.borrow().is_empty());
        assert_eq!(display_x.stringValue().to_string(), "0");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0))
        );
    }

    #[test]
    fn test_enter_produces_op_enter() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        controller.handle_action("5");
        controller.handle_action("enter");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(5.0), Value::Real(5.0)]
        );
        assert!(!controller.ivars().engine.borrow().lift_enabled());
    }

    #[test]
    fn test_display_workflow_enter_number_op() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. Inserimento '5' nel buffer
        controller.handle_action("5");
        assert_eq!(display_x.stringValue().to_string(), "5");
        assert_eq!(display_y.stringValue().to_string(), "");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");

        // 2. ENTER -> stack [5, 5], lift disabilitato, buffer vuoto
        controller.handle_action("enter");
        assert_eq!(display_x.stringValue().to_string(), "5");
        assert_eq!(display_y.stringValue().to_string(), "5");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");
        assert!(!controller.ivars().engine.borrow().lift_enabled());

        // 3. Digitando '3' -> X="3", Y="5", Z="", T="" (NON "3, 5, 5")
        controller.handle_action("3");
        assert_eq!(display_x.stringValue().to_string(), "3");
        assert_eq!(display_y.stringValue().to_string(), "5");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");

        // 4. Operazione '+' -> 5 + 3 = 8
        controller.handle_action("+");
        assert_eq!(display_x.stringValue().to_string(), "8");
        assert_eq!(display_y.stringValue().to_string(), "");
        assert_eq!(display_z.stringValue().to_string(), "");
        assert_eq!(display_t.stringValue().to_string(), "");
        assert_eq!(controller.current_display_text(), "8");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(8.0)]
        );
        assert!(controller.ivars().engine.borrow().lift_enabled());
    }

    #[test]
    fn test_scientific_twelve_inverse_pairs_actions() {
        // Verifica per ognuno dei 12 tasti la coppia (azione di 1º, azione di 2º)
        // controllando la perfetta corrispondenza con la tavola condivisa INVERSE_PAIRS
        assert_eq!(INVERSE_PAIRS.len(), 12);

        for pair in &INVERSE_PAIRS {
            let op1 = scientific_op_for_slot(pair.slot, false)
                .unwrap_or_else(|| panic!("Slot {} livello 1 deve avere un'operazione", pair.slot));
            let op2 = scientific_op_for_slot(pair.slot, true)
                .unwrap_or_else(|| panic!("Slot {} livello 2 deve avere un'operazione", pair.slot));

            let (expected_op1, expected_op2) = pair.ops().unwrap();
            assert_eq!(
                op1,
                expected_op1,
                "Slot {} livello 1: {:?} != {:?}",
                pair.slot + 1,
                op1,
                expected_op1
            );
            assert_eq!(
                op2,
                expected_op2,
                "Slot {} livello 2: {:?} != {:?}",
                pair.slot + 1,
                op2,
                expected_op2
            );
        }
    }

    #[test]
    fn test_display_labels_and_stack_counter() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // Verifica le quattro etichette con il nome giusto nell'ordine dall'alto in basso: T:, Z:, Y:, X:
        let labels = controller.display_labels();
        assert_eq!(labels[0].stringValue().to_string(), "T:");
        assert_eq!(labels[1].stringValue().to_string(), "Z:");
        assert_eq!(labels[2].stringValue().to_string(), "Y:");
        assert_eq!(labels[3].stringValue().to_string(), "X:");

        // Verifica STACK: n a stack vuoto (0)
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 0"
        );

        // Impila 1 valore -> STACK: 1
        controller.handle_action("1");
        controller.handle_action("enter");
        controller.handle_action("drop");
        assert_eq!(controller.ivars().engine.borrow().stack().len(), 1);
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 1"
        );

        // Duplica con 4 enter per portare lo stack esattamente a 5 elementi -> STACK: 5
        controller.handle_action("enter"); // 2
        controller.handle_action("enter"); // 3
        controller.handle_action("enter"); // 4
        controller.handle_action("enter"); // 5
        assert_eq!(controller.ivars().engine.borrow().stack().len(), 5);
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 5"
        );
    }

    #[test]
    fn test_display_labels_geometric_alignment() {
        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);

            let controller = RpnController::new(
                [
                    display_x.clone(),
                    display_y.clone(),
                    display_z.clone(),
                    display_t.clone(),
                ],
                mode,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            // [T, Z, Y, X]
            let labels = controller.display_labels();
            let x_t = labels[0].frame().origin.x;
            let x_z = labels[1].frame().origin.x;
            let x_y = labels[2].frame().origin.x;
            let x_x = labels[3].frame().origin.x;

            // Prova geometrica che le ascisse di X:, Y:, Z:, T: siano tutte identiche tra loro e pari a 20.0
            assert_eq!(x_t, 20.0, "Ascissa T: non allineata in {:?}", mode);
            assert_eq!(x_z, 20.0, "Ascissa Z: non allineata in {:?}", mode);
            assert_eq!(x_y, 20.0, "Ascissa Y: non allineata in {:?}", mode);
            assert_eq!(x_x, 20.0, "Ascissa X: non allineata in {:?}", mode);
            assert_eq!(x_x, x_y, "Ascissa X != Y in {:?}", mode);
            assert_eq!(x_y, x_z, "Ascissa Y != Z in {:?}", mode);
            assert_eq!(x_z, x_t, "Ascissa Z != T in {:?}", mode);
        }
    }

    #[test]
    fn test_base_keypad_five_columns_and_ee_placement() {
        // Fase 9t: cinque colonne da 92, x = 16, 117, 218, 319, 420
        assert_eq!(KEYPAD_COLS_STANDARD, [16.0, 117.0, 218.0, 319.0, 420.0]);

        let keypad = keypad_button_specs(false);
        assert_eq!(
            keypad.len(),
            25,
            "Il tastierino base deve avere 25 tasti (20 standard + 5 nella quinta colonna)"
        );

        // Fase 9m2g (richiesta di Stefano): l'ultima colonna (x = 420) e' delle quattro
        // operazioni; i tasti di funzione che la occupavano sono passati nella quarta (319),
        // e Clear e Δ% si sono richiusi a sinistra. Mod resta nella riga in basso.
        let expected_colonne = [
            ("÷", 420.0, 352.0, 92.0, "diviso — /", "/", true),
            ("×", 420.0, 268.0, 92.0, "moltiplicato — *", "*", true),
            ("−", 420.0, 184.0, 92.0, "meno — -", "-", true),
            ("+", 420.0, 100.0, 92.0, "più — +", "+", true),
            (
                "⌫",
                319.0,
                352.0,
                92.0,
                "cancella l'ultima cifra — ⌫ · con 2º: azzera X (CLX)",
                "Backspace / Delete",
                false,
            ),
            // Tasto 20: etichetta cambiata da "EE" a "Exp" (tooltip e shortcut invariati)
            (
                "Exp",
                319.0,
                268.0,
                92.0,
                "notazione scientifica — x",
                "x",
                false,
            ),
            (
                "nCr",
                319.0,
                184.0,
                92.0,
                "combinazioni di Y su X — ⇧C",
                "⇧C",
                false,
            ),
            (
                "nPr",
                319.0,
                100.0,
                92.0,
                "disposizioni di Y su X — ⇧P",
                "⇧P",
                false,
            ),
            (
                "Clear",
                218.0,
                352.0,
                92.0,
                "azzera tutto — Esc",
                "Esc",
                false,
            ),
            (
                "Δ%",
                117.0,
                352.0,
                92.0,
                "variazione percentuale — ⌥%",
                "⌥%",
                false,
            ),
            (
                "Mod",
                268.0,
                16.0,
                76.0,
                "resto con il segno del divisore — m",
                "m",
                false,
            ),
        ];
        for (title, exp_x, exp_y, exp_w, exp_tooltip, exp_shortcut, exp_orange) in expected_colonne
        {
            let btn = keypad
                .iter()
                .find(|b| b.title == title)
                .unwrap_or_else(|| panic!("Tasto {title} non trovato nel tastierino"));
            assert_eq!(btn.x, exp_x, "Coordinata x del tasto {title}");
            assert_eq!(btn.y, exp_y, "Coordinata y del tasto {title}");
            assert_eq!(btn.width, exp_w, "Larghezza del tasto {title}");
            assert_eq!(btn.height, 76.0);
            assert_eq!(btn.tooltip, exp_tooltip, "Tooltip errato per {title}");
            assert_eq!(btn.shortcut, exp_shortcut, "Scorciatoia errata per {title}");
            assert_eq!(
                btn.is_orange, exp_orange,
                "Arancione errato per {title}: le quattro operazioni sono arancioni, i tasti di funzione no"
            );
        }

        // Le operazioni e i tasti di funzione passano dalla mappa delle azioni; ⌫ e Clear no
        // (hanno un ramo proprio nel dispatch delle UI, e azzerano invece di applicare un'operazione).
        for t in ["+", "−", "×", "÷", "Exp", "nCr", "nPr", "Δ%", "Mod"] {
            assert!(
                action_to_op(t).is_some(),
                "la mappa delle azioni deve conoscere {t}"
            );
        }
        assert!(
            action_to_op("EE").is_some(),
            "la mappa delle azioni deve mantenere anche il token storico EE"
        );

        // La richiesta asserita come regola: / * - + tutte nella stessa ultima colonna.
        for op in ["+", "−", "×", "÷"] {
            let btn = keypad
                .iter()
                .find(|b| b.title == op)
                .unwrap_or_else(|| panic!("operazione {op} presente"));
            assert_eq!(
                btn.x, 420.0,
                "l'operazione {op} deve stare nell'ultima colonna (420)"
            );
        }

        // Verifica che tutte le 25 coordinate (x, y) siano distinte (nessuna sovrapposizione)
        let mut coords = HashSet::new();
        for btn in &keypad {
            let key = (btn.x as i32, btn.y as i32);
            assert!(
                coords.insert(key),
                "Sovrapposizione di tasti alla coordinata ({}, {}) con tasto '{}'",
                btn.x,
                btn.y,
                btn.title
            );
        }
        assert_eq!(coords.len(), 25);

        // Verifica che i numeri 0..9 non si siano mossi
        let expected_digit_coords = [
            ("0", 100.0, 16.0),
            ("1", 16.0, 100.0),
            ("2", 117.0, 100.0),
            ("3", 218.0, 100.0),
            ("4", 16.0, 184.0),
            ("5", 117.0, 184.0),
            ("6", 218.0, 184.0),
            ("7", 16.0, 268.0),
            ("8", 117.0, 268.0),
            ("9", 218.0, 268.0),
        ];
        for (digit, exp_x, exp_y) in expected_digit_coords {
            let btn = keypad
                .iter()
                .find(|b| b.title == digit)
                .unwrap_or_else(|| panic!("Cifra {digit} non trovata"));
            assert_eq!(btn.x, exp_x, "Coordinata x della cifra {digit}");
            assert_eq!(btn.y, exp_y, "Coordinata y della cifra {digit}");
        }
    }

    #[test]
    fn test_pi_and_e_as_second_function_of_digits_1_and_2() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let tol = 1e-12;

        // Caso 1: cifra 1 senza 2º inserisce "1" nel buffer
        controller.handle_action("1");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "1");
        controller.handle_action("C");

        // Caso 2: 2º armato + cifra 1 inserisce π nello stack
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("1");
        assert!(controller.ivars().buffer.borrow().is_empty());
        let top_pi = controller
            .ivars()
            .engine
            .borrow()
            .top()
            .expect("top pi")
            .as_f64();
        assert!((top_pi - std::f64::consts::PI).abs() < tol);
        assert!(
            !*controller.ivars().second_function.borrow(),
            "2º deve disarmarsi dopo l'uso del tasto 1 (π)"
        );

        // Azzera per il caso successivo (2º è già disarmato)
        controller.handle_action("C");

        // Caso 3: cifra 2 senza 2º inserisce "2" nel buffer
        controller.handle_action("2");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "2");
        controller.handle_action("C");

        // Caso 4: 2º armato + cifra 2 inserisce e nello stack
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("2");
        assert!(controller.ivars().buffer.borrow().is_empty());
        let top_e = controller
            .ivars()
            .engine
            .borrow()
            .top()
            .expect("top e")
            .as_f64();
        assert!((top_e - std::f64::consts::E).abs() < tol);
        assert!(
            !*controller.ivars().second_function.borrow(),
            "2º deve disarmarsi dopo l'uso del tasto 2 (e)"
        );
    }

    #[test]
    fn test_virgola_decimale_in_standard_fase_9m2f() {
        // Il ramo Real di push_number e' nuovo (fase 9m2f): senza questo test, se la
        // normalizzazione della virgola regredisse non se ne accorgerebbe nessuno.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. "1,5" + enter -> 1.5
        controller.handle_action("1");
        controller.handle_action(",");
        controller.handle_action("5");
        // Nella fase 9m2f il buffer era una String grezza nella UI contenente "1,5".
        // Dalla fase 9n2 il buffer è un passacarte sincronizzato con entry_display() del motore,
        // che espone canonicamente "1.5".
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "1.5");
        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(1.5)),
            "la virgola deve valere separatore decimale"
        );
        assert!(controller.ivars().buffer.borrow().is_empty());

        // 2. Virgola da sola: nella fase 9m2f il buffer restava "," e la conversione f64 falliva;
        //    dalla fase 9n2 la digitazione è gestita dal motore (entry.rs), dove la virgola a campo vuoto
        //    inizia il decimale "0." (modello RealCalc/HP-41), che alla pressione di Enter finalizza
        //    regolarmente a 0.0 nel registro X.
        controller.handle_action(",");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "0.");
        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0)),
            "la virgola da sola nel motore finalizza a 0.0"
        );
        assert!(controller.ivars().buffer.borrow().is_empty());

        // 3. Enter con buffer vuoto non e' un no-op: duplica X (semantica HP documentata in
        //    rpn-core, test_hp_enter_and_lift_semantics). La pila cresce di uno e la cima resta 0.0.
        let profondita = controller.ivars().engine.borrow().stack().len();
        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().stack().len(),
            profondita + 1,
            "enter con buffer vuoto duplica X"
        );
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0)),
            "enter con buffer vuoto duplica X, non ne inventa un altro"
        );
    }

    #[test]
    fn test_programmatore_cifre_esadecimali_fase_9m2f() {
        // Due difetti trovati da Stefano (10/12/2026) provando l'app:
        // - la E in base HEX deve inserire la cifra esadecimale 14, non il numero di Nepero;
        // - le lettere A..F, quando la base non e' HEX, non devono fare nulla.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Hex,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. Base HEX: la E e' la cifra 14, non Nepero
        controller.ivars().engine.borrow_mut().set_base(Base::Hex);
        controller
            .ivars()
            .engine
            .borrow_mut()
            .set_number_mode(NumberMode::Integer);
        controller.handle_action("E");
        assert_eq!(
            controller.ivars().buffer.borrow().as_str(),
            "E",
            "in base HEX la E deve finire nel buffer come cifra"
        );
        assert!(
            controller.ivars().engine.borrow().stack().is_empty(),
            "in base HEX la E non deve applicare Nepero: pila {:?}",
            controller.ivars().engine.borrow().stack()
        );

        // 1b. e con enter la E vale 14, non 2.71828
        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Int(14)),
            "in base HEX la E impilata deve valere 14"
        );

        // 2. Base DEC: le lettere A..F non devono fare nulla
        controller.ivars().engine.borrow_mut().set_base(Base::Dec);
        controller.handle_action("C");
        for lettera in ["A", "B", "C_hex", "D", "E", "F"] {
            controller.handle_action(lettera);
            assert!(
                controller.ivars().buffer.borrow().is_empty(),
                "in base DEC la lettera {lettera} non deve scrivere nel buffer: {:?}",
                controller.ivars().buffer.borrow().as_str()
            );
            assert!(
                controller.ivars().engine.borrow().stack().is_empty(),
                "in base DEC la lettera {lettera} non deve toccare la pila"
            );
        }
    }

    #[test]
    fn test_programmatore_seconda_funzione_fase_9m2f() {
        // Difetto 1 trovato da Stefano (10/12/2026):
        // Nel programmatore il tasto 2º deve armare lo stato e il tasto successivo disarmarlo;
        // con il 2º armato, il ⌫ del programmatore deve fare CLX (azzera X) invece di cancellare l'ultima cifra.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Programmer,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. Digita 42 e premi Enter: stack X = 42
        controller.handle_action("4");
        controller.handle_action("2");
        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Int(42)),
            "la cima della pila deve essere 42"
        );

        // 2. Arma 2º nel programmatore: deve risultare armato
        assert!(!*controller.ivars().second_function.borrow());
        controller.handle_action("2º");
        assert!(
            *controller.ivars().second_function.borrow(),
            "nel programmatore il tasto 2º deve risultare armato"
        );

        // 3. Con 2º armato, ⌫ deve fare CLX (azzera X a 0) e disarmare 2º
        controller.handle_action("⌫");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Int(0)),
            "con 2º armato il tasto ⌫ deve azzerare X (CLX)"
        );
        assert!(
            !*controller.ivars().second_function.borrow(),
            "il tasto ⌫ deve consumare l'armamento one-shot del 2º"
        );

        // 4. Arma 2º e premi un altro tasto (es. '5'): deve disarmarsi
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.handle_action("5");
        assert!(
            !*controller.ivars().second_function.borrow(),
            "qualsiasi tasto deve disarmare il 2º (one-shot D24)"
        );
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "5");

        // 5. Senza 2º armato, ⌫ cancella l'ultima cifra dal buffer
        controller.handle_action("⌫");
        assert!(controller.ivars().buffer.borrow().is_empty());
    }

    #[test]
    fn test_memory_keys_headless_semantics_fase_9m2() {
        // I quattro tasti di memoria sono il registro 0 (D25): gli stessi casi provati nella
        // crate GTK e in quella Windows, perche' le tre UI devono dire la stessa cosa.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. MS con X=42, poi MR da' 42
        controller.handle_action("4");
        controller.handle_action("2");
        controller.handle_action("MS");
        assert_eq!(
            controller.ivars().engine.borrow().registers()[0],
            Value::Real(42.0)
        );
        controller.handle_action("C");
        assert_eq!(controller.ivars().engine.borrow().stack().len(), 0);
        controller.handle_action("MR");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(42.0)]
        );

        // 2. M+ due volte con X=5 lascia 10 nel registro 0
        controller.handle_action("C");
        controller.handle_action("0");
        controller.handle_action("MS");
        controller.handle_action("5");
        controller.handle_action("M+");
        controller.handle_action("5");
        controller.handle_action("M+");
        assert_eq!(
            controller.ivars().engine.borrow().registers()[0],
            Value::Real(10.0)
        );

        // 3. M- con X=5 su 10 lascia 5
        controller.handle_action("5");
        controller.handle_action("M\u{2212}");
        assert_eq!(
            controller.ivars().engine.borrow().registers()[0],
            Value::Real(5.0)
        );

        // 4. MS sovrascrive senza sommare
        controller.handle_action("9");
        controller.handle_action("9");
        controller.handle_action("MS");
        assert_eq!(
            controller.ivars().engine.borrow().registers()[0],
            Value::Real(99.0)
        );

        // 5. STO 0 seguito da MR restituisce la stessa cella: registro 0 e M sono la stessa cosa
        controller.handle_action("C");
        controller.handle_action("7");
        controller.handle_action("STO");
        controller.handle_action("0");
        assert_eq!(
            controller.ivars().engine.borrow().registers()[0],
            Value::Real(7.0)
        );
        controller.handle_action("C");
        controller.handle_action("MR");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(7.0)]
        );

        // 6. MR fa il lift come RCL: il numero in digitazione viene consolidato e MR impilato sopra
        controller.handle_action("C");
        controller.handle_action("7");
        controller.handle_action("MS");
        controller.handle_action("C");
        controller.handle_action("1");
        controller.handle_action("0");
        controller.handle_action("MR");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(10.0), Value::Real(7.0)]
        );
    }

    /// Fase 9m2h — il difetto riferito da Stefano: dopo aver cliccato il `2º` e aver usato la
    /// seconda funzione di un tasto, il tasto restava NERO con l'etichetta invisibile (sfondo
    /// ancora armato, stile gia' tornato a riposo). L'invariante e' che lo sfondo dipinto
    /// corrisponda sempre allo stile del tasto, in tutte le viste.
    #[test]
    fn test_il_2o_torna_a_riposo_dopo_la_seconda_funzione_fase_9m2h() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);

            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let controller = RpnController::new(
                    [
                        create_display_row(NSRect::ZERO, &font, mtm),
                        create_display_row(NSRect::ZERO, &font, mtm),
                        create_display_row(NSRect::ZERO, &font, mtm),
                        create_display_row(NSRect::ZERO, &font, mtm),
                    ],
                    mode,
                    AngleMode::Deg,
                    Base::Dec,
                    AppearanceMode::System,
                    DisplayStyle::default(),
                    mtm,
                );
                let buttons = setup_all_buttons_for_mode(&controller, mode, mtm);
                let sec = buttons
                    .iter()
                    .find(|b| b.action() == "2º")
                    .expect("tasto 2º presente");

                // 1. A riposo lo sfondo dipinto e' quello dello stile del tasto.
                assert_color(
                    layer_background(sec),
                    sec.style().background,
                    "in {mode:?} a riposo lo sfondo deve corrispondere allo stile",
                );

                // 2. Armato: lo STILE passa ad attivo. Lo sfondo lo ridipinge il lampo quando
                //    scade il suo timer (e' il suo mestiere, non quello di questo codice):
                //    qui si verifica lo stile, che e' la sorgente di verita'.
                let stile_riposo = sec.style();
                controller.handle_action("2º");
                assert!(
                    *controller.ivars().second_function.borrow(),
                    "in {mode:?} il 2º deve armarsi"
                );
                assert_ne!(
                    sec.style().background,
                    stile_riposo.background,
                    "in {mode:?} armato lo stile del 2º deve differire da quello di riposo"
                );

                // 3. Si usa la seconda funzione di un tasto (CLX su ⌫: il caso della segnalazione).
                controller.handle_action("⌫");
                assert!(
                    !*controller.ivars().second_function.borrow(),
                    "in {mode:?} l'armamento deve essere consumato"
                );

                // 4. Ed e' QUI il difetto: lo stile torna a riposo ma lo sfondo restava nero.
                assert_color(
                    layer_background(sec),
                    sec.style().background,
                    "in {mode:?} dopo la seconda funzione lo sfondo del 2º deve tornare a riposo",
                );
            }
        });
    }

    #[test]
    fn test_second_function_one_shot_dispatch() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. Arma 2º ed esegui un tasto con seconda funzione (⌫ → CLX):
        // (a) effetto della seconda funzione (CLX: azzera X a 0.0 e svuota buffer)
        // (b) 2º disarmato
        controller.handle_action("4");
        controller.handle_action("2");
        assert_eq!(controller.ivars().buffer.borrow().as_str(), "42");
        controller.handle_action("2º");
        assert!(
            *controller.ivars().second_function.borrow(),
            "2º deve essere armato"
        );
        controller.handle_action("⌫");
        assert!(
            controller.ivars().buffer.borrow().is_empty(),
            "buffer svuotato da CLX"
        );
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(0.0)),
            "CLX deve impostare il registro X a 0.0"
        );
        assert!(
            !*controller.ivars().second_function.borrow(),
            "2º deve essere disarmato dopo l'azione con seconda funzione"
        );

        // 2. Arma 2º ed esegui un tasto SENZA seconda funzione (+):
        // (a) effetto della funzione primaria (+: somma 3 e 4 dando 7)
        // (b) 2º disarmato
        controller.handle_action("C");
        controller.handle_action("3");
        controller.handle_action("enter");
        controller.handle_action("4");
        controller.handle_action("2º");
        assert!(
            *controller.ivars().second_function.borrow(),
            "2º deve essere armato"
        );
        controller.handle_action("+");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(7.0)),
            "Il tasto '+' deve eseguire la funzione primaria"
        );
        assert!(
            !*controller.ivars().second_function.borrow(),
            "2º deve essere disarmato dopo un tasto primario"
        );

        // 3. Premere 2º due volte non deve lasciare l'armamento acceso
        controller.handle_action("2º");
        assert!(
            *controller.ivars().second_function.borrow(),
            "primo clic arma 2º"
        );
        controller.handle_action("2º");
        assert!(
            !*controller.ivars().second_function.borrow(),
            "secondo clic disarma 2º"
        );

        // 4. Voci di menu non consumano l'armamento (→HMS / →H)
        controller.handle_action("2º");
        assert!(*controller.ivars().second_function.borrow());
        controller.convert_to_hms();
        assert!(
            *controller.ivars().second_function.borrow(),
            "Le voci di menu non devono consumare l'armamento di 2º"
        );
        controller.handle_action("C");
        assert!(
            !*controller.ivars().second_function.borrow(),
            "Il tasto C consuma l'armamento di 2º"
        );

        // 5. Il tasto dell'ANGOLO non consuma l'armamento su macOS: e' cablato a `toggleAngleMode:`
        //    -> `toggle_angle_mode()`, fuori dall'imbuto dei tasti (come GTK, e come Win32 dopo la
        //    correzione della 9z3). Non e' asseribile da qui: il metodo vive dentro `define_class!`
        //    ed e' privato (E0624), quindi la proprieta' e' bloccata su Win32 da
        //    `test_win32_second_function_one_shot_semantics` (sezione 6) e qui resta la lettura.
    }

    #[test]
    fn test_format_menu_and_checkmarks() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let (_format_menu_item, format_menu) = create_format_menu(&controller, mtm);
        assert_eq!(format_menu.title().to_string(), "Formato numerico");

        // Voci attese nel sottomenu
        let item_norm = format_menu
            .itemWithTitle(ns_string!("Norm"))
            .expect("Norm item");
        let item_fix = format_menu
            .itemWithTitle(ns_string!("Fix"))
            .expect("Fix item");
        let item_sci = format_menu
            .itemWithTitle(ns_string!("Sci"))
            .expect("Sci item");
        let item_eng = format_menu
            .itemWithTitle(ns_string!("Eng"))
            .expect("Eng item");

        // Voci di conversione (Fase 8t)
        assert!(format_menu.itemWithTitle(ns_string!("→HMS")).is_some());
        assert!(format_menu.itemWithTitle(ns_string!("→H")).is_some());

        // Cifre decimali 0..=9
        for d in 0..=9 {
            let title = NSString::from_str(&d.to_string());
            assert!(
                format_menu.itemWithTitle(&title).is_some(),
                "Voce decimale '{d}' mancante nel menu"
            );
        }

        // Stato iniziale: Norm 4
        assert_eq!(item_norm.state(), NSControlStateValueOn);
        assert_eq!(item_fix.state(), NSControlStateValueOff);
        assert_eq!(item_sci.state(), NSControlStateValueOff);
        assert_eq!(item_eng.state(), NSControlStateValueOff);

        let item_dec4 = format_menu.itemWithTitle(ns_string!("4")).unwrap();
        assert_eq!(item_dec4.state(), NSControlStateValueOn);
        let item_dec2 = format_menu.itemWithTitle(ns_string!("2")).unwrap();
        assert_eq!(item_dec2.state(), NSControlStateValueOff);

        // Seleziona Fix
        controller.select_format_fix();
        assert_eq!(controller.display_style().format, DisplayFormat::Fix);
        assert_eq!(item_norm.state(), NSControlStateValueOff);
        assert_eq!(item_fix.state(), NSControlStateValueOn);
        assert_eq!(item_sci.state(), NSControlStateValueOff);
        assert_eq!(item_eng.state(), NSControlStateValueOff);

        // Seleziona 2 decimali
        controller.select_decimals(2);
        assert_eq!(controller.display_style().decimals, 2);
        assert_eq!(item_dec2.state(), NSControlStateValueOn);
        assert_eq!(item_dec4.state(), NSControlStateValueOff);

        // Seleziona Sci
        controller.select_format_sci();
        assert_eq!(controller.display_style().format, DisplayFormat::Sci);
        assert_eq!(item_sci.state(), NSControlStateValueOn);
        assert_eq!(item_fix.state(), NSControlStateValueOff);

        // Seleziona Eng
        controller.select_format_eng();
        assert_eq!(controller.display_style().format, DisplayFormat::Eng);
        assert_eq!(item_eng.state(), NSControlStateValueOn);
        assert_eq!(item_sci.state(), NSControlStateValueOff);

        // Seleziona Frac
        let item_frac = format_menu
            .itemWithTitle(ns_string!("Frazione"))
            .expect("voce Frazione presente");
        controller.select_format_frac();
        assert_eq!(controller.display_style().format, DisplayFormat::Frac);
        assert_eq!(item_frac.state(), NSControlStateValueOn);
        assert_eq!(item_eng.state(), NSControlStateValueOff);

        // Ritorna a Norm (i decimali 2 rimangono salvati)
        controller.select_format_norm();
        assert_eq!(controller.display_style().format, DisplayFormat::Norm);
        assert_eq!(controller.display_style().decimals, 2);
        assert_eq!(item_norm.state(), NSControlStateValueOn);
        assert_eq!(item_frac.state(), NSControlStateValueOff);
        assert_eq!(item_dec2.state(), NSControlStateValueOn);
    }

    #[test]
    fn test_format_indicator_visibility_and_label() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // 1. Stato iniziale: Norm -> indicatore nascosto e stringa vuota
        assert!(controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            ""
        );
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 0"
        );

        // 2. Fix 2 -> indicatore compare con FIX 2
        controller.select_format_fix();
        controller.select_decimals(2);
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "FIX 2"
        );
        assert_eq!(
            controller.stack_label().stringValue().to_string(),
            "STACK: 0"
        );

        // 3. Sci 3 -> indicatore compare con SCI 3
        controller.select_format_sci();
        controller.select_decimals(3);
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "SCI 3"
        );

        // 4. Eng 6 -> indicatore compare con ENG 6
        controller.select_format_eng();
        controller.select_decimals(6);
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "ENG 6"
        );

        // 5. Frac 1000 -> indicatore compare con FRAC 1000
        controller.select_format_frac();
        assert!(!controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "FRAC 1000"
        );

        // Frac 100 -> indicatore compare con FRAC 100
        controller.select_denominator(100);
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            "FRAC 100"
        );

        // 6. Ritorno a Norm -> indicatore si nasconde e non mostra nulla
        controller.select_format_norm();
        assert!(controller.format_indicator_label().isHidden());
        assert_eq!(
            controller
                .format_indicator_label()
                .stringValue()
                .to_string(),
            ""
        );
    }

    #[test]
    fn test_fase_9m3_memory_indicator_visibility_and_behavior() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let display_x = create_display_row(NSRect::ZERO, &font, mtm);
                let display_y = create_display_row(NSRect::ZERO, &font, mtm);
                let display_z = create_display_row(NSRect::ZERO, &font, mtm);
                let display_t = create_display_row(NSRect::ZERO, &font, mtm);

                let controller = RpnController::new(
                    [display_x, display_y, display_z, display_t],
                    mode,
                    AngleMode::Deg,
                    Base::Dec,
                    AppearanceMode::System,
                    DisplayStyle::default(),
                    mtm,
                );

                // 1. All'avvio con registri a zero: indicatore M nascosto
                assert!(
                    controller.memory_label().isHidden(),
                    "M deve essere nascosto all'avvio nella vista {mode:?}"
                );
                assert_eq!(controller.memory_label().stringValue().to_string(), "M");

                // 2. Digita 42 e premi MS (registro 0 = 42 != 0) -> M diventa visibile
                controller.handle_action("4");
                controller.handle_action("2");
                controller.handle_action("MS");
                assert!(
                    !controller.memory_label().isHidden(),
                    "M deve essere visibile dopo MS con X=42 nella vista {mode:?}"
                );

                // 3. Clear ('C') pulisce lo stack ma non tocca i registri: M resta visibile
                controller.handle_action("C");
                assert!(
                    !controller.memory_label().isHidden(),
                    "M deve rimanere visibile dopo Clear (C) perché il registro 0 vale ancora 42 nella vista {mode:?}"
                );

                // 4. Azzeramento del registro 0 (0 MS) -> M torna nascosto
                controller.handle_action("0");
                controller.handle_action("MS");
                assert!(
                    controller.memory_label().isHidden(),
                    "M deve tornare nascosto dopo l'azzeramento del registro 0 nella vista {mode:?}"
                );

                // 5. Verifica con Undo (⌘Z): salva 99 in MS, poi annulla
                controller.handle_action("9");
                controller.handle_action("9");
                controller.handle_action("MS");
                assert!(
                    !controller.memory_label().isHidden(),
                    "M deve essere visibile dopo 99 MS nella vista {mode:?}"
                );
                controller.undo();
                assert!(
                    controller.memory_label().isHidden(),
                    "M deve tornare nascosto dopo l'annullamento della MS tramite Undo nella vista {mode:?}"
                );
            }
        });
    }

    #[test]
    fn test_fase_9m3_registers_nsuserdefaults_persistence_roundtrip() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);

            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            // 1. Scritto MS con X = 42
            controller.handle_action("4");
            controller.handle_action("2");
            controller.handle_action("MS");

            // 2. STO 7 con X = 15
            controller.handle_action("1");
            controller.handle_action("5");
            controller.handle_action("STO");
            controller.handle_action("7");

            // Rilettura dalle preferenze
            let loaded_regs = load_pref_registers();
            assert_eq!(
                loaded_regs[0],
                Value::Real(42.0),
                "Registro 0 deve valere Real(42.0) nelle preferenze"
            );
            assert_eq!(
                loaded_regs[7],
                Value::Real(15.0),
                "Registro 7 deve valere Real(15.0) nelle preferenze"
            );
            // Gli altri registri non scritti restano Real(0.0)
            for idx in [1, 2, 3, 4, 5, 6, 8, 9] {
                assert_eq!(
                    loaded_regs[idx],
                    Value::Real(0.0),
                    "Registro {idx} deve valere Real(0.0) di riposo"
                );
            }

            // 3. Nuova istanza di controller all'avvio (che rilegge le preferenze salvate)
            let display_x2 = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y2 = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z2 = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t2 = create_display_row(NSRect::ZERO, &font, mtm);
            let controller2 = RpnController::new(
                [display_x2, display_y2, display_z2, display_t2],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            // All'avvio con registro 0 = 42, l'indicatore M deve essere subito visibile!
            assert!(
                !controller2.memory_label().isHidden(),
                "All'avvio con registro 0 ripristinato a 42.0, M deve essere visibile"
            );

            // MR richiama 42 in X
            controller2.handle_action("MR");
            assert_eq!(
                controller2.current_display_text(),
                "42",
                "MR deve richiamare il valore 42 dal registro 0"
            );

            // RCL 7 richiama 15 in X
            controller2.handle_action("RCL");
            controller2.handle_action("7");
            assert_eq!(
                controller2.current_display_text(),
                "15",
                "RCL 7 deve richiamare il valore 15 dal registro 7"
            );
        });
    }

    #[test]
    fn test_display_style_persistence_and_unknown_fallback() {
        with_prefs(|| {
            // Default da suite vuota -> Norm 4 1000
            let initial = load_pref_display_style();
            assert_eq!(
                initial,
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );

            // Salvataggio e lettura Fix 2
            let fix2 = DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
                max_denominator: 1000,
            };
            save_pref_display_style(fix2);
            assert_eq!(load_pref_display_style(), fix2);

            // Salvataggio e lettura Sci 5
            let sci5 = DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 5,
                max_denominator: 1000,
            };
            save_pref_display_style(sci5);
            assert_eq!(load_pref_display_style(), sci5);

            // Salvataggio e lettura Eng 0
            let eng0 = DisplayStyle {
                format: DisplayFormat::Eng,
                decimals: 0,
                max_denominator: 1000,
            };
            save_pref_display_style(eng0);
            assert_eq!(load_pref_display_style(), eng0);

            // Salvataggio e lettura Frac 100
            let frac100 = DisplayStyle {
                format: DisplayFormat::Frac,
                decimals: 4,
                max_denominator: 100,
            };
            save_pref_display_style(frac100);
            assert_eq!(load_pref_display_style(), frac100);

            // Valori sconosciuti in preferenze -> ripiego su Norm 4 1000
            let defaults = prefs_store();
            let key_fmt = NSString::from_str(PREF_KEY_DISPLAY_FORMAT);
            let val_unknown = NSString::from_str("corrotto_boh");
            let key_dec = NSString::from_str(PREF_KEY_DISPLAY_DECIMALS);
            let val_bad_dec = NSString::from_str("999");
            let key_den = NSString::from_str(PREF_KEY_DISPLAY_MAX_DENOMINATOR);
            let val_bad_den = NSString::from_str("42");
            unsafe {
                defaults.setObject_forKey(Some(&val_unknown), &key_fmt);
                defaults.setObject_forKey(Some(&val_bad_dec), &key_dec);
                defaults.setObject_forKey(Some(&val_bad_den), &key_den);
            }
            assert_eq!(
                load_pref_display_style(),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );

            // Parsing con fallback da stringa
            assert_eq!(
                display_style_from_str_lossy("unknown"),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy(""),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("fix 2"),
                DisplayStyle {
                    format: DisplayFormat::Fix,
                    decimals: 2,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("sci 9"),
                DisplayStyle {
                    format: DisplayFormat::Sci,
                    decimals: 9,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("eng 3"),
                DisplayStyle {
                    format: DisplayFormat::Eng,
                    decimals: 3,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("frac 100"),
                DisplayStyle {
                    format: DisplayFormat::Frac,
                    decimals: 4,
                    max_denominator: 100,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("frac 42"),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("frac"),
                DisplayStyle {
                    format: DisplayFormat::Frac,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );
            assert_eq!(
                display_style_from_str_lossy("fix 10"),
                DisplayStyle {
                    format: DisplayFormat::Norm,
                    decimals: 4,
                    max_denominator: 1000,
                }
            );
        });
    }

    #[test]
    fn test_format_menu_fraction_and_denominators() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let (_format_menu_item, format_menu) = create_format_menu(&controller, mtm);

        // 1. La voce Frazione esiste e ha come action selectFormatFrac:
        let item_frac = format_menu
            .itemWithTitle(ns_string!("Frazione"))
            .expect("voce Frazione presente nel menu");
        assert_eq!(item_frac.action(), Some(sel!(selectFormatFrac:)));

        // 2. I quattro denominatori sono presenti e il tag di ciascuno è esattamente il suo valore
        let den_values = [10, 100, 1000, 10000];
        for &expected_den in &den_values {
            let title = NSString::from_str(&expected_den.to_string());
            let den_item = format_menu
                .itemWithTitle(&title)
                .unwrap_or_else(|| panic!("voce denominatore {expected_den} presente nel menu"));
            assert_eq!(den_item.action(), Some(sel!(selectDenominator:)));
            let actual_tag = den_item.tag();
            assert_eq!(
                actual_tag, expected_den as isize,
                "il tag della voce {expected_den} deve essere letto dal menu item ed essere pari a {expected_den}"
            );
        }

        // 3. Test esecuzione action sul controller: selezione Frac e cambio denominatore
        controller.select_format_frac();
        assert_eq!(controller.display_style().format, DisplayFormat::Frac);
        assert_eq!(item_frac.state(), NSControlStateValueOn);

        controller.select_denominator(100);
        assert_eq!(controller.display_style().max_denominator, 100);

        let item_100 = format_menu
            .itemWithTitle(ns_string!("100"))
            .expect("voce 100 presente");
        assert_eq!(item_100.state(), NSControlStateValueOn);

        let item_1000 = format_menu
            .itemWithTitle(ns_string!("1000"))
            .expect("voce 1000 presente");
        assert_eq!(item_1000.state(), NSControlStateValueOff);
    }

    #[test]
    fn test_phase_8t_action_to_op() {
        assert_eq!(action_to_op("→HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("->HMS"), Some(Op::ToHms));
        assert_eq!(action_to_op("hms"), Some(Op::ToHms));
        assert_eq!(action_to_op("HMS"), Some(Op::ToHms));

        assert_eq!(action_to_op("→H"), Some(Op::ToH));
        assert_eq!(action_to_op("->H"), Some(Op::ToH));
        assert_eq!(action_to_op("h"), Some(Op::ToH));
        assert_eq!(action_to_op("H"), Some(Op::ToH));
    }

    #[test]
    fn test_phase_8t_hms_and_h_menu_and_controller() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let (_format_menu_item, format_menu) = create_format_menu(&controller, mtm);

        // Voci di menu →HMS e →H
        let item_hms = format_menu
            .itemWithTitle(ns_string!("→HMS"))
            .expect("voce →HMS presente nel menu");
        assert_eq!(item_hms.keyEquivalent().to_string(), "m");
        assert_eq!(
            item_hms.keyEquivalentModifierMask(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        );
        assert_eq!(item_hms.action(), Some(sel!(convertToHms:)));

        let item_h = format_menu
            .itemWithTitle(ns_string!("→H"))
            .expect("voce →H presente nel menu");
        assert_eq!(item_h.keyEquivalent().to_string(), "h");
        assert_eq!(
            item_h.keyEquivalentModifierMask(),
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift
        );
        assert_eq!(item_h.action(), Some(sel!(convertToH:)));

        // Test esecuzione action su controller:
        // Inserimento 1.5 tramite tasti/buffer
        controller.handle_action("1");
        controller.handle_action(".");
        controller.handle_action("5");
        // Esecuzione convert_to_hms
        controller.convert_to_hms();
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(1.30))
        );
        assert_eq!(
            controller.ivars().display_x.stringValue().to_string(),
            "1.3"
        );

        // Esecuzione convert_to_h
        controller.convert_to_h();
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(1.5))
        );
        assert_eq!(
            controller.ivars().display_x.stringValue().to_string(),
            "1.5"
        );
    }

    #[test]
    fn test_phase_8u_percent_button_tooltip_and_controller() {
        // 1. Verifica specifiche tasto % nel tastierino standard
        let std_keypad = keypad_button_specs(false);
        let pct_btn = std_keypad
            .iter()
            .find(|b| b.title == "%")
            .expect("Tasto % presente nel tastierino base");
        assert_eq!(pct_btn.tooltip, "percentuale di un valore — %");
        assert_eq!(pct_btn.shortcut, "%");
        assert_eq!(pct_btn.title, "%");
        assert_eq!(pct_btn.width, 92.0);
        assert_eq!(pct_btn.height, 76.0);

        // Verifica anche nel tastierino scientifico
        let sci_keypad = keypad_button_specs(true);
        let sci_pct_btn = sci_keypad
            .iter()
            .find(|b| b.title == "%")
            .expect("Tasto % presente nel tastierino scientifico");
        assert_eq!(sci_pct_btn.tooltip, "percentuale di un valore — %");
        assert_eq!(sci_pct_btn.shortcut, "%");

        // 2. Mappatura action e tastiera
        assert_eq!(action_to_op("%"), Some(Op::Percent));
        assert_eq!(key_to_action("%"), Some("%"));

        // 3. Controller: 200 enter 10 % -> 20
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // Digita 200
        controller.handle_action("2");
        controller.handle_action("0");
        controller.handle_action("0");
        controller.handle_action("enter");

        // Digita 10
        controller.handle_action("1");
        controller.handle_action("0");

        // Applica % (Fase 8u2: legge Y senza consumarlo: 200 * 10 / 100 = 20, Y resta 200)
        controller.handle_action("%");

        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(20.0))
        );
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(200.0), Value::Real(20.0)]
        );
        assert_eq!(controller.ivars().display_x.stringValue().to_string(), "20");
        assert_eq!(
            controller.ivars().display_y.stringValue().to_string(),
            "200"
        );
        assert_eq!(
            controller.ivars().engine.borrow().last_x(),
            Value::Real(10.0)
        );

        // Idioma dell'aumento: applicando + su [200, 20] si ottiene 220
        controller.handle_action("+");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(220.0))
        );
        assert_eq!(
            controller.ivars().display_x.stringValue().to_string(),
            "220"
        );
        assert_eq!(controller.ivars().display_y.stringValue().to_string(), "");
    }

    #[test]
    fn test_drawn_labels_match_layout_table() {
        // Verifica che le etichette disegnate su macOS corrispondano a quelle definite nella tavola condivisa rpn-layout.
        // Questo test impedisce che macOS e rpn-layout divergano in futuro.

        // 1. Vista Standard: tutti i 33 tasti disegnati devono corrispondere al catalogo
        let std_buttons = buttons_for_view(ViewMode::Standard);
        let std_catalog = catalog_for_view(ViewMode::Standard);
        assert_eq!(std_buttons.len(), 37);
        assert_eq!(std_catalog.len(), 37);

        for btn in &std_buttons {
            let found = std_catalog.iter().any(|cat| cat.primary_label == btn.title);
            assert!(
                found,
                "Tasto standard con etichetta '{}' non trovato nel catalogo condiviso",
                btn.title
            );
        }

        // Verifica le seconde funzioni bivalenti di standard (1 -> π, 2 -> e, ⌫ -> CLX)
        let cat_1 = std_catalog.iter().find(|k| k.primary_label == "1").unwrap();
        assert_eq!(cat_1.secondary_label, Some("π"));
        let cat_2 = std_catalog.iter().find(|k| k.primary_label == "2").unwrap();
        assert_eq!(cat_2.secondary_label, Some("e"));
        let cat_bs = std_catalog.iter().find(|k| k.primary_label == "⌫").unwrap();
        assert_eq!(cat_bs.secondary_label, Some("CLX"));

        // 2. Vista Scientifica: i 12 slot scientifici mostrano entrambe le etichette delle 12 coppie inverse
        for pair in &INVERSE_PAIRS {
            let slot = &SCI_SLOTS[pair.slot];
            assert_eq!(slot.level1_title, pair.direct_label);
            assert_eq!(slot.level2_title, pair.inverse_label);
        }

        let sci_buttons = buttons_for_view(ViewMode::Scientific);
        let sci_catalog = catalog_for_view(ViewMode::Scientific);
        assert_eq!(sci_buttons.len(), 49);
        assert_eq!(sci_catalog.len(), 49);
        for btn in &sci_buttons {
            let found = sci_catalog.iter().any(|cat| {
                cat.primary_label == btn.title || cat.secondary_label == Some(btn.title)
            });
            assert!(
                found,
                "Tasto scientifico con etichetta '{}' non trovato nel catalogo",
                btn.title
            );
        }

        // Tasto angolare sulla riga delle capsule
        let angle_btn = angle_button_spec(AngleMode::Deg);
        assert_eq!(angle_btn.title, "DEG");

        // 3. Vista Programmatore: tutti i 111 tasti disegnati corrispondono al catalogo
        let prog_buttons = buttons_for_view(ViewMode::Programmer);
        let prog_catalog = catalog_for_view(ViewMode::Programmer);
        assert_eq!(prog_buttons.len(), 115);
        assert_eq!(prog_catalog.len(), 115);

        for btn in &prog_buttons {
            let found = prog_catalog
                .iter()
                .any(|cat| cat.primary_label == btn.title);
            assert!(
                found,
                "Tasto programmatore con etichetta '{}' non trovato nel catalogo",
                btn.title
            );
        }
    }

    #[test]
    fn test_macos_menu_counts_and_labels_match_catalog() {
        use rpn_core::rpn_catalog::{CONSTANTS, CONVERSIONS, FAMILIES};

        let conv_menu = build_conversion_menu_spec(FAMILIES);
        assert_eq!(conv_menu.len(), FAMILIES.len(), "numero famiglie identico");

        let total_conv_items: usize = conv_menu.iter().map(|f| f.items.len()).sum();
        assert_eq!(
            total_conv_items,
            CONVERSIONS.len(),
            "numero conversioni identico: nè una in più nè una in meno"
        );

        for (fam_idx, fam_spec) in conv_menu.iter().enumerate() {
            let expected_fam = &FAMILIES[fam_idx];
            assert_eq!(fam_spec.family_name, expected_fam.menu_title());
            assert_eq!(fam_spec.items.len(), expected_fam.conversions.len());

            for (conv_idx, item) in fam_spec.items.iter().enumerate() {
                let expected_conv = &expected_fam.conversions[conv_idx];
                assert_eq!(item.label, expected_conv.menu_label());
                assert_eq!(item.op, Op::Conv(item.index));
            }
        }

        let const_menu = build_constant_menu_spec(CONSTANTS);
        assert_eq!(
            const_menu.len(),
            CONSTANTS.len(),
            "numero costanti identico: nè una in più nè una in meno"
        );

        for (i, item) in const_menu.iter().enumerate() {
            let expected_const = &CONSTANTS[i];
            assert_eq!(item.label, expected_const.menu_label());
            assert_eq!(item.index, i as u16);
            assert_eq!(item.op, Op::Const(i as u16));
        }

        // Verifica anche la generazione reale degli elementi NSMenu / NSMenuItem
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let conv_menu_item = create_conversion_menu(&controller, mtm);
        let conv_nsmenu = conv_menu_item.submenu().expect("submenu conversioni");
        assert_eq!(conv_nsmenu.numberOfItems(), FAMILIES.len() as isize);

        let mut actual_conv_count = 0;
        for fam_idx in 0..conv_nsmenu.numberOfItems() {
            let fam_item = conv_nsmenu.itemAtIndex(fam_idx).expect("item famiglia");
            let fam_sub = fam_item.submenu().expect("sottomenu famiglia");
            actual_conv_count += fam_sub.numberOfItems();
        }
        assert_eq!(actual_conv_count, CONVERSIONS.len() as isize);

        let const_menu_item = create_constant_menu(&controller, mtm);
        let const_nsmenu = const_menu_item.submenu().expect("submenu costanti");
        assert_eq!(const_nsmenu.numberOfItems(), CONSTANTS.len() as isize);
    }

    #[test]
    fn test_macos_conversion_index_not_off_by_one() {
        use rpn_core::rpn_catalog::FAMILIES;

        let conv_menu = build_conversion_menu_spec(FAMILIES);
        let item_10 = &conv_menu[0].items[9];
        assert_eq!(item_10.index, 9);
        assert_eq!(item_10.label, "km → nmi");

        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        controller.handle_action("1");
        controller.handle_action(".");
        controller.handle_action("8");
        controller.handle_action("5");
        controller.handle_action("2");
        controller.apply_conversion(item_10.index);

        let top = controller.ivars().engine.borrow().top().unwrap();
        match top {
            Value::Real(v) => assert!((v - 1.0).abs() < 1e-12, "1.852 km == 1.0 nmi"),
            _ => panic!("atteso valore reale"),
        }
    }

    #[test]
    fn test_macos_menu_divergence_fails_when_catalog_changes() {
        use rpn_core::rpn_catalog::{
            CONSTANTS, CONVERSIONS, Constant, Conversion, ConversionKind, FAMILIES, Family,
        };

        let extra_conv = Conversion {
            from: "anno luce",
            to: "chilometro",
            symbol_from: "ly",
            symbol_to: "km",
            kind: ConversionKind::Linear(9.4607304725808e12),
        };
        let extra_conversions: &'static [Conversion] =
            Box::leak(vec![extra_conv].into_boxed_slice());
        let extra_family = Family {
            name: "astronomia",
            conversions: extra_conversions,
        };

        let mut dynamic_families = FAMILIES.to_vec();
        dynamic_families.push(extra_family);

        let augmented_menu = build_conversion_menu_spec(&dynamic_families);
        assert_eq!(augmented_menu.len(), 11);
        assert_ne!(augmented_menu.len(), FAMILIES.len());

        let total_aug_items: usize = augmented_menu.iter().map(|f| f.items.len()).sum();
        assert_eq!(total_aug_items, CONVERSIONS.len() + 1);
        assert_ne!(total_aug_items, CONVERSIONS.len());

        let extra_const = Constant {
            symbol: "eps_0",
            name: "costante dielettrica del vuoto",
            value: 8.8541878128e-12,
            unit: "F/m",
        };
        let mut dynamic_constants = CONSTANTS.to_vec();
        dynamic_constants.push(extra_const);

        let augmented_constants = build_constant_menu_spec(&dynamic_constants);
        assert_eq!(augmented_constants.len(), 11);
        assert_ne!(augmented_constants.len(), CONSTANTS.len());
    }

    #[test]
    fn test_macos_action_independent_of_displayed_label() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // Creiamo un NSMenuItem con titolo completamente falso/modificato
        let fake_title = NSString::from_str("ETICHETTA_FALSA_COMPLETAMENTE_MODIFICATA");
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &fake_title,
                Some(sel!(applyConversion:)),
                ns_string!(""),
            )
        };
        // Tag 9 = km → nmi
        item.setTag(9);

        controller.handle_action("1");
        controller.handle_action(".");
        controller.handle_action("8");
        controller.handle_action("5");
        controller.handle_action("2");

        // Invoca l'action Objective-C tramite msg_send passando il menu item come sender
        unsafe {
            let _: () = msg_send![&*controller, applyConversion: &*item];
        }

        let top = controller.ivars().engine.borrow().top().unwrap();
        match top {
            Value::Real(v) => assert!(
                (v - 1.0).abs() < 1e-12,
                "L'azione usa il tag 9, non il testo"
            ),
            _ => panic!("atteso reale"),
        }

        // Modifica solo il tag a 0 (m → ft) lasciando l'etichetta falsa
        item.setTag(0);
        controller.handle_action("1");
        controller.handle_action("0");
        controller.handle_action("0");
        unsafe {
            let _: () = msg_send![&*controller, applyConversion: &*item];
        }
        let top2 = controller.ivars().engine.borrow().top().unwrap();
        match top2 {
            Value::Real(v) => assert!((v - 328.0839895).abs() < 1e-3, "L'azione segue il tag 0"),
            _ => panic!("atteso reale"),
        }

        // Costante con etichetta falsa e tag 0 (c)
        let const_item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &fake_title,
                Some(sel!(applyConstant:)),
                ns_string!(""),
            )
        };
        const_item.setTag(0);
        unsafe {
            let _: () = msg_send![&*controller, applyConstant: &*const_item];
        }
        let top_const = controller.ivars().engine.borrow().top().unwrap();
        match top_const {
            Value::Real(v) => assert_eq!(v, 299_792_458.0),
            _ => panic!("atteso valore di c"),
        }
    }

    #[test]
    fn test_programmer_bit_buttons_reflect_x() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Programmer,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );

            // I bit sono tasti dipinti per ruolo come in produzione: il test deve guardare
            // il colore che il ruolo impone, non un bezel nativo che non esiste piu'.
            let mut bit_buttons = Vec::with_capacity(64);
            let mut bit_chiavi = Vec::with_capacity(64);
            let stile_bit = role_style(
                KeyRole::ProgrammerBit,
                ThemeAppearance::Dark,
                KeyVisualState::Rest,
            );
            let riquadro_bit = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(5.0, 16.0));
            for bit_idx in (0..64).rev() {
                let btn =
                    RpnKeyButton::bare(KeyRole::ProgrammerBit, stile_bit, "", riquadro_bit, mtm);
                btn.setTitle(ns_string!("0"));
                btn.setTag(bit_idx as isize);
                bit_buttons.push(btn.clone().into_super());
                bit_chiavi.push(btn);
            }

            let dummy_btn = NSButton::new(mtm);
            controller.attach_views(AttachedViews {
                window: None,
                toggle_button: dummy_btn.clone(),
                second_button: dummy_btn.clone(),
                angle_button: dummy_btn.clone(),
                scientific_buttons: Vec::new(),
                keypad_buttons: Vec::new(),
                capsule_buttons: Vec::new(),
                memory_buttons: Vec::new(),
                separators: Vec::new(),
                programmer_hex_buttons: Vec::new(),
                programmer_bit_op_buttons: Vec::new(),
                programmer_base_buttons: Vec::new(),
                programmer_bit_buttons: bit_buttons.clone(),
                view_mode_menu_item: None,
                appearance_menu_item: None,
            });

            // 1. Imposta X a 5 tramite input utente (digitazione "5")
            controller.handle_action("5");
            controller.update_display();

            let titles_5: Vec<String> = bit_buttons.iter().map(|b| b.title().to_string()).collect();
            // bit 63 è bit_buttons[0], bit 0 è bit_buttons[63].
            // Con X = 5, bit 0 (indice 63) e bit 2 (indice 61) devono essere "1", tutti gli altri "0".
            for (idx, title) in titles_5.iter().enumerate() {
                let bit_pos = 63 - idx;
                let expected = if bit_pos == 0 || bit_pos == 2 {
                    "1"
                } else {
                    "0"
                };
                assert_eq!(
                    title, expected,
                    "X=5: bit {bit_pos} (indice {idx}) atteso '{expected}', trovato '{title}'"
                );
                assert_bit_color(
                    &bit_chiavi[idx],
                    expected == "1",
                    &format!("X=5: bit {bit_pos}"),
                );
            }

            // 1b. Test del flip su bit 0: da 5 passa a 4 (solo bit 2 acceso)
            controller.handle_bit_click(0);
            assert_eq!(bit_buttons[63].title().to_string(), "0");
            assert_eq!(bit_buttons[61].title().to_string(), "1");
            assert_bit_color(&bit_chiavi[63], false, "flip: bit 0 spento");
            assert_bit_color(&bit_chiavi[61], true, "flip: bit 2 acceso");

            // 2. Imposta X a 0b1010 (= 10 in decimale, bit 1 e bit 3 a 1) in base BIN
            controller.handle_action("C");
            controller.handle_base_action("BIN");
            controller.handle_action("1");
            controller.handle_action("0");
            controller.handle_action("1");
            controller.handle_action("0");
            controller.update_display();

            let titles_bin: Vec<String> =
                bit_buttons.iter().map(|b| b.title().to_string()).collect();
            for (idx, title) in titles_bin.iter().enumerate() {
                let bit_pos = 63 - idx;
                let expected = if bit_pos == 1 || bit_pos == 3 {
                    "1"
                } else {
                    "0"
                };
                assert_eq!(
                    title, expected,
                    "X=0b1010: bit {bit_pos} (indice {idx}) atteso '{expected}', trovato '{title}'"
                );
                assert_bit_color(
                    &bit_chiavi[idx],
                    expected == "1",
                    &format!("X=0b1010: bit {bit_pos}"),
                );
            }

            // 3. Imposta X a 0 tramite "C"
            controller.handle_action("C");
            controller.update_display();

            let titles_0: Vec<String> = bit_buttons.iter().map(|b| b.title().to_string()).collect();
            for (idx, title) in titles_0.iter().enumerate() {
                let bit_pos = 63 - idx;
                assert_eq!(
                    title, "0",
                    "X=0: bit {bit_pos} (indice {idx}) atteso '0', trovato '{title}'"
                );
                assert_bit_color(&bit_chiavi[idx], false, &format!("X=0: bit {bit_pos}"));
            }
        });
    }

    #[test]
    fn test_fase_9n2_macos_esponente_ee_nelle_ui() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [
                display_x.clone(),
                display_y.clone(),
                display_z.clone(),
                display_t.clone(),
            ],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );
        let dummy_btn = NSButton::new(mtm);
        controller.attach_views(AttachedViews {
            window: None,
            toggle_button: dummy_btn.clone(),
            second_button: dummy_btn.clone(),
            angle_button: dummy_btn.clone(),
            scientific_buttons: Vec::new(),
            keypad_buttons: Vec::new(),
            capsule_buttons: Vec::new(),
            memory_buttons: Vec::new(),
            separators: Vec::new(),
            programmer_hex_buttons: Vec::new(),
            programmer_bit_op_buttons: Vec::new(),
            programmer_base_buttons: Vec::new(),
            programmer_bit_buttons: Vec::new(),
            view_mode_menu_item: None,
            appearance_menu_item: None,
        });

        // 1. Digitando 1, ., 2, 3, EE, 5 il display mostra 1.23e5
        controller.handle_action("1");
        controller.handle_action(".");
        controller.handle_action("2");
        controller.handle_action("3");
        assert_eq!(controller.current_display_text(), "1.23");

        controller.handle_action("EE");
        assert_eq!(controller.current_display_text(), "1.23e");

        controller.handle_action("5");
        assert_eq!(controller.current_display_text(), "1.23e5");

        // 2. +/- dentro l'esponente mostra 1.23e-5
        controller.handle_action("+/−");
        assert_eq!(controller.current_display_text(), "1.23e-5");

        // 3. ⌫ nell'esponente torna alla mantissa
        controller.handle_action("⌫");
        assert_eq!(controller.current_display_text(), "1.23e-");
        controller.handle_action("⌫");
        assert_eq!(controller.current_display_text(), "1.23e");
        controller.handle_action("⌫");
        assert_eq!(controller.current_display_text(), "1.23");
        controller.handle_action("⌫");
        assert_eq!(controller.current_display_text(), "1.2");

        // 4. EE su campo vuoto non cambia niente
        controller.handle_action("Clear");
        assert_eq!(controller.current_display_text(), "");
        assert!(controller.ivars().engine.borrow().stack().is_empty());
        controller.handle_action("EE");
        assert_eq!(controller.current_display_text(), "");
        assert!(controller.ivars().engine.borrow().stack().is_empty());
        assert!(controller.ivars().engine.borrow().digit_entry().is_empty());

        // 5. Nello standard 1.23EE5 × 2 fa 246000
        controller.handle_action("1");
        controller.handle_action(".");
        controller.handle_action("2");
        controller.handle_action("3");
        controller.handle_action("EE");
        controller.handle_action("5");
        assert_eq!(controller.current_display_text(), "1.23e5");

        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(123000.0))
        );

        controller.handle_action("2");
        assert_eq!(controller.current_display_text(), "2");

        controller.handle_action("×");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(246000.0))
        );
        assert_eq!(controller.current_display_text(), "246000");

        // 6. La nuova etichetta "Exp" funziona identicamente al token storico "EE"
        controller.handle_action("Clear");
        controller.handle_action("2");
        controller.handle_action("Exp");
        controller.handle_action("3");
        assert_eq!(controller.current_display_text(), "2e3");
        controller.handle_action("Enter");
        assert_eq!(
            controller.ivars().engine.borrow().top(),
            Some(Value::Real(2000.0))
        );
    }

    #[test]
    fn test_fase_9e_error_message_in_fascia_macos() {
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        // 1. Prima di qualunque errore la fascia mostra il formato e la pila come sempre
        assert_eq!(controller.error_message(), None);
        assert!(controller.error_label().isHidden());
        assert!(!controller.stack_label().isHidden());
        assert_eq!(controller.fascia_text(), "STACK: 0");

        // Fase 9e3: il font dell'etichetta dell'errore usa il corpo FONT_SIZE_ERROR_NOTICE (17 pt)
        // e il suo rettangolo è alto almeno ERROR_NOTICE_BOX_HEIGHT (24 pt)
        let err_font = controller
            .error_label()
            .font()
            .expect("font di error_label presente");
        assert_eq!(
            err_font.pointSize(),
            FONT_SIZE_ERROR_NOTICE as f64,
            "L'etichetta dell'errore deve usare FONT_SIZE_ERROR_NOTICE (17 pt)"
        );
        assert!(
            controller.error_label().frame().size.height >= ERROR_NOTICE_BOX_HEIGHT as f64,
            "L'altezza del rettangolo dell'errore deve essere >= ERROR_NOTICE_BOX_HEIGHT"
        );

        // 2. "5", "Enter", "0", "÷" -> divisione per zero, pila intatta
        controller.handle_action("5");
        controller.handle_action("Enter");
        controller.handle_action("0");
        controller.handle_action("÷");

        assert_eq!(
            controller.error_message().as_deref(),
            Some("divisione per zero")
        );
        assert!(!controller.error_label().isHidden());
        assert!(controller.stack_label().isHidden());
        assert!(controller.format_indicator_label().isHidden());
        assert!(controller.memory_label().isHidden());
        assert_eq!(controller.fascia_text(), "divisione per zero");
        assert_eq!(
            controller.ivars().engine.borrow().stack(),
            &[Value::Real(5.0), Value::Real(0.0)],
            "La pila deve rimanere intatta con i due operandi (transazionale) dopo l'errore"
        );

        // 3. Dopo, "7" -> il messaggio è sparito e il 7 è entrato (il display lo mostra)
        controller.handle_action("7");
        assert_eq!(controller.error_message(), None);
        assert!(controller.error_label().isHidden());
        assert!(!controller.stack_label().isHidden());
        assert_eq!(controller.current_display_text(), "7");
        assert_eq!(controller.fascia_text(), "STACK: 2");

        // 4. Un secondo errore sostituisce il messaggio: "2 5 nCr" -> "errore di dominio"
        controller.handle_action("Clear");
        assert_eq!(controller.error_message(), None);
        assert!(controller.error_label().isHidden());
        assert_eq!(controller.fascia_text(), "STACK: 0");

        controller.handle_action("2");
        controller.handle_action("Enter");
        controller.handle_action("5");
        controller.handle_action("nCr");

        assert_eq!(
            controller.error_message().as_deref(),
            Some("errore di dominio")
        );
        assert!(!controller.error_label().isHidden());
        assert!(controller.stack_label().isHidden());
        assert_eq!(controller.fascia_text(), "errore di dominio");

        // 5. Un tasto successivo rimuove l'errore
        controller.handle_action("9");
        assert_eq!(controller.error_message(), None);
        assert!(controller.error_label().isHidden());
        assert!(!controller.stack_label().isHidden());
        assert_eq!(controller.current_display_text(), "9");
    }

    #[test]
    fn test_fase_9e2_finalizzazione_errore_in_fascia_macos() {
        use rpn_core::RpnError;

        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
        let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
        let display_x = create_display_row(NSRect::ZERO, &font, mtm);
        let display_y = create_display_row(NSRect::ZERO, &font, mtm);
        let display_z = create_display_row(NSRect::ZERO, &font, mtm);
        let display_t = create_display_row(NSRect::ZERO, &font, mtm);

        let controller = RpnController::new(
            [display_x, display_y, display_z, display_t],
            ViewMode::Standard,
            AngleMode::Deg,
            Base::Dec,
            AppearanceMode::System,
            DisplayStyle::default(),
            mtm,
        );

        let expected_err = RpnError::BadNumber {
            token: "1e400".to_string(),
        }
        .to_string();

        // 1. Digita 1, EE, 4, 0, 0 e poi π: la fascia mostra il messaggio d'errore di RpnError
        controller.handle_action("1");
        controller.handle_action("EE");
        controller.handle_action("4");
        controller.handle_action("0");
        controller.handle_action("0");
        assert_eq!(controller.current_display_text(), "1e400");
        assert_eq!(controller.error_message(), None);

        controller.handle_action("π");

        assert_eq!(
            controller.error_message().as_deref(),
            Some(expected_err.as_str())
        );
        assert!(!controller.error_label().isHidden());
        assert!(controller.stack_label().isHidden());
        assert_eq!(controller.fascia_text(), expected_err);
        assert!(
            controller.ivars().engine.borrow().stack().is_empty(),
            "La pila non deve cambiare dopo l'errore di finalizzazione"
        );

        // 2. Il tasto dopo cancella il messaggio
        controller.handle_action("7");
        assert_eq!(controller.error_message(), None);
        assert!(controller.error_label().isHidden());
        assert!(!controller.stack_label().isHidden());
        assert_eq!(controller.current_display_text(), "7");
        assert_eq!(controller.fascia_text(), "STACK: 0");

        // 3. Caso in cui la finalizzazione riesce: 1 EE 2 poi π
        controller.handle_action("Clear");
        assert_eq!(controller.error_message(), None);
        assert!(controller.ivars().engine.borrow().stack().is_empty());

        controller.handle_action("1");
        controller.handle_action("EE");
        controller.handle_action("2");
        controller.handle_action("π");

        assert_eq!(controller.error_message(), None);
        assert!(controller.error_label().isHidden());
        assert!(!controller.stack_label().isHidden());
        let stack = controller.ivars().engine.borrow().stack().to_vec();
        assert_eq!(stack.len(), 2);
        assert_eq!(stack[0], Value::Real(100.0));
        assert_eq!(stack[1], Value::Real(std::f64::consts::PI));
        assert_eq!(controller.fascia_text(), "STACK: 2");

        // 4. Verifica anche conversione dopo 1 EE 400
        controller.handle_action("Clear");
        controller.handle_action("1");
        controller.handle_action("EE");
        controller.handle_action("4");
        controller.handle_action("0");
        controller.handle_action("0");
        controller.apply_conversion(0);
        assert_eq!(
            controller.error_message().as_deref(),
            Some(expected_err.as_str())
        );
        assert!(controller.ivars().engine.borrow().stack().is_empty());

        // 5. Un tasto cancella l'errore
        controller.handle_action("8");
        assert_eq!(controller.error_message(), None);
    }

    // =========================================================================
    // Test Fase 10c — Ridimensionamento e scala UI macOS
    // =========================================================================

    /// Fase 10c (correzione): la larghezza base e' quella della finestra dalla tavola (528), non
    /// 512: il margine destro di 16 pt deve sopravvivere al ridimensionamento.
    #[test]
    fn test_fase_10c_base_width_dalla_tavola_e_margine_destro() {
        assert_eq!(BASE_CONTENT_WIDTH, WINDOW_WIDTH_STANDARD);
        assert_eq!(BASE_CONTENT_WIDTH, 528.0);
        // A 1x con il contenuto di 528x660 la scala e' esattamente 1.0
        assert_eq!(scale_for_content_size(528.0, 660.0), Scale::ONE);
        // A 1.5x la finestra e' 792x990: scala 1.5, e l'ultimo tasto (x=512) finisce a 768 -> 24 pt di margine
        assert_eq!(scale_for_content_size(792.0, 990.0), Scale::new(1.5));
        assert_eq!(Scale::new(1.5).apply(512.0), 768.0);
        assert_eq!(
            scale_for_content_size(528.0, 660.0).apply(BASE_CONTENT_WIDTH),
            528.0
        );
    }

    /// Fase 10c: calcolo della scala da larghezza e altezza del contenuto della finestra.
    ///
    /// L'aspetto dell'interfaccia è bloccato sulle proporzioni base 528:660:
    /// `s = min(content_w / 528, content_h / 660)` con clamping tra 0.6 e 2.5.
    #[test]
    fn test_fase_10c_scala_per_dimensione_contenuto_e_aspetto_bloccato() {
        // 1. Dimensioni base 528x660 producono esattamente scala 1.0
        let s_1x = scale_for_content_size(528.0, 660.0);
        assert_eq!(s_1x, Scale::ONE);
        assert_eq!(s_1x.factor(), 1.0);

        // 2. Proporzioni 1.5x (792x990) producono scala 1.5
        let s_1_5x = scale_for_content_size(792.0, 990.0);
        assert_eq!(s_1_5x, Scale::new(1.5));
        assert_eq!(s_1_5x.factor(), 1.5);

        // 3. Aspetto rotto (792x1200): la scala è vincolata dalla larghezza (min tra 1.5 e 1.818...)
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

    /// Fase 10c: a s = 1.0 (Scale::ONE), i frame e le y del display coincidono al 100%
    /// con la tavola 1x canonica e i font corrispondono alle costanti base.
    #[test]
    fn test_fase_10c_scala_1_identita_con_tavola_1x() {
        for &mode in &[
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            // 1. I frame di tutti i pulsanti della vista a scala 1.0 coincidono con spec.x, y, width, height
            let specs = buttons_for_view(mode);
            for spec in &specs {
                let frame = frame_per(spec, Scale::ONE);
                assert_eq!(frame.x, spec.x, "spec {} x a s=1.0", spec.title);
                assert_eq!(frame.y, spec.y, "spec {} y a s=1.0", spec.title);
                assert_eq!(frame.width, spec.width, "spec {} width a s=1.0", spec.title);
                assert_eq!(
                    frame.height, spec.height,
                    "spec {} height a s=1.0",
                    spec.title
                );
                assert_eq!(
                    scaled_font_size(spec.font_size, Scale::ONE),
                    spec.font_size,
                    "spec {} font_size a s=1.0",
                    spec.title
                );
            }

            // 2. Le 4 righe del display coincidono con le coordinate 1x
            let expected_width = if mode == ViewMode::Standard {
                DISPLAY_WIDTH_STANDARD
            } else {
                DISPLAY_WIDTH_SCIENTIFIC
            };
            let expected_rows = mode.display_rows();
            for (row, &expected_y) in expected_rows.iter().enumerate().take(4) {
                let row_frame = display_row_frame(mode, row, Scale::ONE);
                assert_eq!(row_frame.x, 16.0);
                assert_eq!(row_frame.y, expected_y);
                assert_eq!(row_frame.width, expected_width);
                assert_eq!(row_frame.height, 31.0);

                let label_frame = display_label_frame(mode, row, Scale::ONE);
                assert_eq!(label_frame.x, 20.0);
                assert_eq!(label_frame.y, expected_y);
                assert_eq!(label_frame.width, 32.0);
                assert_eq!(label_frame.height, 31.0);
            }

            // 3. Fascia in alto del display: stack, memoria, formato, errore
            let fascia_y = expected_rows[3] + 31.0 + 4.0;
            let stack_frame = stack_label_frame(mode, Scale::ONE);
            assert_eq!(stack_frame.x, 16.0);
            assert_eq!(stack_frame.y, fascia_y);
            assert_eq!(stack_frame.width, expected_width - 20.0);
            assert_eq!(stack_frame.height, 18.0);

            let mem_frame = memory_label_frame(mode, Scale::ONE);
            assert_eq!(mem_frame.x, 16.0);
            assert_eq!(mem_frame.y, fascia_y);
            assert_eq!(mem_frame.width, expected_width);
            assert_eq!(mem_frame.height, 18.0);

            let fmt_frame = format_label_frame(mode, Scale::ONE);
            assert_eq!(fmt_frame.x, 16.0);
            assert_eq!(fmt_frame.y, fascia_y);
            assert_eq!(fmt_frame.width, expected_width - 100.0);
            assert_eq!(fmt_frame.height, 18.0);

            let err_frame = error_label_frame(mode, Scale::ONE);
            assert_eq!(err_frame.x, 16.0);
            assert_eq!(err_frame.y, fascia_y);
            assert_eq!(err_frame.width, expected_width);
            assert_eq!(err_frame.height, ERROR_NOTICE_BOX_HEIGHT as f64);

            // 4. I 3 separatori orizzontali del display
            let base_y = mode.display_base_y();
            for sep_idx in 0..3 {
                let sep_frame = separator_frame(mode, sep_idx, Scale::ONE);
                assert_eq!(sep_frame.x, 16.0);
                assert_eq!(sep_frame.y, base_y + (sep_idx + 1) as f64 * 31.0);
                assert_eq!(sep_frame.width, expected_width);
                assert_eq!(sep_frame.height, 1.0);
            }

            // 5. Font di sistema: i valori a scala 1.0 corrispondono esattamente alle costanti
            assert_eq!(
                scaled_font_size(FONT_SIZE_DISPLAY_MAIN as f64, Scale::ONE),
                22.0
            );
            assert_eq!(
                scaled_font_size(FONT_SIZE_DISPLAY_PREFIX as f64, Scale::ONE),
                13.0
            );
            assert_eq!(
                scaled_font_size(FONT_SIZE_STACK_LABEL as f64, Scale::ONE),
                11.0
            );
            assert_eq!(
                scaled_font_size(FONT_SIZE_FORMAT_INDICATOR as f64, Scale::ONE),
                11.0
            );
            assert_eq!(
                scaled_font_size(FONT_SIZE_ERROR_NOTICE as f64, Scale::ONE),
                17.0
            );
            assert_eq!(
                scaled_font_size(FONT_SIZE_DUAL_PRIMARY as f64, Scale::ONE),
                21.0
            );
            assert_eq!(
                scaled_font_size(FONT_SIZE_DUAL_SECONDARY as f64, Scale::ONE),
                14.0
            );
        }
    }

    /// Fase 10c: a s = 1.5 e s = 0.75 i frame dei tasti sono scalati come da tavola,
    /// nessuna coppia di pulsanti si sovrappone, il display resta dentro i confini della
    /// finestra scalata e i font sono rigorosamente proporzionati.
    #[test]
    fn test_fase_10c_scala_1_5_e_0_75_frame_proporzioni_e_non_sovrapposizione() {
        let scale_cases = [Scale::new(1.5), Scale::new(0.75)];

        for scale in scale_cases {
            let s = scale.factor();

            for &mode in &[
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let win_w = scale.apply(mode.window_width());
                let win_h = scale.apply(mode.window_height());
                let display_base_y = scale.apply(mode.display_base_y());

                // 1. Verifica display e separatori scalati
                for row in 0..4 {
                    let row_frame = display_row_frame(mode, row, scale);
                    assert!(row_frame.x >= 0.0);
                    assert!(row_frame.x + row_frame.width <= win_w);
                    assert!(row_frame.y + row_frame.height <= win_h);
                    assert!((row_frame.height - scale.apply(31.0)).abs() < 1e-9);

                    let label_frame = display_label_frame(mode, row, scale);
                    assert!(label_frame.x >= row_frame.x);
                    assert!(label_frame.x + label_frame.width <= row_frame.x + row_frame.width);
                }

                let stack_frame = stack_label_frame(mode, scale);
                assert!(stack_frame.x >= 0.0);
                assert!(stack_frame.x + stack_frame.width <= win_w);
                assert!(stack_frame.y + stack_frame.height <= win_h);

                let err_frame = error_label_frame(mode, scale);
                assert!(err_frame.x >= 0.0);
                assert!(err_frame.x + err_frame.width <= win_w);
                assert!(err_frame.y + err_frame.height <= win_h);

                // 2. Verifica proporzionalità font
                assert!((scaled_font_size(22.0, scale) - 22.0 * s).abs() < 1e-9);
                assert!((scaled_font_size(13.0, scale) - 13.0 * s).abs() < 1e-9);
                assert!((scaled_font_size(11.0, scale) - 11.0 * s).abs() < 1e-9);
                assert!((scaled_font_size(17.0, scale) - 17.0 * s).abs() < 1e-9);
                assert!((scaled_font_size(21.0, scale) - 21.0 * s).abs() < 1e-9);
                assert!((scaled_font_size(14.0, scale) - 14.0 * s).abs() < 1e-9);

                // 3. Frame dei pulsanti: calcolo scalato esatto e contenimento sotto il display
                let specs = buttons_for_view(mode);
                let frames: Vec<Rect> = specs.iter().map(|spec| frame_per(spec, scale)).collect();

                for (idx, frame) in frames.iter().enumerate() {
                    let spec = &specs[idx];
                    assert_eq!(frame.x, scale.apply(spec.x));
                    assert_eq!(frame.y, scale.apply(spec.y));
                    assert_eq!(frame.width, scale.apply(spec.width));
                    assert_eq!(frame.height, scale.apply(spec.height));

                    // Il tasto sta dentro la finestra scalata e sotto la base del display
                    assert!(frame.x >= 0.0, "tasto {} s={s} x negativo", spec.title);
                    assert!(
                        frame.x + frame.width <= win_w + 1e-9,
                        "tasto {} s={s} sborda a destra (x+w={}, win_w={})",
                        spec.title,
                        frame.x + frame.width,
                        win_w
                    );
                    assert!(
                        frame.y + frame.height <= display_base_y + 1e-9,
                        "tasto {} s={s} invade il display (y+h={}, base_y={})",
                        spec.title,
                        frame.y + frame.height,
                        display_base_y
                    );
                }

                // 4. Invariante di non sovrapposizione: nessun paio di tasti diversi si interseca
                for i in 0..frames.len() {
                    for j in (i + 1)..frames.len() {
                        let r1 = frames[i];
                        let r2 = frames[j];
                        let separate = r1.x + r1.width <= r2.x + 1e-9
                            || r2.x + r2.width <= r1.x + 1e-9
                            || r1.y + r1.height <= r2.y + 1e-9
                            || r2.y + r2.height <= r1.y + 1e-9;
                        assert!(
                            separate,
                            "in vista {:?} a scala {s} i tasti '{}' e '{}' si sovrappongono! r1={:?}, r2={:?}",
                            mode, specs[i].title, specs[j].title, r1, r2
                        );
                    }
                }
            }
        }
    }

    /// Fase 10c: il controller applica il layout geometrico scalato,
    /// aggiornando i frame e i font di display e widget per le scale richieste.
    #[test]
    fn test_fase_10c_controller_layout_scalato_e_aggiornamento_widget() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedDigitSystemFontOfSize_weight(22.0, weight);
            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            assert_eq!(controller.scale(), Scale::ONE);

            // A scala 1.5, applica il layout e verifica che i frame del display siano scalati
            let scale_1_5 = Scale::new(1.5);
            *controller.ivars().scale.borrow_mut() = scale_1_5;
            controller.apply_layout(ViewMode::Standard, scale_1_5);
            assert_eq!(controller.scale(), scale_1_5);

            let frame_x = controller.ivars().display_x.frame();
            let expected_x = display_row_frame(ViewMode::Standard, 0, scale_1_5);
            assert_eq!(frame_x.origin.x, expected_x.x);
            assert_eq!(frame_x.origin.y, expected_x.y);
            assert_eq!(frame_x.size.width, expected_x.width);
            assert_eq!(frame_x.size.height, expected_x.height);

            // A scala 0.75, applica il layout e verifica che i frame siano scalati
            let scale_0_75 = Scale::new(0.75);
            *controller.ivars().scale.borrow_mut() = scale_0_75;
            controller.apply_layout(ViewMode::Standard, scale_0_75);
            assert_eq!(controller.scale(), scale_0_75);

            let frame_t = controller.ivars().display_t.frame();
            let expected_t = display_row_frame(ViewMode::Standard, 3, scale_0_75);
            assert_eq!(frame_t.origin.x, expected_t.x);
            assert_eq!(frame_t.origin.y, expected_t.y);
            assert_eq!(frame_t.size.width, expected_t.width);
            assert_eq!(frame_t.size.height, expected_t.height);
        });
    }

    #[test]
    fn test_fase_10e_macos_boot_reads_scale_preference() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);

            // 1. Senza preferenza esplicita, la scala iniziale ripiega su 1.0
            assert_eq!(load_pref_scale(), 1.0);

            // 2. Salvataggio della preferenza di scala a 1.5
            save_pref_scale(1.5);
            assert_eq!(load_pref_scale(), 1.5);

            // 3. Al boot, il controller nasce con la scala letta dalle preferenze (1.5 e non 1.0)
            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            assert_eq!(
                controller.scale(),
                Scale::new(1.5),
                "Al boot il controller deve ripartire dalla scala 1.5 delle preferenze"
            );

            // 4. Verifica che le dimensioni della finestra non restino a 1x (528x660) ma siano scalate a 1.5x (792x990)
            let (target_w, target_h) = window_size_for_view(ViewMode::Standard, controller.scale());
            assert_eq!(target_w, 1.5 * ViewMode::Standard.window_width());
            assert_eq!(target_h, 1.5 * ViewMode::Standard.window_height());
            assert!(target_w > ViewMode::Standard.window_width());
            assert!(target_h > ViewMode::Standard.window_height());
        });
    }

    #[test]
    fn test_fase_10e_macos_broken_and_out_of_bounds_preference() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);

            // 1. Stringa corrotta in NSUserDefaults -> fallback a 1.0
            let defaults = prefs_store();
            let key = NSString::from_str(PREF_KEY_SCALE);
            let corrupt_val = NSString::from_str("alien_corrupt_float_value");
            unsafe { defaults.setObject_forKey(Some(&corrupt_val), &key) };

            assert_eq!(
                load_pref_scale(),
                1.0,
                "Una preferenza corrotta deve ripiegare su 1.0"
            );

            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);
            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            assert_eq!(controller.scale(), Scale::ONE);

            // 2. Valore fuori dai limiti: sotto 0.6 viene clampato a Scale::MIN (0.6)
            save_pref_scale(0.1);
            assert_eq!(load_pref_scale(), Scale::MIN);

            // 3. Valore sopra 2.5 viene clampato a Scale::MAX (2.5)
            save_pref_scale(4.8);
            assert_eq!(load_pref_scale(), Scale::MAX);
        });
    }

    #[test]
    fn test_fase_10e_macos_save_on_end_live_resize() {
        with_prefs(|| {
            let mtm = unsafe { MainThreadMarker::new_unchecked() };
            let weight = unsafe { objc2_app_kit::NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(22.0, weight);

            let display_x = create_display_row(NSRect::ZERO, &font, mtm);
            let display_y = create_display_row(NSRect::ZERO, &font, mtm);
            let display_z = create_display_row(NSRect::ZERO, &font, mtm);
            let display_t = create_display_row(NSRect::ZERO, &font, mtm);

            let controller = RpnController::new(
                [display_x, display_y, display_z, display_t],
                ViewMode::Standard,
                AngleMode::Deg,
                Base::Dec,
                AppearanceMode::System,
                DisplayStyle::default(),
                mtm,
            );
            assert_eq!(load_pref_scale(), 1.0);

            // Simula fine trascinamento resize a scala 1.75
            controller.set_scale(Scale::new(1.75));
            assert_eq!(controller.scale(), Scale::new(1.75));

            controller.handle_window_end_live_resize();
            assert_eq!(
                load_pref_scale(),
                1.75,
                "A fine live resize la nuova scala 1.75 deve essere stata salvata"
            );
        });
    }
}
