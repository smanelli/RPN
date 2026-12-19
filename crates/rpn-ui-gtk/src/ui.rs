//! Costruzione dell'interfaccia grafica GTK4 / libadwaita e gestione degli eventi.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use rpn_core::{
    AngleMode, Base, Command, DisplayFormat, DisplayStyle, Engine, NumberMode, Op, Value,
};

use rpn_layout::scale::Scale;

#[allow(unused_imports)]
pub use crate::placement::{
    BASE_CONTENT_HEIGHT, BASE_CONTENT_WIDTH, scale_for_content_size,
    scale_for_content_size_and_mode,
};
use crate::prefs::{
    AppearanceMode, load_preferences, save_pref_angle_mode, save_pref_appearance,
    save_pref_display_style, save_pref_programmer_base, save_pref_view_mode,
};
use crate::spec::{
    ANGLE_BUTTON_WIDTH, BASE_BUTTON_HEIGHT, BASE_BUTTON_WIDTH, BIT_BUTTON_HEIGHT, BIT_BUTTON_WIDTH,
    BORDER_WIDTH_BUTTON, ButtonSpec, CAPSULE_WIDTH, CAPSULES, COLOR_BLACK, COLOR_WHITE,
    CORNER_RADIUS_ANGLE, CORNER_RADIUS_BASE, CORNER_RADIUS_BIT, CORNER_RADIUS_CAPSULE,
    CORNER_RADIUS_DISPLAY_ROW_X, CORNER_RADIUS_MENU, CORNER_RADIUS_SECOND, CORNER_RADIUS_STANDARD,
    CORNER_RADIUS_TOGGLE, DARK_BUTTON_ACTIVE, DARK_BUTTON_BG, DARK_BUTTON_HOVER,
    DARK_DISPLAY_PREFIX, DARK_DISPLAY_SEPARATOR, DARK_ERROR_TEXT, DARK_MENU_BUTTON_BG,
    DARK_WINDOW_BG, DISPLAY_MARGIN_BOTTOM, DISPLAY_MARGIN_HORIZONTAL, DISPLAY_MARGIN_TOP,
    DISPLAY_PREFIX_MIN_WIDTH, DISPLAY_ROW_MIN_HEIGHT, DISPLAY_ROW_PREFIXES, DUAL_LABEL_TOP_ACTIVE,
    DUAL_LABEL_TOP_DARK_REST, DUAL_LABEL_TOP_LIGHT_REST, ERROR_NOTICE_BOX_HEIGHT, FONT_SIZE_BIT,
    FONT_SIZE_CAPSULE, FONT_SIZE_DISPLAY_MAIN, FONT_SIZE_DISPLAY_PREFIX, FONT_SIZE_DUAL_PRIMARY,
    FONT_SIZE_DUAL_SECONDARY, FONT_SIZE_ERROR_NOTICE, FONT_SIZE_FORMAT_INDICATOR,
    FONT_SIZE_STACK_LABEL, FONT_WEIGHT_BOLD, FONT_WEIGHT_MEDIUM, FONT_WEIGHT_REGULAR,
    FONT_WEIGHT_SEMIBOLD, KEY_PRESS_FLASH_MS, LIGHT_BUTTON_ACTIVE, LIGHT_BUTTON_BG_GTK,
    LIGHT_BUTTON_BORDER, LIGHT_BUTTON_HOVER, LIGHT_DISPLAY_PREFIX, LIGHT_DISPLAY_SEPARATOR,
    LIGHT_ERROR_TEXT, LIGHT_MENU_BUTTON_BG, LIGHT_WINDOW_BG, ORANGE_OPERATOR_ACTIVE,
    ORANGE_OPERATOR_BG, ORANGE_OPERATOR_HOVER, PendingOutcome, PendingState, SCI_SLOTS,
    SECOND_BUTTON_ACTIVE_BORDER, SECOND_BUTTON_ACTIVE_TEXT, SECOND_BUTTON_DARK_ACTIVE_BG,
    SECOND_BUTTON_LIGHT_ACTIVE_BG, SECOND_BUTTON_REST_BG, SECOND_BUTTON_REST_HOVER,
    SEPARATOR_THICKNESS, ViewMode, action_to_op, angle_button_spec_for_mode, base_button_specs,
    bit_op_button_specs, capsule_button_specs, compute_display_rows, hex_button_specs,
    key_to_action, keypad_button_specs, memory_button_specs_for_mode, next_angle_mode,
    option_key_to_action, scientific_action_for_slot, second_button_spec_for_mode,
    toggle_button_spec,
};

/// Costruisce il foglio di stile CSS dell'applicazione dai token condivisi di `rpn_layout::design` e dalla scala indicata.
pub fn build_css_data(scale: Scale) -> String {
    format!(
        r#"/* Stile base contenitore */
window, .background {{
    background-color: {dark_win_bg};
    color: {white};
}}

.main-container {{
    background-color: {dark_win_bg};
    padding: 0;
}}

headerbar {{
    background-color: {dark_win_bg};
    color: {white};
    border: none;
    box-shadow: none;
}}

headerbar .title {{
    color: {white};
    font-weight: {weight_bold};
}}

.display-box {{
    margin-left: {disp_m_x:.0}px;
    margin-right: {disp_m_x:.0}px;
    margin-top: {disp_m_top:.0}px;
    margin-bottom: {disp_m_bottom:.0}px;
}}

.display-label-prefix {{
    font-family: monospace;
    font-size: {font_disp_pfx:.0}px;
    font-weight: {weight_reg};
    color: {dark_disp_pfx};
    min-width: {disp_pfx_min_w:.0}px;
    padding-left: 2px;
}}

.display-label-prefix.prefix-x {{
    color: {white};
    font-weight: {weight_bold};
}}

.display-label {{
    font-family: monospace;
    font-size: {font_disp_main:.0}px;
    font-weight: {weight_reg};
    color: {dark_disp_pfx};
    padding-right: 4px;
    min-height: {disp_row_min_h:.0}px;
}}

.display-label.display-label-x {{
    color: {white};
    font-weight: {weight_bold};
}}

.display-row-x {{
    border-radius: {radius_disp_x:.0}px;
}}

.stack-label {{
    font-size: {font_stack:.0}px;
    font-weight: {weight_med};
    color: {dark_disp_pfx};
}}

.memory-label {{
    font-size: {font_stack:.0}px;
    font-weight: {weight_med};
    color: {dark_disp_pfx};
}}

.format-indicator-label {{
    font-size: {font_format:.0}px;
    font-weight: {weight_semi};
    color: {dark_disp_pfx};
    margin-right: 8px;
}}

.error-label {{
    font-size: {font_error:.0}px;
    font-weight: {weight_med};
    min-height: {box_error:.0}px;
}}

.display-separator {{
    min-height: {sep_thick:.0}px;
    background-color: {dark_sep};
}}

button.calc-btn.menu-btn {{
    border-radius: {radius_menu:.0}px;
    background-color: {dark_menu_bg};
    color: {white};
    min-height: 24px;
    min-width: 36px;
    padding: 0 4px;
}}

button.calc-btn.menu-btn:hover {{
    background-color: {dark_btn_bg};
}}

/* Pulsanti base */
button.calc-btn,
button.calc-btn.sci-btn {{
    border-radius: {radius_std:.0}px;
    border: none;
    background-image: none;
    background-color: {dark_btn_bg};
    color: {white};
    font-weight: {weight_reg};
    box-shadow: none;
    padding: 0;
}}

button.calc-btn:hover,
button.calc-btn.sci-btn:hover {{
    background-color: {dark_btn_hov};
}}

button.calc-btn:active,
button.calc-btn.sci-btn:active {{
    background-color: {dark_btn_act};
}}

button.calc-btn label,
button.calc-btn.sci-btn label {{
    color: {white};
}}

/* Commutatore della vista corrente (40x28, 11px font) */
button.calc-btn.toggle-btn {{
    background-color: {dark_btn_bg};
    color: {white};
    border-radius: {radius_tog:.0}px;
    min-width: {toggle_w:.0}px;
    min-height: {toggle_h:.0}px;
}}

/* Tasto 2º: a riposo giallo (#ffcc00), testo scuro; attivo bezel scuro e testo giallo */
button.calc-btn.second-btn {{
    background-color: {sec_rest_bg};
    color: {dark_win_bg};
    border-radius: {radius_sec:.0}px;
    font-weight: {weight_bold};
    min-width: {sec_w:.0}px;
    min-height: {sec_h:.0}px;
}}

button.calc-btn.second-btn label {{
    color: {dark_win_bg};
    font-weight: {weight_bold};
}}

button.calc-btn.second-btn:hover {{
    background-color: {sec_rest_hov};
}}

button.calc-btn.second-btn.second-btn-active {{
    background-color: {sec_dark_act_bg};
    border: 1px solid {sec_act_border};
    color: {sec_act_text};
}}

button.calc-btn.second-btn.second-btn-active label {{
    color: {sec_act_text};
}}

/* Capsule ({capsule_w:.0}x28, 12px font). La misura viene dalla tavola (9m2g). */
button.calc-btn.capsule-btn {{
    background-color: {dark_btn_bg};
    color: {white};
    border-radius: {radius_cap:.0}px;
    min-width: {capsule_w:.0}px;
    min-height: {cap_h:.0}px;
    padding: 0;
}}

button.calc-btn.capsule-btn label {{
    color: {white};
    font-size: {font_cap:.0}px;
}}

/* Tasti scientifici (due etichette stabili, corpi derivati dalla tavola) */
button.calc-btn.sci-btn {{
    min-width: {sci_min_w:.0}px;
    border-radius: {radius_std:.0}px;
    padding: 0;
}}

button.calc-btn.sci-btn label.dual-primary,
button.calc-btn label.dual-primary {{
    font-size: {font_dual_primary:.0}px;
    padding: 0;
    margin: 0;
}}

button.calc-btn.sci-btn label.dual-secondary,
button.calc-btn label.dual-secondary {{
    font-size: {font_dual_secondary:.0}px;
    padding: 0;
    margin: 0;
}}

/* Commutatore angolare Deg/Rad/Grad ({angle_w:.0}x28). La misura viene dalla tavola (9m2g):
   GRAD misura 33,60 pt, il tasto era 64 perche' un test lo dimensionava sul tooltip. */
button.calc-btn.angle-btn {{
    background-color: {dark_btn_bg};
    color: {white};
    border-radius: {radius_ang:.0}px;
    min-width: {angle_w:.0}px;
    min-height: {ang_h:.0}px;
}}

button.calc-btn.angle-btn.angle-muted label {{
    color: {dark_disp_pfx};
}}

/* Tasti basi numeriche ({base_w:.0}x{base_h:.0}, 13px font). Le misure vengono dalla tavola: un
   minimo scritto qui vince sul set_size_request e copre il tasto di memoria accanto (9m2b). */
button.calc-btn.base-btn {{
    background-color: {dark_btn_bg};
    color: {white};
    border-radius: {radius_base:.0}px;
    min-width: {base_w:.0}px;
    min-height: {base_h:.0}px;
}}

/* Pulsanti parola a 64 bit ({bit_w:.0}x{bit_h:.0}, 9px font), misure dalla tavola (9m2b) */
button.calc-btn.bit-btn {{
    background-color: {dark_btn_bg};
    color: {white};
    border-radius: {radius_bit:.0}px;
    min-width: {bit_w:.0}px;
    min-height: {bit_h:.0}px;
    padding: 0;
    margin: 0;
}}

button.calc-btn.bit-btn label {{
    font-size: {font_bit:.0}px;
    padding: 0;
    margin: 0;
}}

/* Pulsanti operazioni bit (76x42, 14px font) */
button.calc-btn.bit-op-btn {{
    min-width: {bit_op_min_w:.0}px;
    min-height: {bit_op_min_h:.0}px;
    border-radius: {radius_std:.0}px;
}}

/* Tasti esadecimali A-F (76x76, 24px font) */
button.calc-btn.hex-btn {{
    min-width: {hex_min_w:.0}px;
    min-height: {hex_min_h:.0}px;
    border-radius: {radius_std:.0}px;
}}

/* ===== TEMA CHIARO (Applicato quando la finestra ha classe theme-light) ===== */
window.theme-light, .theme-light .main-container, .theme-light.background {{
    background-color: {light_win_bg};
    color: {black};
}}

.theme-light headerbar {{
    background-color: {light_win_bg};
    color: {black};
}}

.theme-light headerbar .title {{
    color: {black};
}}

.theme-light .display-label-prefix {{
    color: {light_disp_pfx};
}}

.theme-light .display-label-prefix.prefix-x {{
    color: {black};
}}

.theme-light .display-label {{
    color: {light_disp_pfx};
}}

.theme-light .display-label.display-label-x {{
    color: {black};
}}

.theme-light .stack-label {{
    color: {light_disp_pfx};
}}

.theme-light .memory-label {{
    color: {light_disp_pfx};
}}

.theme-light .format-indicator-label {{
    color: {light_disp_pfx};
}}

.theme-light .display-separator {{
    background-color: {light_sep};
}}

.theme-light button.calc-btn.menu-btn {{
    background-color: {light_menu_bg};
    color: {black};
}}

.theme-light button.calc-btn.menu-btn:hover {{
    background-color: {light_sep};
}}

.theme-light button.calc-btn,
.theme-light button.calc-btn.sci-btn {{
    background-color: {light_btn_bg};
    color: {black};
    border: {btn_border_w:.0}px solid {light_btn_border};
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
}}

.theme-light button.calc-btn:hover,
.theme-light button.calc-btn.sci-btn:hover {{
    background-color: {light_btn_hov};
}}

.theme-light button.calc-btn:active,
.theme-light button.calc-btn.sci-btn:active {{
    background-color: {light_btn_act};
}}

.theme-light button.calc-btn label,
.theme-light button.calc-btn.sci-btn label {{
    color: {black};
}}

.theme-light button.calc-btn.toggle-btn {{
    background-color: {light_btn_bg};
    color: {black};
    border: {btn_border_w:.0}px solid {light_btn_border};
}}

.theme-light button.calc-btn.toggle-btn label {{
    color: {black};
}}

.theme-light button.calc-btn.angle-btn {{
    background-color: {light_btn_bg};
    color: {black};
    border: {btn_border_w:.0}px solid {light_btn_border};
}}

.theme-light button.calc-btn.angle-btn label {{
    color: {black};
}}

.theme-light button.calc-btn.angle-btn.angle-muted label {{
    color: {light_disp_pfx};
}}

.theme-light button.calc-btn.capsule-btn {{
    background-color: {light_btn_bg};
    color: {black};
    border: {btn_border_w:.0}px solid {light_btn_border};
}}

.theme-light button.calc-btn.capsule-btn label {{
    color: {black};
}}

.theme-light button.calc-btn.base-btn {{
    background-color: {light_btn_bg};
    color: {black};
    border: {btn_border_w:.0}px solid {light_btn_border};
}}

.theme-light button.calc-btn.base-btn label {{
    color: {black};
}}

.theme-light button.calc-btn.bit-btn {{
    background-color: {light_btn_bg};
    color: {black};
    border: {btn_border_w:.0}px solid {light_btn_border};
}}

.theme-light button.calc-btn.bit-btn label {{
    color: {black};
}}

.theme-light button.calc-btn.second-btn {{
    background-color: {sec_rest_bg};
    color: {dark_win_bg};
    border: none;
}}

.theme-light button.calc-btn.second-btn label {{
    color: {dark_win_bg};
}}

.theme-light button.calc-btn.second-btn.second-btn-active {{
    background-color: {sec_light_act_bg};
    border: 1px solid {sec_act_border};
    color: {sec_act_text};
}}

.theme-light button.calc-btn.second-btn.second-btn-active label {{
    color: {sec_act_text};
}}

/* Pulsanti arancioni: identici in entrambi i temi */
button.calc-btn.orange-btn, .theme-light button.calc-btn.orange-btn {{
    background-color: {orange_bg};
    color: {white};
    border: none;
}}

button.calc-btn.orange-btn:hover, .theme-light button.calc-btn.orange-btn:hover {{
    background-color: {orange_hov};
}}

button.calc-btn.orange-btn:active, .theme-light button.calc-btn.orange-btn:active {{
    background-color: {orange_act};
}}

button.calc-btn.orange-btn label, .theme-light button.calc-btn.orange-btn label {{
    color: {white};
}}

/* Lampo di pressione: dopo il rilascio il tasto resta sul colore «premuto» del ruolo
   per KEY_PRESS_FLASH_MS, come sulla macOS dove il bordo nativo non lo disegna piu'. */
button.calc-btn.key-flash {{
    background-color: {dark_btn_act};
}}

.theme-light button.calc-btn.key-flash {{
    background-color: {light_btn_act};
}}

button.calc-btn.orange-btn.key-flash,
.theme-light button.calc-btn.orange-btn.key-flash {{
    background-color: {orange_act};
}}

/* Dimensioni del testo dei pulsanti */
button.calc-btn.font-24 label {{
    font-size: {font_24:.0}px;
}}

button.calc-btn.font-21 label {{
    font-size: {font_21:.0}px;
}}

button.calc-btn.font-20 label {{
    font-size: {font_20:.0}px;
}}

button.calc-btn.font-18 label {{
    font-size: {font_18:.0}px;
}}

button.calc-btn.font-16 label {{
    font-size: {font_16:.0}px;
}}

button.calc-btn.font-14 label {{
    font-size: {font_14:.0}px;
}}

button.calc-btn.font-13 label {{
    font-size: {font_13:.0}px;
}}

button.calc-btn.font-12 label {{
    font-size: {font_12:.0}px;
}}

button.calc-btn.font-11 label {{
    font-size: {font_11:.0}px;
}}

button.calc-btn.font-9 label {{
    font-size: {font_9:.0}px;
}}
"#,
        dark_win_bg = DARK_WINDOW_BG.as_hex(),
        light_win_bg = LIGHT_WINDOW_BG.as_hex(),
        white = COLOR_WHITE.as_hex(),
        black = COLOR_BLACK.as_hex(),
        dark_disp_pfx = DARK_DISPLAY_PREFIX.as_hex(),
        light_disp_pfx = LIGHT_DISPLAY_PREFIX.as_hex(),
        dark_sep = DARK_DISPLAY_SEPARATOR.as_hex(),
        light_sep = LIGHT_DISPLAY_SEPARATOR.as_hex(),
        dark_menu_bg = DARK_MENU_BUTTON_BG.as_hex(),
        light_menu_bg = LIGHT_MENU_BUTTON_BG.as_hex(),
        dark_btn_bg = DARK_BUTTON_BG.as_hex(),
        dark_btn_hov = DARK_BUTTON_HOVER.as_hex(),
        dark_btn_act = DARK_BUTTON_ACTIVE.as_hex(),
        light_btn_bg = LIGHT_BUTTON_BG_GTK.as_hex(),
        light_btn_hov = LIGHT_BUTTON_HOVER.as_hex(),
        light_btn_act = LIGHT_BUTTON_ACTIVE.as_hex(),
        light_btn_border = LIGHT_BUTTON_BORDER.as_hex(),
        sec_rest_bg = SECOND_BUTTON_REST_BG.as_hex(),
        sec_rest_hov = SECOND_BUTTON_REST_HOVER.as_hex(),
        sec_dark_act_bg = SECOND_BUTTON_DARK_ACTIVE_BG.as_hex(),
        sec_light_act_bg = SECOND_BUTTON_LIGHT_ACTIVE_BG.as_hex(),
        sec_act_border = SECOND_BUTTON_ACTIVE_BORDER.as_hex(),
        sec_act_text = SECOND_BUTTON_ACTIVE_TEXT.as_hex(),
        orange_bg = ORANGE_OPERATOR_BG.as_hex(),
        orange_hov = ORANGE_OPERATOR_HOVER.as_hex(),
        orange_act = ORANGE_OPERATOR_ACTIVE.as_hex(),
        disp_m_x = scale.apply(DISPLAY_MARGIN_HORIZONTAL as f64),
        disp_m_top = scale.apply(DISPLAY_MARGIN_TOP as f64),
        disp_m_bottom = scale.apply(DISPLAY_MARGIN_BOTTOM as f64),
        font_disp_pfx = scale.apply(FONT_SIZE_DISPLAY_PREFIX as f64),
        disp_pfx_min_w = scale.apply(DISPLAY_PREFIX_MIN_WIDTH as f64),
        disp_row_min_h = scale.apply(DISPLAY_ROW_MIN_HEIGHT as f64),
        font_disp_main = scale.apply(FONT_SIZE_DISPLAY_MAIN as f64),
        font_stack = scale.apply(FONT_SIZE_STACK_LABEL as f64),
        font_format = scale.apply(FONT_SIZE_FORMAT_INDICATOR as f64),
        font_error = scale.apply(FONT_SIZE_ERROR_NOTICE as f64),
        box_error = scale.apply(ERROR_NOTICE_BOX_HEIGHT as f64),
        font_cap = scale.apply(FONT_SIZE_CAPSULE as f64),
        font_bit = scale.apply(FONT_SIZE_BIT as f64),
        font_dual_primary = scale.apply(FONT_SIZE_DUAL_PRIMARY as f64),
        font_dual_secondary = scale.apply(FONT_SIZE_DUAL_SECONDARY as f64),
        radius_disp_x = scale.apply(CORNER_RADIUS_DISPLAY_ROW_X as f64),
        radius_menu = scale.apply(CORNER_RADIUS_MENU as f64),
        radius_std = scale.apply(CORNER_RADIUS_STANDARD as f64),
        radius_base = scale.apply(CORNER_RADIUS_BASE as f64),
        radius_cap = scale.apply(CORNER_RADIUS_CAPSULE as f64),
        radius_tog = scale.apply(CORNER_RADIUS_TOGGLE as f64),
        radius_ang = scale.apply(CORNER_RADIUS_ANGLE as f64),
        radius_sec = scale.apply(CORNER_RADIUS_SECOND as f64),
        radius_bit = scale.apply(CORNER_RADIUS_BIT as f64),
        base_w = scale.apply(BASE_BUTTON_WIDTH),
        base_h = scale.apply(BASE_BUTTON_HEIGHT),
        capsule_w = scale.apply(CAPSULE_WIDTH),
        cap_h = scale.apply(28.0),
        angle_w = scale.apply(ANGLE_BUTTON_WIDTH),
        ang_h = scale.apply(28.0),
        toggle_w = scale.apply(40.0),
        toggle_h = scale.apply(28.0),
        sec_w = scale.apply(40.0),
        sec_h = scale.apply(28.0),
        bit_w = scale.apply(BIT_BUTTON_WIDTH),
        bit_h = scale.apply(BIT_BUTTON_HEIGHT),
        sci_min_w = scale.apply(76.0),
        bit_op_min_w = scale.apply(76.0),
        bit_op_min_h = scale.apply(42.0),
        hex_min_w = scale.apply(76.0),
        hex_min_h = scale.apply(76.0),
        btn_border_w = scale.apply(BORDER_WIDTH_BUTTON as f64),
        sep_thick = scale.apply(SEPARATOR_THICKNESS as f64).max(1.0),
        font_24 = scale.apply(24.0),
        font_21 = scale.apply(21.0),
        font_20 = scale.apply(20.0),
        font_18 = scale.apply(18.0),
        font_16 = scale.apply(16.0),
        font_14 = scale.apply(14.0),
        font_13 = scale.apply(13.0),
        font_12 = scale.apply(12.0),
        font_11 = scale.apply(11.0),
        font_9 = scale.apply(9.0),
        weight_reg = FONT_WEIGHT_REGULAR,
        weight_med = FONT_WEIGHT_MEDIUM,
        weight_semi = FONT_WEIGHT_SEMIBOLD,
        weight_bold = FONT_WEIGHT_BOLD,
    )
}

/// Foglio di stile CSS dell'applicazione costruito dai token condivisi di `rpn_layout::design` a scala 1x.
pub static CSS_DATA: LazyLock<String> = LazyLock::new(|| build_css_data(Scale::ONE));

/// Imposta o aggiorna la visualizzazione a due righe su un pulsante con Pango markup.
pub fn update_dual_label(btn: &gtk4::Button, top_text: &str, bot_text: &str, is_second: bool) {
    let is_dark = libadwaita::StyleManager::default().is_dark();
    update_dual_label_styled(btn, top_text, bot_text, is_second, is_dark);
}

/// Imposta o aggiorna la visualizzazione a due righe su un pulsante specificando esplicitamente se il tema è scuro.
pub fn update_dual_label_styled(
    btn: &gtk4::Button,
    top_text: &str,
    bot_text: &str,
    is_second: bool,
    is_dark: bool,
) {
    update_dual_label_scaled(btn, top_text, bot_text, is_second, is_dark, Scale::ONE);
}

/// Genera il markup Pango per le due righe di testo di un tasto a doppia etichetta (Fase 0.9.2).
///
/// La dimensione del testo NON e' inclusa nel markup: il `size` di Pango e' in punti tipografici (1/72")
/// e a 96 dpi rendeva 21 pt come 28 px, mentre la tavola e la CSS sono in pixel (su macOS GTK lavorava
/// a 72 dpi e tornava per caso). La misura in px la imposta esclusivamente la CSS (classi `dual-primary`
/// e `dual-secondary`, gia' scalate da `build_css_data`).
#[must_use]
pub fn dual_label_markup(
    top_text: &str,
    bot_text: &str,
    is_second: bool,
    is_dark: bool,
) -> (String, String) {
    let top_color = if is_second {
        DUAL_LABEL_TOP_ACTIVE.as_hex()
    } else if is_dark {
        DUAL_LABEL_TOP_DARK_REST.as_hex()
    } else {
        DUAL_LABEL_TOP_LIGHT_REST.as_hex()
    };

    let bot_color = if is_second {
        if is_dark {
            DARK_DISPLAY_PREFIX.as_hex()
        } else {
            LIGHT_DISPLAY_PREFIX.as_hex()
        }
    } else if is_dark {
        COLOR_WHITE.as_hex()
    } else {
        COLOR_BLACK.as_hex()
    };

    let top_weight = if is_second { "weight=\"bold\"" } else { "" };
    let top_markup = format!("<span color=\"{top_color}\" {top_weight}>{top_text}</span>");
    let bot_markup = format!("<span color=\"{bot_color}\">{bot_text}</span>");
    (top_markup, bot_markup)
}

/// Imposta o aggiorna la visualizzazione a due righe su un pulsante specificando tema e scala (Fase 10d).
pub fn update_dual_label_scaled(
    btn: &gtk4::Button,
    top_text: &str,
    bot_text: &str,
    is_second: bool,
    is_dark: bool,
    _scale: Scale,
) {
    let (top_markup, bot_markup) = dual_label_markup(top_text, bot_text, is_second, is_dark);

    if let Some(child) = btn.child()
        && let Ok(vbox) = child.downcast::<gtk4::Box>()
        && let Some(first) = vbox.first_child()
        && let Ok(top_lbl) = first.downcast::<gtk4::Label>()
        && let Some(second) = top_lbl.next_sibling()
        && let Ok(bot_lbl) = second.downcast::<gtk4::Label>()
    {
        top_lbl.set_markup(&top_markup);
        bot_lbl.set_markup(&bot_markup);
        return;
    }

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    vbox.set_valign(gtk4::Align::Center);
    vbox.set_halign(gtk4::Align::Center);
    vbox.set_margin_top(0);
    vbox.set_margin_bottom(0);
    vbox.set_spacing(0);

    let top_lbl = gtk4::Label::new(None);
    top_lbl.add_css_class("dual-secondary");
    top_lbl.set_use_markup(true);
    top_lbl.set_justify(gtk4::Justification::Center);
    top_lbl.set_margin_top(0);
    top_lbl.set_margin_bottom(0);
    top_lbl.set_markup(&top_markup);

    let bot_lbl = gtk4::Label::new(None);
    bot_lbl.add_css_class("dual-primary");
    bot_lbl.set_use_markup(true);
    bot_lbl.set_justify(gtk4::Justification::Center);
    bot_lbl.set_margin_top(0);
    bot_lbl.set_margin_bottom(0);
    bot_lbl.set_markup(&bot_markup);

    vbox.append(&top_lbl);
    vbox.append(&bot_lbl);
    btn.set_child(Some(&vbox));
}

#[allow(dead_code)]
pub struct UiWidgets {
    pub display_t: gtk4::Label,
    pub display_z: gtk4::Label,
    pub display_y: gtk4::Label,
    pub display_x: gtk4::Label,
    pub display_label_t: gtk4::Label,
    pub display_label_z: gtk4::Label,
    pub display_label_y: gtk4::Label,
    pub display_label_x: gtk4::Label,
    pub stack_label: gtk4::Label,
    pub format_indicator_label: gtk4::Label,
    pub memory_label: gtk4::Label,
    pub error_label: gtk4::Label,
    pub top_spacer: gtk4::Box,
    pub top_box: gtk4::Box,
    pub menu_button: gtk4::MenuButton,
    pub format_action: gio::SimpleAction,
    pub decimals_action: gio::SimpleAction,
    pub denominator_action: gio::SimpleAction,
    pub appearance_action: gio::SimpleAction,
    pub conversion_action: gio::SimpleAction,
    pub constant_action: gio::SimpleAction,
    pub angle_button: gtk4::Button,
    pub toggle_button: gtk4::Button,
    pub second_button: gtk4::Button,
    pub capsule_area: gtk4::Box,
    pub capsule_box: gtk4::Box,
    pub scientific_buttons: Vec<gtk4::Button>,
    pub col5_buttons: Vec<gtk4::Button>,
    pub bivalent_keypad_buttons: [gtk4::Button; 3],
    pub programmer_base_buttons: Vec<gtk4::Button>,
    pub programmer_bit_buttons: Vec<gtk4::Button>,
    pub scientific_grid: gtk4::Grid,
    pub programmer_box: gtk4::Box,
    pub programmer_mid_box: gtk4::Box,
    pub root_fixed: gtk4::Fixed,
    pub stage_scroller: gtk4::ScrolledWindow,
    pub display_box: gtk4::Box,
    pub capsule_buttons: Vec<gtk4::Button>,
    pub memory_buttons: Vec<gtk4::Button>,
    pub keypad_buttons: Vec<gtk4::Button>,
    pub programmer_bit_op_buttons: Vec<gtk4::Button>,
    pub programmer_hex_buttons: Vec<gtk4::Button>,
    pub key_controller: gtk4::EventControllerKey,
}

pub struct AppState {
    pub engine: RefCell<Engine>,
    pub buffer: RefCell<String>,
    pub pending: RefCell<PendingState>,
    pub view_mode: RefCell<ViewMode>,
    pub scale: RefCell<Scale>,
    pub last_css_scale: RefCell<Scale>,
    pub appearance_mode: RefCell<AppearanceMode>,
    pub second_function: RefCell<bool>,
    pub error_message: RefCell<Option<String>>,
    pub widgets: UiWidgets,
    pub window: gtk4::ApplicationWindow,
    pub css_provider: gtk4::CssProvider,
    /// I tasti della tavola con l'azione che eseguono: serve a far lampeggiare il tasto
    /// giusto quando l'azione arriva da una scorciatoia di tastiera.
    pub key_buttons: RefCell<Vec<(String, gtk4::Button)>>,
    pub resize_save_timer: RefCell<Option<glib::SourceId>>,
    /// Timer della correzione d'aspetto a trascinamento fermo (Fase 0.9.3).
    pub settle_timer: RefCell<Option<glib::SourceId>>,
    /// Ultima dimensione del contenuto in proporzione con la vista (riferimento per Fase 0.9.3).
    pub settled_content: Cell<(i32, i32)>,
    /// Dimensione del contenuto richiesta per riportare la finestra in proporzione (0,0 = nessuna).
    pub pending_content: Cell<(i32, i32)>,
    /// Dimensione che la finestra aveva prima della correzione: gli eventi ancora in volo con
    /// questa dimensione sono vecchi e vanno ignorati.
    pub stale_content: Cell<(i32, i32)>,
    /// Ultima dimensione del contenuto osservata (per la correzione a trascinamento fermo).
    pub last_content_event: Cell<(i32, i32)>,
    /// Cornice della finestra GTK (ombre CSD + barra del titolo) fra surface e contenuto:
    /// misurata alla prima allocazione (Fase 0.9.2).
    pub window_chrome: Cell<(i32, i32)>,
    /// Vero quando `window_chrome` e' stata misurata.
    pub window_chrome_known: Cell<bool>,
    /// Ultimi valori passati a `set_default_size` (servono a calibrare la cornice).
    pub last_default_request: Cell<(i32, i32)>,
    /// Vero quando un idle di lettura della misura del contenuto e' gia' in coda.
    pub resize_idle_pending: Cell<bool>,
}

#[derive(Clone)]
pub struct AppController(pub Rc<AppState>);

/// Calcola il valore a 64 bit da visualizzare nella barra dei bit della vista programmatore.
///
/// Legge prioritariamente il buffer di digitazione interpretato nella base corrente;
/// se il buffer è vuoto ricade sul valore intero in cima alla pila.
#[must_use]
pub fn bit_value_for_display(engine: &Engine, buffer: &str) -> Option<u64> {
    engine
        .programmer_bit_value()
        .or_else(|| rpn_core::int_value_for_bits(buffer, engine.base(), engine.top().as_ref()))
}

/// Esegue il riversamento del numero attualmente digitato nel buffer verso la cima dello stack.
/// Restituisce l'eventuale errore di finalizzazione (es. esponente fuori portata).
#[must_use]
pub fn push_number_buf(engine: &mut Engine, buffer: &mut String) -> Option<String> {
    let err = engine.finalize_entry().err().map(|e| e.to_string());
    *buffer = engine.entry_display().unwrap_or_default();
    err
}

/// Verifica se un'azione proviene da una voce di menu e quindi non deve consumare l'armamento
/// one-shot del tasto 2º (fase 9z3).
///
/// Le sole voci di menu che passano dall'imbuto dei tasti sono le conversioni gradi/ore del menu
/// *Formato* (`→HMS`, `→H`) e l'*Annulla*: **Angolo, Aspetto, Formato, Conversioni e Costanti hanno
/// metodi propri** e non arrivano qui, quindi non serve escluderli. Il tasto `2º` e' escluso a parte,
/// e il cambio di vista disarma per conto suo.
#[must_use]
pub fn is_menu_action(action: &str) -> bool {
    matches!(
        action,
        "→HMS" | "->HMS" | "hms" | "HMS" | "→H" | "->H" | "undo" | "Annulla"
    )
}

/// Gestione logica dell'input su engine, buffer e pending state, senza dipendere dai widget GTK.
#[allow(dead_code)]
pub fn handle_action_core(
    engine: &mut Engine,
    buffer: &mut String,
    pending: &mut PendingState,
    is_second: &mut bool,
    action: &str,
) {
    let mut ignored_err = None;
    handle_action_core_with_err(engine, buffer, pending, is_second, &mut ignored_err, action);
}

/// Versione estesa di `handle_action_core` che traccia l'eventuale messaggio d'errore (Fase 9e).
pub fn handle_action_core_with_err(
    engine: &mut Engine,
    buffer: &mut String,
    pending: &mut PendingState,
    is_second: &mut bool,
    error_message: &mut Option<String>,
    action: &str,
) {
    let mut action_error = None;

    if action == "2º" {
        *is_second = !*is_second;
        *buffer = engine.entry_display().unwrap_or_default();
        *error_message = None;
        return;
    }

    // 1. Se siamo in attesa (STO, STO+op o RCL), gestisci l'esito della macchina a stati
    if let Some((outcome, next_state)) = pending.handle_key(action) {
        *pending = next_state;
        match outcome {
            PendingOutcome::Execute(cmd) => {
                if let Err(err) = engine.apply_command(cmd) {
                    action_error = Some(err.to_string());
                }
            }
            PendingOutcome::CancelAndClear => {
                engine.clear();
            }
            PendingOutcome::CancelAndIgnore | PendingOutcome::Continue => {}
        }
        *error_message = action_error;
        *buffer = engine.entry_display().unwrap_or_default();
        if !is_menu_action(action) {
            *is_second = false;
        }
        return;
    }

    // 2. Azioni standard a riposo
    match action {
        "1" => {
            if *is_second {
                if let Err(err) = engine.apply(Op::Pi) {
                    action_error = Some(err.to_string());
                }
            } else {
                engine.entry_digit('1');
            }
        }
        "2" => {
            if *is_second {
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
            if *is_second {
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
            }
        }
        "M\u{2212}" | "M-" => {
            if let Err(err) = engine.apply_command(rpn_core::Command::StoreOp {
                op: Op::Sub,
                register: 0,
            }) {
                action_error = Some(err.to_string());
            }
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

    *error_message = action_error;
    *buffer = engine.entry_display().unwrap_or_default();

    if !is_menu_action(action) {
        *is_second = false;
    }
}

/// Calcola il testo della fascia: se c'è un errore mostra solo quello, altrimenti indicatore formato e contatore pila.
#[must_use]
pub fn compute_fascia_text(engine: &Engine, error_message: Option<&str>) -> String {
    if let Some(err) = error_message {
        err.to_string()
    } else {
        let count = engine.stack().len();
        let stack_str = format!("STACK: {count}");
        if let Some(indicator) = engine.display_style().indicator_label() {
            format!("{indicator}  {stack_str}")
        } else {
            stack_str
        }
    }
}

impl AppController {
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        initial_view: ViewMode,
        initial_angle: AngleMode,
        initial_style: DisplayStyle,
        initial_appearance: AppearanceMode,
        initial_registers: [Value; 10],
        widgets: UiWidgets,
        window: gtk4::ApplicationWindow,
        css_provider: gtk4::CssProvider,
    ) -> Self {
        let mut engine = Engine::new();
        engine.restore_registers(initial_registers);
        engine.set_angle_mode(initial_angle);
        engine.set_display_style(initial_style);

        let initial_scale = Scale::new(crate::prefs::load_pref_scale());

        Self(Rc::new(AppState {
            engine: RefCell::new(engine),
            buffer: RefCell::new(String::new()),
            pending: RefCell::new(PendingState::None),
            view_mode: RefCell::new(initial_view),
            scale: RefCell::new(initial_scale),
            last_css_scale: RefCell::new(initial_scale),
            appearance_mode: RefCell::new(initial_appearance),
            second_function: RefCell::new(false),
            error_message: RefCell::new(None),
            key_buttons: RefCell::new(Vec::new()),
            css_provider,
            widgets,
            window,
            resize_save_timer: RefCell::new(None),
            settle_timer: RefCell::new(None),
            settled_content: Cell::new((0, 0)),
            pending_content: Cell::new((0, 0)),
            stale_content: Cell::new((0, 0)),
            last_content_event: Cell::new((0, 0)),
            window_chrome: Cell::new((0, 0)),
            window_chrome_known: Cell::new(false),
            last_default_request: Cell::new((0, 0)),
            resize_idle_pending: Cell::new(false),
        }))
    }

    /// Restituisce la scala corrente della UI.
    #[allow(dead_code)]
    #[must_use]
    pub fn scale(&self) -> Scale {
        *self.0.scale.borrow()
    }

    /// Pianifica il salvataggio della scala nelle preferenze con un timer debounce di 400 ms.
    pub fn schedule_save_scale(&self) {
        if let Some(source_id) = self.0.resize_save_timer.borrow_mut().take() {
            source_id.remove();
        }
        let ctrl = self.clone();
        let source_id =
            glib::timeout_add_local_once(std::time::Duration::from_millis(400), move || {
                // Il timer e' scaduto: azzera l'identificatore, altrimenti il prossimo
                // schedule_save_scale chiamerebbe remove() su una sorgente gia' morta.
                *ctrl.0.resize_save_timer.borrow_mut() = None;
                let s = ctrl.scale().factor();
                crate::prefs::save_pref_scale(s);
            });
        *self.0.resize_save_timer.borrow_mut() = Some(source_id);
    }

    /// Salva immediatamente la scala nelle preferenze annullando eventuali timer pendenti.
    #[allow(dead_code)]
    pub fn save_scale_now(&self) {
        if let Some(source_id) = self.0.resize_save_timer.borrow_mut().take() {
            source_id.remove();
        }
        let s = self.scale().factor();
        crate::prefs::save_pref_scale(s);
    }

    /// Imposta il fattore di scala dell'interfaccia riapplicando layout e CSS se necessario (Fase 10d).
    /// Imposta la scala richiesta dall'esterno (preferenze, avvio, test) e riallinea lo stato
    /// del ridimensionamento con aspetto bloccato alla dimensione teorica della vista.
    pub fn set_scale(&self, new_scale: Scale) {
        self.cancel_settle_timer();
        self.0.pending_content.set((0, 0));
        self.0.stale_content.set((0, 0));
        if self.0.window_chrome_known.get() {
            let mode = *self.0.view_mode.borrow();
            let tw = new_scale.apply(mode.window_width()).round() as i32;
            let th = new_scale.apply(mode.window_height()).round() as i32;
            self.0.settled_content.set((tw, th));
            self.0.last_content_event.set((tw, th));
        }
        self.apply_scale(new_scale);
    }

    /// Applica la scala geometrica senza toccare lo stato del ridimensionamento.
    fn apply_scale(&self, new_scale: Scale) {
        let old_scale = *self.0.scale.borrow();
        if (new_scale.factor() - old_scale.factor()).abs() < 1e-6 {
            return;
        }
        *self.0.scale.borrow_mut() = new_scale;

        // Se la scala è cambiata di almeno 0.01 rispetto all'ultimo CSS applicato,
        // ricarica il CSS provider con i nuovi font scalati
        let last_css = *self.0.last_css_scale.borrow();
        if (new_scale.factor() - last_css.factor()).abs() >= 0.01 {
            *self.0.last_css_scale.borrow_mut() = new_scale;
            self.0
                .css_provider
                .load_from_data(&build_css_data(new_scale));
        }

        let mode = *self.0.view_mode.borrow();
        self.apply_layout(mode, new_scale);
    }

    /// Imposta la dimensione della finestra affinche' il *contenuto* (l'area della tavola) abbia
    /// la misura indicata, sommando la cornice GTK misurata (Fase 0.9.2).
    pub fn set_window_content_size(&self, content_w: i32, content_h: i32) {
        let (cw, ch) = self.0.window_chrome.get();
        let (win_w, win_h) =
            crate::placement::window_size_with_chrome(content_w, content_h, cw, ch);
        self.0.last_default_request.set((win_w, win_h));
        self.0.window.set_default_size(win_w, win_h);
    }

    /// Riceve la dimensione allocata del contenuto e ricalcola la scala geometrica (Fase 0.9.2).
    ///
    /// La misura e' quella del contenuto (sotto la barra del titolo), non della surface:
    /// la surface comprende ombre CSD e barra del titolo.
    pub fn handle_content_resize(&self, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if !self.0.window_chrome_known.get() {
            // Calibrazione della cornice (Fase 0.9.4): quanti pixel vanno aggiunti al contenuto
            // per l'argomento di `set_default_size`. Dipende dal backend: su X11 il default_size
            // e' la surface (barra del titolo + ombre CSD), su Wayland e' il widget GtkWindow
            // (solo barra del titolo: la surface comprende anche i margini d'ombra, in sway
            // misurati 122 px per lato, che non entrano nel default_size). Si misura quindi per
            // differenza fra l'ultimo default richiesto e la dimensione del contenuto che ne e'
            // risultata; niente formule legate al backend.
            let (dw, dh) = self.0.last_default_request.get();
            if dw <= 0 || dh <= 0 {
                return;
            }
            let cw = dw - w;
            let ch = dh - h;
            // Barra del titolo piu' ombre CSD stanno sotto i 100 px per lato: fuori da questo
            // intervallo la misura non e' affidabile (per esempio il Window Manager ha
            // ridimensionato la finestra prima della prima lettura) e si aspetta il giro dopo.
            if !(0..=64).contains(&cw) || !(0..=96).contains(&ch) {
                return;
            }
            self.0.window_chrome.set((cw, ch));
            self.0.window_chrome_known.set(true);
            let mode = *self.0.view_mode.borrow();
            let (min_win_w, min_win_h) =
                crate::placement::min_window_size_with_chrome(mode, cw, ch);
            self.0.window.set_size_request(min_win_w, min_win_h);
            let s = *self.0.scale.borrow();
            let tw = s.apply(mode.window_width()) as i32;
            let th = s.apply(mode.window_height()) as i32;
            if (tw, th) != (w, h) {
                self.0.stale_content.set((w, h));
                self.0.pending_content.set((tw, th));
                self.set_window_content_size(tw, th);
                return;
            }
        }
        let mode = *self.0.view_mode.borrow();

        // Eco della correzione d'aspetto richiesta: la finestra ha la dimensione target.
        let pending = self.0.pending_content.get();
        if pending != (0, 0) {
            if (w, h) == pending {
                self.0.pending_content.set((0, 0));
                self.0.stale_content.set((0, 0));
                self.0.settled_content.set((w, h));
                self.cancel_settle_timer();
                let avg = Scale::new(
                    (w as f64 / BASE_CONTENT_WIDTH + h as f64 / mode.window_height()) / 2.0,
                );
                if (avg.factor() - self.scale().factor()).abs() >= 0.0005 {
                    self.apply_scale(avg);
                    self.schedule_save_scale();
                }
                return;
            }
            if (w, h) == self.0.stale_content.get() {
                // Evento vecchio rimasto in coda prima della correzione: si ignora.
                return;
            }
            // Nuova azione mentre la correzione era in volo: si riparte dalla nuova misura.
            self.0.pending_content.set((0, 0));
            self.0.stale_content.set((0, 0));
        }
        if self.0.window.is_maximized() || self.0.window.is_fullscreen() {
            // Massimizzata o a schermo intero: nessun vincolo d'aspetto, si usa il lato piu'
            // stretto (la finestra non puo' essere riportata alla proporzione). La baseline
            // resta quella della finestra normale: al ripristino la scala torna coerente.
            self.cancel_settle_timer();
            let s = scale_for_content_size_and_mode(mode, w as f64, h as f64);
            if (s.factor() - self.scale().factor()).abs() >= 0.0005 {
                self.apply_scale(s);
                self.schedule_save_scale();
            }
            return;
        }
        if crate::placement::is_proportional(mode, w, h) {
            // Dimensione gia' nella proporzione della vista: e' la nuova baseline e riallinea
            // la scala (serve anche dopo il ripristino da massimizzata o un cambio di vista).
            self.cancel_settle_timer();
            self.0.settled_content.set((w, h));
            let avg =
                Scale::new((w as f64 / BASE_CONTENT_WIDTH + h as f64 / mode.window_height()) / 2.0);
            if (avg.factor() - self.scale().factor()).abs() >= 0.0005 {
                self.apply_scale(avg);
                self.schedule_save_scale();
            }
            return;
        }
        // Dimensione fuori proporzione (trascinamento in corso): la scala segue il lato che si
        // sta trascinando (lo stesso che guidera' la correzione), cosi' l'interfaccia segue il
        // mouse invece di restare ferma fino alla fine del trascinamento; l'altro lato viene
        // adeguato quando il trascinamento si ferma (timer) e puo' sporgere nel frattempo
        // (lo ScrolledWindow taglia). Fase 0.9.5.
        let s =
            crate::placement::aspect_target_from_baseline(mode, self.0.settled_content.get(), w, h)
                .scale;
        if (s.factor() - self.scale().factor()).abs() >= 0.0005 {
            self.apply_scale(s);
        }
        self.schedule_save_scale();
        self.0.last_content_event.set((w, h));
        self.arm_settle_timer();
    }

    /// Annulla il timer di correzione dell'aspetto (Fase 0.9.3).
    fn cancel_settle_timer(&self) {
        if let Some(source_id) = self.0.settle_timer.borrow_mut().take() {
            source_id.remove();
        }
    }

    /// Arma il timer che a trascinamento fermo riporta la finestra alla proporzione della
    /// vista (Fase 0.9.3, aspetto bloccato come su macOS).
    fn arm_settle_timer(&self) {
        if let Some(source_id) = self.0.settle_timer.borrow_mut().take() {
            source_id.remove();
        }
        let ctrl = self.clone();
        let source_id =
            glib::timeout_add_local_once(std::time::Duration::from_millis(180), move || {
                *ctrl.0.settle_timer.borrow_mut() = None;
                ctrl.apply_aspect_settle();
            });
        *self.0.settle_timer.borrow_mut() = Some(source_id);
    }

    /// A trascinamento fermo riconduce la finestra all'aspetto della vista: il lato che si e'
    /// allontanato di piu' dall'ultima dimensione proporzionale guida la scala e l'altro lato
    /// si adegua (Fase 0.9.3).
    fn apply_aspect_settle(&self) {
        let (w, h) = self.0.last_content_event.get();
        if w <= 0 || h <= 0 {
            return;
        }
        if self.0.window.is_maximized() || self.0.window.is_fullscreen() {
            return;
        }
        let mode = *self.0.view_mode.borrow();
        let res =
            crate::placement::aspect_target_from_baseline(mode, self.0.settled_content.get(), w, h);
        if !res.snap {
            self.0.settled_content.set((w, h));
            self.apply_scale(res.scale);
            self.schedule_save_scale();
            return;
        }
        // Non si applica la scala adesso: la dimensione e' solo richiesta. La scala (e il
        // salvataggio) arrivano con l'eco della dimensione target; se il Window Manager non
        // concede la dimensione, l'interfaccia resta su quella che sta davvero nella finestra.
        self.0.stale_content.set((w, h));
        self.0.pending_content.set((res.target_w, res.target_h));
        self.set_window_content_size(res.target_w, res.target_h);
    }

    /// Applica il passo di layout per la vista e la scala specificate (Fase 10d).
    pub fn apply_layout(&self, mode: ViewMode, scale: Scale) {
        // 1. Fascia display (y e altezze scalate da rpn_layout)
        let display_h = rpn_layout::display_height_for_view(mode, scale) as i32;
        let target_w = rpn_layout::window_width_for_view(mode, scale) as i32;
        self.0
            .widgets
            .display_box
            .set_size_request(target_w, display_h);
        self.0
            .widgets
            .root_fixed
            .move_(&self.0.widgets.display_box, 0.0, 0.0);

        // 2. Box errore in fascia (17 pt con altezza minima scalata)
        let error_box_h = scale.apply(ERROR_NOTICE_BOX_HEIGHT as f64) as i32;
        self.0.widgets.top_box.set_size_request(-1, error_box_h);
        self.0.widgets.error_label.set_size_request(-1, error_box_h);

        // 3. Riposizionamento tasti
        self.reposition_keys_scaled(mode, scale);

        // 4. Etichette doppie con Pango markup scalato
        let is_second = *self.0.second_function.borrow();
        self.update_second_function_appearance(is_second);

        self.update_display();
    }

    /// Restituisce la modalità dell'aspetto corrente.
    #[must_use]
    pub fn appearance_mode(&self) -> AppearanceMode {
        *self.0.appearance_mode.borrow()
    }

    /// Imposta la modalità dell'aspetto (Sistema, Chiaro, Scuro) applicandola a libadwaita e salvandola.
    pub fn set_appearance(&self, mode: AppearanceMode) {
        *self.0.appearance_mode.borrow_mut() = mode;
        let sm = libadwaita::StyleManager::default();
        match mode {
            AppearanceMode::System => sm.set_color_scheme(libadwaita::ColorScheme::Default),
            AppearanceMode::Light => sm.set_color_scheme(libadwaita::ColorScheme::ForceLight),
            AppearanceMode::Dark => sm.set_color_scheme(libadwaita::ColorScheme::ForceDark),
        }
        self.0
            .widgets
            .appearance_action
            .set_state(&mode.as_str().to_variant());
        save_pref_appearance(mode);
        self.sync_theme_css_classes(sm.is_dark());
    }

    /// Sincronizza le classi CSS della finestra (`theme-light` o `theme-dark`) e aggiorna le etichette bivalenti.
    pub fn sync_theme_css_classes(&self, is_dark: bool) {
        let win = &self.0.window;
        if is_dark {
            win.remove_css_class("theme-light");
            win.add_css_class("theme-dark");
        } else {
            win.remove_css_class("theme-dark");
            win.add_css_class("theme-light");
        }
        self.update_second_function_appearance(*self.0.second_function.borrow());
    }

    /// Restituisce le 4 etichette dei registri (T:, Z:, Y:, X:).
    #[allow(dead_code)]
    #[must_use]
    pub fn display_labels(&self) -> [&gtk4::Label; 4] {
        [
            &self.0.widgets.display_label_t,
            &self.0.widgets.display_label_z,
            &self.0.widgets.display_label_y,
            &self.0.widgets.display_label_x,
        ]
    }

    /// Restituisce il contatore dello stack (`STACK: n`).
    #[allow(dead_code)]
    #[must_use]
    pub fn stack_label(&self) -> &gtk4::Label {
        &self.0.widgets.stack_label
    }

    /// Restituisce l'indicatore del formato numerico (es. `FIX 2`).
    #[allow(dead_code)]
    #[must_use]
    pub fn format_indicator_label(&self) -> &gtk4::Label {
        &self.0.widgets.format_indicator_label
    }

    /// Restituisce l'indicatore di memoria (`M`).
    #[allow(dead_code)]
    #[must_use]
    pub fn memory_label(&self) -> &gtk4::Label {
        &self.0.widgets.memory_label
    }

    /// Restituisce lo stile di visualizzazione corrente del motore.
    #[allow(dead_code)]
    #[must_use]
    pub fn display_style(&self) -> DisplayStyle {
        self.0.engine.borrow().display_style()
    }

    /// Imposta lo stile di visualizzazione (formato e decimali) sincronizzando menu e preferenze.
    #[allow(dead_code)]
    pub fn set_display_style(&self, style: DisplayStyle) {
        {
            let mut engine = self.0.engine.borrow_mut();
            engine.set_display_style(style);
        }
        self.sync_menu_action_state(style);
        save_pref_display_style(style);
        self.update_display();
    }

    /// Imposta il formato di visualizzazione (Norm, Fix, Sci, Eng).
    #[allow(dead_code)]
    pub fn select_format(&self, format: DisplayFormat) {
        let current_style = self.display_style();
        let new_style = DisplayStyle {
            format,
            decimals: current_style.decimals,
            max_denominator: current_style.max_denominator,
        };
        self.set_display_style(new_style);
    }

    #[allow(dead_code)]
    pub fn select_format_norm(&self) {
        self.select_format(DisplayFormat::Norm);
    }

    #[allow(dead_code)]
    pub fn select_format_fix(&self) {
        self.select_format(DisplayFormat::Fix);
    }

    #[allow(dead_code)]
    pub fn select_format_sci(&self) {
        self.select_format(DisplayFormat::Sci);
    }

    #[allow(dead_code)]
    pub fn select_format_eng(&self) {
        self.select_format(DisplayFormat::Eng);
    }

    /// Imposta il numero di cifre decimali (0..=9).
    #[allow(dead_code)]
    pub fn select_decimals(&self, decimals: u8) {
        let current_style = self.display_style();
        let new_style = DisplayStyle {
            format: current_style.format,
            decimals: if decimals > 9 { 9 } else { decimals },
            max_denominator: current_style.max_denominator,
        };
        self.set_display_style(new_style);
    }

    pub fn select_denominator(&self, denominator: u16) {
        let current_style = self.display_style();
        let new_style = DisplayStyle {
            format: current_style.format,
            decimals: current_style.decimals,
            max_denominator: denominator,
        };
        self.set_display_style(new_style);
    }

    /// Restituisce l'etichetta del messaggio d'errore nella fascia.
    #[allow(dead_code)]
    #[must_use]
    pub fn error_label(&self) -> &gtk4::Label {
        &self.0.widgets.error_label
    }

    /// Restituisce l'eventuale messaggio d'errore corrente.
    #[allow(dead_code)]
    #[must_use]
    pub fn error_message(&self) -> Option<String> {
        self.0.error_message.borrow().clone()
    }

    /// Restituisce il testo visualizzato nella fascia.
    #[allow(dead_code)]
    #[must_use]
    pub fn fascia_text(&self) -> String {
        let err_opt = self.0.error_message.borrow();
        compute_fascia_text(&self.0.engine.borrow(), err_opt.as_deref())
    }

    pub fn sync_menu_action_state(&self, style: DisplayStyle) {
        let fmt_str = crate::prefs::display_format_as_str(style.format);
        self.0
            .widgets
            .format_action
            .set_state(&fmt_str.to_variant());
        self.0
            .widgets
            .decimals_action
            .set_state(&(style.decimals as i32).to_variant());
        self.0
            .widgets
            .denominator_action
            .set_state(&(style.max_denominator as i32).to_variant());
    }

    /// Aggiorna il testo delle 4 righe del display, contatore stack, indicatore formato e controlli bit/base.
    pub fn update_display(&self) {
        let engine = self.0.engine.borrow();
        let buffer = self.0.buffer.borrow();
        let pending = *self.0.pending.borrow();

        let (x, y, z, t) = compute_display_rows(&engine, &buffer, pending);

        self.0.widgets.display_x.set_text(&x);
        self.0.widgets.display_y.set_text(&y);
        self.0.widgets.display_z.set_text(&z);
        self.0.widgets.display_t.set_text(&t);

        let err_opt = self.0.error_message.borrow().clone();
        if let Some(ref err) = err_opt {
            let is_dark = libadwaita::StyleManager::default().is_dark();
            let err_col = if is_dark {
                DARK_ERROR_TEXT
            } else {
                LIGHT_ERROR_TEXT
            };
            self.0.widgets.error_label.set_markup(&format!(
                "<span color=\"{}\">{}</span>",
                err_col.as_hex(),
                glib::markup_escape_text(err)
            ));
            self.0.widgets.error_label.set_visible(true);
            self.0.widgets.top_spacer.set_visible(false);
            self.0.widgets.stack_label.set_visible(false);
            self.0.widgets.format_indicator_label.set_visible(false);
            self.0.widgets.memory_label.set_visible(false);
        } else {
            self.0.widgets.error_label.set_text("");
            self.0.widgets.error_label.set_visible(false);
            self.0.widgets.top_spacer.set_visible(true);

            // Contatore dello stack in alto a destra: STACK: n
            let count = engine.stack().len();
            self.0
                .widgets
                .stack_label
                .set_text(&format!("STACK: {count}"));
            self.0.widgets.stack_label.set_visible(true);

            // Indicatore nel display accanto a STACK: n, visibile solo quando il formato non è Norm
            let indicator = engine.display_style().indicator_label().unwrap_or_default();
            self.0.widgets.format_indicator_label.set_text(&indicator);
            self.0
                .widgets
                .format_indicator_label
                .set_visible(!indicator.is_empty());

            // Indicatore di memoria M accanto a STACK: n, visibile quando il registro 0 non è zero
            let has_m = engine.register(0).is_some_and(|v| !v.is_zero());
            self.0.widgets.memory_label.set_visible(has_m);
        }

        // Se in modalità programmatore, sincronizza i pulsanti base e i 64 bit
        let view_mode = *self.0.view_mode.borrow();
        if view_mode == ViewMode::Programmer {
            let active_base = engine.base();
            for btn in &self.0.widgets.programmer_base_buttons {
                let text = btn.label().unwrap_or_default();
                let is_active = match active_base {
                    Base::Hex => text == "HEX",
                    Base::Dec => text == "DEC",
                    Base::Oct => text == "OCT",
                    Base::Bin => text == "BIN",
                };
                if is_active {
                    btn.add_css_class("orange-btn");
                } else {
                    btn.remove_css_class("orange-btn");
                }
            }

            let int_val_opt = bit_value_for_display(&engine, &buffer);
            drop(engine);
            drop(buffer);
            for (idx, btn) in self.0.widgets.programmer_bit_buttons.iter().enumerate() {
                let bit_pos = 63 - idx;
                let is_one = if let Some(val) = int_val_opt {
                    ((val >> bit_pos) & 1) == 1
                } else {
                    false
                };
                btn.set_label(if is_one { "1" } else { "0" });
                if is_one {
                    btn.add_css_class("orange-btn");
                } else {
                    btn.remove_css_class("orange-btn");
                }
            }
        }
    }

    /// Applica la modalità della vista specificata riposizionando i widget, ridimensionando
    /// la finestra e aggiornando il motore.
    pub fn apply_view_mode(&self, new_mode: ViewMode) {
        *self.0.view_mode.borrow_mut() = new_mode;

        // Se attivo, disarma il tasto 2º al cambio di vista
        self.disarm_second_function();

        let is_sci = new_mode == ViewMode::Scientific;
        let is_prog = new_mode == ViewMode::Programmer;

        // 1. Commuta il motore
        {
            let mut engine = self.0.engine.borrow_mut();
            if is_prog {
                engine.set_number_mode(NumberMode::Integer);
                let prefs = load_preferences();
                engine.set_base(prefs.programmer_base);
            } else {
                engine.set_number_mode(NumberMode::Real);
                engine.set_base(Base::Dec);
            }
        }

        // 2. Dimensioni finestra e contenitore principale
        let scale = *self.0.scale.borrow();
        let target_w = scale.apply(new_mode.window_width()) as i32;
        let target_h = scale.apply(new_mode.window_height()) as i32;
        let min_w = (Scale::new(Scale::MIN).apply(new_mode.window_width())) as i32;
        let min_h = (Scale::new(Scale::MIN).apply(new_mode.window_height())) as i32;

        let (chrome_w, chrome_h) = self.0.window_chrome.get();
        // Cambio di vista: lo stato del ridimensionamento con aspetto bloccato riparte dalla
        // nuova dimensione proporzionale (l'altezza base cambia fra le viste). Alla costruzione
        // iniziale la cornice non e' ancora nota e la prima misura non e' affidabile: in quel
        // caso si lascia che la misura vera della cornice faccia da riferimento.
        self.cancel_settle_timer();
        if self.0.window_chrome_known.get() {
            // La dimensione della vista precedente e' "vecchia" e va scartata; l'eco della
            // nuova dimensione (uguale al target) diventa la baseline.
            self.0.stale_content.set(self.0.settled_content.get());
            self.0.pending_content.set((target_w, target_h));
            self.0.settled_content.set((target_w, target_h));
            self.0.last_content_event.set((target_w, target_h));
        } else {
            self.0.pending_content.set((0, 0));
            self.0.stale_content.set((0, 0));
        }
        self.set_window_content_size(target_w, target_h);
        let (min_win_w, min_win_h) =
            crate::placement::min_window_size_with_chrome(new_mode, chrome_w, chrome_h);
        self.0.window.set_size_request(min_win_w, min_win_h);
        self.0.widgets.root_fixed.set_size_request(min_w, min_h);

        // 3. Fascia display (y e altezze scalate da rpn_layout)
        let display_h = rpn_layout::display_height_for_view(new_mode, scale) as i32;
        self.0
            .widgets
            .display_box
            .set_size_request(target_w, display_h);
        self.0
            .widgets
            .root_fixed
            .move_(&self.0.widgets.display_box, 0.0, 0.0);

        let error_box_h = scale.apply(ERROR_NOTICE_BOX_HEIGHT as f64) as i32;
        self.0.widgets.top_box.set_size_request(-1, error_box_h);
        self.0.widgets.error_label.set_size_request(-1, error_box_h);

        // 4. Commutatore della vista corrente e unità angolare
        let toggle_spec = toggle_button_spec(new_mode);
        self.0.widgets.toggle_button.set_label(toggle_spec.title);
        self.0
            .widgets
            .toggle_button
            .set_tooltip_text(Some(toggle_spec.tooltip));

        let angle_mode = self.0.engine.borrow().angle_mode();
        let angle_spec = angle_button_spec_for_mode(new_mode, angle_mode);
        self.0.widgets.angle_button.set_label(angle_spec.title);
        self.0
            .widgets
            .angle_button
            .set_tooltip_text(Some(angle_spec.tooltip));
        if is_sci {
            self.0.widgets.angle_button.remove_css_class("angle-muted");
        } else {
            self.0.widgets.angle_button.add_css_class("angle-muted");
        }

        let sec_spec = second_button_spec_for_mode(new_mode);
        self.0
            .widgets
            .second_button
            .set_tooltip_text(Some(sec_spec.tooltip));

        // 5. Riposizionamento e visibilità di tutti i tasti
        self.reposition_keys_scaled(new_mode, scale);

        // 6. Etichette doppie scalate
        let is_second = *self.0.second_function.borrow();
        self.update_second_function_appearance(is_second);

        self.update_display();
    }

    /// Riposiziona e imposta la visibilità dei tasti ricavando le coordinate dalla tavola condivisa.
    #[allow(dead_code)]
    fn reposition_keys(&self, mode: ViewMode) {
        self.reposition_keys_scaled(mode, *self.0.scale.borrow());
    }

    /// Riposiziona e imposta la visibilità dei tasti scalando le coordinate con il fattore indicato (Fase 10d).
    fn reposition_keys_scaled(&self, mode: ViewMode, scale: Scale) {
        let key_rects = crate::placement::key_rects_for_view_scaled(mode, scale);
        let mut rect_iter = key_rects.iter();

        // 1. Toggle
        let (_, r_tog) = rect_iter.next().expect("rect toggle");
        self.0.widgets.toggle_button.set_visible(true);
        self.0
            .widgets
            .toggle_button
            .set_size_request(r_tog.width as i32, r_tog.height as i32);
        self.0
            .widgets
            .root_fixed
            .move_(&self.0.widgets.toggle_button, r_tog.x, r_tog.y);

        // 2. Angle
        let (_, r_ang) = rect_iter.next().expect("rect angle");
        self.0.widgets.angle_button.set_visible(true);
        self.0
            .widgets
            .angle_button
            .set_size_request(r_ang.width as i32, r_ang.height as i32);
        self.0
            .widgets
            .root_fixed
            .move_(&self.0.widgets.angle_button, r_ang.x, r_ang.y);

        // 3. Second
        let (_, r_sec) = rect_iter.next().expect("rect second");
        self.0.widgets.second_button.set_visible(true);
        self.0
            .widgets
            .second_button
            .set_size_request(r_sec.width as i32, r_sec.height as i32);
        self.0
            .widgets
            .root_fixed
            .move_(&self.0.widgets.second_button, r_sec.x, r_sec.y);

        // 4. Capsule (5)
        for cap_btn in &self.0.widgets.capsule_buttons {
            let (_, r) = rect_iter.next().expect("rect capsule");
            cap_btn.set_visible(true);
            cap_btn.set_size_request(r.width as i32, r.height as i32);
            self.0.widgets.root_fixed.move_(cap_btn, r.x, r.y);
        }

        // 4b. Memoria (4)
        for mem_btn in &self.0.widgets.memory_buttons {
            let (_, r) = rect_iter.next().expect("rect memory");
            mem_btn.set_visible(true);
            mem_btn.set_size_request(r.width as i32, r.height as i32);
            self.0.widgets.root_fixed.move_(mem_btn, r.x, r.y);
        }

        // 5. Keypad buttons
        // In Standard e Scientific: tutti i 25 tasti sono attivi.
        // In Programmer: solo i primi 20 tasti sono attivi; i 5 tasti col5_buttons sono nascosti.
        let kp_count = if mode == ViewMode::Programmer { 20 } else { 25 };
        for (i, btn) in self.0.widgets.keypad_buttons.iter().enumerate() {
            if i < kp_count {
                let (_, r) = rect_iter.next().expect("rect keypad");
                btn.set_visible(true);
                btn.set_size_request(r.width as i32, r.height as i32);
                self.0.widgets.root_fixed.move_(btn, r.x, r.y);
            } else {
                btn.set_visible(false);
            }
        }

        // 6. Scientific (12)
        let is_sci = mode == ViewMode::Scientific;
        for sci_btn in &self.0.widgets.scientific_buttons {
            if is_sci {
                let (_, r) = rect_iter.next().expect("rect sci");
                sci_btn.set_visible(true);
                sci_btn.set_size_request(r.width as i32, r.height as i32);
                self.0.widgets.root_fixed.move_(sci_btn, r.x, r.y);
            } else {
                sci_btn.set_visible(false);
            }
        }

        // 7. Programmer (bit_op: 9, hex: 6, base: 4, bit: 64)
        let is_prog = mode == ViewMode::Programmer;
        for btn in &self.0.widgets.programmer_bit_op_buttons {
            if is_prog {
                let (_, r) = rect_iter.next().expect("rect bit_op");
                btn.set_visible(true);
                btn.set_size_request(r.width as i32, r.height as i32);
                self.0.widgets.root_fixed.move_(btn, r.x, r.y);
            } else {
                btn.set_visible(false);
            }
        }
        for btn in &self.0.widgets.programmer_hex_buttons {
            if is_prog {
                let (_, r) = rect_iter.next().expect("rect hex");
                btn.set_visible(true);
                btn.set_size_request(r.width as i32, r.height as i32);
                self.0.widgets.root_fixed.move_(btn, r.x, r.y);
            } else {
                btn.set_visible(false);
            }
        }
        for btn in &self.0.widgets.programmer_base_buttons {
            if is_prog {
                let (_, r) = rect_iter.next().expect("rect base");
                btn.set_visible(true);
                btn.set_size_request(r.width as i32, r.height as i32);
                self.0.widgets.root_fixed.move_(btn, r.x, r.y);
            } else {
                btn.set_visible(false);
            }
        }
        for btn in &self.0.widgets.programmer_bit_buttons {
            if is_prog {
                let (_, r) = rect_iter.next().expect("rect bit");
                btn.set_visible(true);
                btn.set_size_request(r.width as i32, r.height as i32);
                self.0.widgets.root_fixed.move_(btn, r.x, r.y);
            } else {
                btn.set_visible(false);
            }
        }

        assert!(
            rect_iter.next().is_none(),
            "tutti i rect della vista devono essere stati consumati"
        );
    }

    /// Commuta ciclicamente tra le tre viste: Std -> Sci -> Prog -> Std.
    pub fn toggle_view(&self) {
        let current = *self.0.view_mode.borrow();
        let next = current.cycle();
        self.apply_view_mode(next);
        save_pref_view_mode(next);
    }

    /// Commuta l'unità angolare tra gradi (Deg), radianti (Rad) e gradi centesimali (Grad).
    pub fn toggle_angle_mode(&self) {
        let next = {
            let mut engine = self.0.engine.borrow_mut();
            let current = engine.angle_mode();
            let next = next_angle_mode(current);
            engine.set_angle_mode(next);
            next
        };
        save_pref_angle_mode(next);
        let view = *self.0.view_mode.borrow();
        let spec = angle_button_spec_for_mode(view, next);
        self.0.widgets.angle_button.set_label(spec.title);
        self.0
            .widgets
            .angle_button
            .set_tooltip_text(Some(spec.tooltip));
        self.update_display();
    }

    /// Commuta lo stato del modificatore 2º e scambia l'enfasi visiva delle due etichette.
    pub fn toggle_second_function(&self) {
        let new_state = !*self.0.second_function.borrow();
        *self.0.second_function.borrow_mut() = new_state;
        self.update_second_function_appearance(new_state);
    }

    /// Riporta il tasto 2º a riposo (one-shot: Fase 9z3) e aggiorna la resa grafica.
    pub fn disarm_second_function(&self) {
        if *self.0.second_function.borrow() {
            *self.0.second_function.borrow_mut() = false;
            self.update_second_function_appearance(false);
        }
    }

    /// Aggiorna l'aspetto visivo di 2º, dei 12 tasti scientifici e dei 3 tasti bivalenti del tastierino.
    pub fn update_second_function_appearance(&self, is_second: bool) {
        if is_second {
            self.0
                .widgets
                .second_button
                .add_css_class("second-btn-active");
        } else {
            self.0
                .widgets
                .second_button
                .remove_css_class("second-btn-active");
        }

        let is_dark = libadwaita::StyleManager::default().is_dark();
        let scale = *self.0.scale.borrow();

        // Aggiorna i 12 tasti scientifici stabili
        for (slot, btn) in self.0.widgets.scientific_buttons.iter().enumerate() {
            if slot < SCI_SLOTS.len() {
                let s = &SCI_SLOTS[slot];
                update_dual_label_scaled(
                    btn,
                    s.level2_title,
                    s.level1_title,
                    is_second,
                    is_dark,
                    scale,
                );
            }
        }

        // Aggiorna i 3 tasti bivalenti del tastierino (⌫/CLX, 1/π, 2/e)
        update_dual_label_scaled(
            &self.0.widgets.bivalent_keypad_buttons[0],
            "CLX",
            "⌫",
            is_second,
            is_dark,
            scale,
        );
        update_dual_label_scaled(
            &self.0.widgets.bivalent_keypad_buttons[1],
            "π",
            "1",
            is_second,
            is_dark,
            scale,
        );
        update_dual_label_scaled(
            &self.0.widgets.bivalent_keypad_buttons[2],
            "e",
            "2",
            is_second,
            is_dark,
            scale,
        );
    }

    /// Applica una conversione dal catalogo all'indice specificato.
    pub fn apply_conversion(&self, index: u16) {
        let mut pending = self.0.pending.borrow_mut();
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();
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
        *self.0.error_message.borrow_mut() = action_error;
        drop(engine);
        drop(buffer);
        drop(pending);
        self.update_display();
    }

    /// Applica una costante dal catalogo all'indice specificato.
    pub fn apply_constant(&self, index: u16) {
        let mut pending = self.0.pending.borrow_mut();
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();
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
        *self.0.error_message.borrow_mut() = action_error;
        drop(engine);
        drop(buffer);
        drop(pending);
        self.update_display();
    }

    /// Gestione del clic su uno dei 12 slot scientifici stabili.
    pub fn handle_sci_click(&self, slot: usize) {
        let is_second = *self.0.second_function.borrow();
        if let Some(action) = scientific_action_for_slot(slot, is_second) {
            self.handle_action(action);
        }
    }

    /// Gestione centralizzata dell'input (tasti a video e tastiera fisica).
    pub fn handle_action(&self, action: &str) {
        // Il lampo vale per tutte le sorgenti: clic del mouse, scorciatoia di tastiera, menu.
        self.flash_press_for_action(action);

        let mut is_second = *self.0.second_function.borrow();
        let was_second = is_second;
        let mut pending = self.0.pending.borrow_mut();
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();

        let regs_before = *engine.registers();
        match action {
            "2º" => {
                drop(pending);
                drop(engine);
                drop(buffer);
                *self.0.error_message.borrow_mut() = None;
                self.toggle_second_function();
                return;
            }
            "deg_rad_toggle" | "Deg" | "Rad" | "Grad" => {
                drop(pending);
                drop(engine);
                drop(buffer);
                *self.0.error_message.borrow_mut() = None;
                self.toggle_angle_mode();
                self.disarm_second_function();
                return;
            }
            "view_toggle" | "toggle_view" => {
                drop(pending);
                drop(engine);
                drop(buffer);
                *self.0.error_message.borrow_mut() = None;
                self.toggle_view();
                return;
            }
            "HEX" | "DEC" | "OCT" | "BIN" => {
                drop(pending);
                drop(engine);
                drop(buffer);
                *self.0.error_message.borrow_mut() = None;
                self.handle_base_action(action);
                return;
            }
            _ => {
                let mut error_msg = self.0.error_message.borrow_mut();
                handle_action_core_with_err(
                    &mut engine,
                    &mut buffer,
                    &mut pending,
                    &mut is_second,
                    &mut error_msg,
                    action,
                );
            }
        }

        let regs_after = *engine.registers();
        if regs_before != regs_after {
            crate::prefs::save_pref_registers(regs_after);
        }

        drop(pending);
        drop(engine);
        drop(buffer);
        self.update_display();

        if is_second != was_second {
            *self.0.second_function.borrow_mut() = is_second;
            self.update_second_function_appearance(is_second);
        }
    }

    /// Se l'utente digita un tasto non valido durante l'attesa di un registro, annulla l'attesa.
    pub fn handle_unmapped_key(&self) {
        let mut pending = self.0.pending.borrow_mut();
        if *pending != PendingState::None {
            *pending = PendingState::None;
            drop(pending);
            self.update_display();
        }
    }

    /// Commuta la selezione della base attiva nella vista programmatore.
    pub fn handle_base_action(&self, base_name: &str) {
        let base = rpn_layout::base_from_str_lossy(base_name);
        let push_err = {
            let mut engine = self.0.engine.borrow_mut();
            let mut buffer = self.0.buffer.borrow_mut();
            let err = Self::push_number(&mut engine, &mut buffer);
            engine.set_base(base);
            err
        };
        *self.0.error_message.borrow_mut() = push_err;
        save_pref_programmer_base(base);
        self.update_display();
    }

    /// Capovolge il singolo bit della parola a 64 bit alla posizione specificata.
    pub fn handle_bit_click(&self, bit: u8) {
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();
        let push_err = Self::push_number(&mut engine, &mut buffer);
        let mut action_error = push_err;
        if action_error.is_none()
            && let Some(Value::Int(_)) = engine.top()
            && let Err(err) = engine.apply_command(Command::ToggleBit(bit))
        {
            action_error = Some(err.to_string());
        }
        *self.0.error_message.borrow_mut() = action_error;
        drop(engine);
        drop(buffer);
        self.update_display();
    }

    /// Esegue il riversamento del numero attualmente digitato nel buffer verso la cima dello stack.
    #[must_use]
    fn push_number(engine: &mut Engine, buffer: &mut String) -> Option<String> {
        push_number_buf(engine, buffer)
    }

    /// Esegue l'annullamento (Undo) dell'ultima operazione effettuata.
    pub fn undo(&self) {
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();
        buffer.clear();
        *self.0.error_message.borrow_mut() = None;
        let regs_before = *engine.registers();
        let ok = engine.undo();
        let regs_after = *engine.registers();
        if ok && regs_before != regs_after {
            crate::prefs::save_pref_registers(regs_after);
        }
        drop(engine);
        drop(buffer);
        self.update_display();
    }

    /// Copia il valore corrente del registro X negli appunti di sistema.
    pub fn copy_to_clipboard(&self) {
        let engine = self.0.engine.borrow();
        let buffer = self.0.buffer.borrow();
        let text = if !buffer.is_empty() {
            buffer.clone()
        } else if let Some(val) = engine.stack().last() {
            engine.format_value(val)
        } else {
            "0".to_string()
        };
        if let Some(display) = gdk::Display::default() {
            display.clipboard().set_text(&text);
        }
    }

    /// Fa lampeggiare il tasto che esegue questa azione, se e' visibile.
    ///
    /// Con il mouse il tasto mostra gia' lo stato `:active` del CSS; una scorciatoia di
    /// tastiera non ha nessun pulsante sotto il dito, quindi la risposta visiva la diamo
    /// qui: per `KEY_PRESS_FLASH_MS` la classe `key-flash` tiene acceso il colore premuto.
    fn flash_press_for_action(&self, action: &str) {
        let buttons = self.0.key_buttons.borrow();
        if let Some((_, button)) = buttons.iter().find(|(azione, button)| {
            (azione == action
                || (azione == "toggle_view"
                    && matches!(action, "view_toggle" | "Std" | "Sci" | "Prog"))
                || (azione == "deg_rad_toggle"
                    && matches!(action, "Deg" | "Rad" | "Grad" | "DEG" | "RAD" | "GRAD"))
                || (azione == "2º" && matches!(action, "second" | "2º"))
                || (azione == "C_hex" && matches!(action, "C" | "c" | "C_hex"))
                || (azione == "⌫" && matches!(action, "CLX" | "clx" | "CLx")))
                && button.is_visible()
        }) {
            flash_key(button);
        }
    }

    /// Incolla una riga di testo dagli appunti nel motore.
    pub fn paste_line(&self, text: &str) {
        let mut engine = self.0.engine.borrow_mut();
        let mut buffer = self.0.buffer.borrow_mut();
        *self.0.pending.borrow_mut() = PendingState::None;
        buffer.clear();
        match engine.eval_line(text) {
            Ok(_) => *self.0.error_message.borrow_mut() = None,
            Err(err) => *self.0.error_message.borrow_mut() = Some(err.to_string()),
        }
        drop(engine);
        drop(buffer);
        self.update_display();
    }
}

/// Disabilita il fuoco da tastiera e al clic su un pulsante della calcolatrice.
pub fn disable_button_focus(button: &gtk4::Button) {
    button.set_can_focus(false);
    button.set_focus_on_click(false);
}

/// Crea un pulsante standard configurato.
fn create_button_with_action(
    spec: &ButtonSpec,
    controller: &AppController,
    extra_class: Option<&str>,
    action_override: Option<&'static str>,
) -> gtk4::Button {
    let button = gtk4::Button::with_label(spec.title);
    disable_button_focus(&button);
    button.set_tooltip_text(Some(spec.tooltip));
    button.add_css_class("calc-btn");
    if let Some(class) = extra_class {
        button.add_css_class(class);
    }
    if spec.is_orange {
        button.add_css_class("orange-btn");
    }

    let font_class = match spec.font_size as i32 {
        24 => "font-24",
        21 => "font-21",
        20 => "font-20",
        18 => "font-18",
        16 => "font-16",
        14 => "font-14",
        13 => "font-13",
        12 => "font-12",
        11 => "font-11",
        9 => "font-9",
        _ => "font-18",
    };
    button.add_css_class(font_class);

    let ctrl = controller.clone();
    let action_name = action_override.unwrap_or(spec.title);
    // Il tasto si registra con la sua azione: cosi' anche una scorciatoia di tastiera
    // puo' far lampeggiare *questo* tasto (vedi `flash_press_for_action`).
    controller
        .0
        .key_buttons
        .borrow_mut()
        .push((action_name.to_string(), button.clone()));
    button.connect_clicked(move |_| {
        ctrl.handle_action(action_name);
    });

    button
}

/// Lampo di pressione: il tasto resta sul colore «premuto» del ruolo per
/// `KEY_PRESS_FLASH_MS` dopo il rilascio, poi torna da solo a riposo.
///
/// Il colore mentre il dito e' giu' lo dipinge gia' lo stato `:active` del CSS; questa
/// classe serve a far durare il lampo anche dopo il rilascio, come sulla macOS.
fn flash_key(button: &gtk4::Button) {
    button.add_css_class("key-flash");
    let button = button.clone();
    glib::timeout_add_local_once(
        std::time::Duration::from_millis(KEY_PRESS_FLASH_MS),
        move || {
            button.remove_css_class("key-flash");
        },
    );
}

/// Costruisce l'interfaccia dell'applicazione all'interno della finestra.
pub fn build_ui(
    app: &libadwaita::Application,
    initial_view: ViewMode,
    initial_angle: AngleMode,
    initial_style: DisplayStyle,
    initial_appearance: AppearanceMode,
    initial_registers: [Value; 10],
) -> (gtk4::ApplicationWindow, AppController) {
    let initial_scale = Scale::new(crate::prefs::load_pref_scale());
    // Inizializza il provider CSS per l'intero display
    let provider = gtk4::CssProvider::new();
    let css = if initial_scale == Scale::ONE {
        CSS_DATA.as_str()
    } else {
        &build_css_data(initial_scale)
    };
    provider.load_from_data(css);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let (init_w, init_h) = (
        initial_scale.apply(initial_view.window_width()) as i32,
        initial_scale.apply(initial_view.window_height()) as i32,
    );

    let window = gtk4::ApplicationWindow::builder()
        .application(app)
        .title("RPN")
        .default_width(init_w)
        .default_height(init_h)
        .resizable(true)
        .build();

    let min_w = (Scale::new(Scale::MIN).apply(initial_view.window_width())) as i32;
    let min_h = (Scale::new(Scale::MIN).apply(initial_view.window_height())) as i32;
    window.set_size_request(min_w, min_h);

    // Creazione delle azioni per il menu Formato numerico e Aspetto
    let format_action = gio::SimpleAction::new_stateful(
        "display_format",
        Some(glib::VariantTy::STRING),
        &crate::prefs::display_format_as_str(initial_style.format).to_variant(),
    );
    let decimals_action = gio::SimpleAction::new_stateful(
        "display_decimals",
        Some(glib::VariantTy::INT32),
        &(initial_style.decimals as i32).to_variant(),
    );
    let denominator_action = gio::SimpleAction::new_stateful(
        "display_denominator",
        Some(glib::VariantTy::INT32),
        &(initial_style.max_denominator as i32).to_variant(),
    );
    let appearance_action = gio::SimpleAction::new_stateful(
        "appearance",
        Some(glib::VariantTy::STRING),
        &initial_appearance.as_str().to_variant(),
    );
    let conversion_action = gio::SimpleAction::new("conversion", Some(glib::VariantTy::INT32));
    let constant_action = gio::SimpleAction::new("constant", Some(glib::VariantTy::INT32));

    window.add_action(&format_action);
    window.add_action(&decimals_action);
    window.add_action(&denominator_action);
    window.add_action(&appearance_action);
    window.add_action(&conversion_action);
    window.add_action(&constant_action);

    // Modello di menu per le impostazioni di formato e aspetto
    let menu = gio::Menu::new();

    let format_section = gio::Menu::new();
    format_section.append(Some("Norm"), Some("win.display_format::norm"));
    format_section.append(Some("Fix"), Some("win.display_format::fix"));
    format_section.append(Some("Sci"), Some("win.display_format::sci"));
    format_section.append(Some("Eng"), Some("win.display_format::eng"));
    format_section.append(Some("Frazione"), Some("win.display_format::frac"));
    menu.append_section(Some("Formato"), &format_section);

    let den_section = gio::Menu::new();
    for &den in [10, 100, 1000, 10000].iter() {
        den_section.append(
            Some(&den.to_string()),
            Some(&format!("win.display_denominator::{den}")),
        );
    }
    menu.append_section(Some("Denominatore Massimo"), &den_section);

    let decimals_section = gio::Menu::new();
    for d in 0..=9 {
        let title = if d == 1 {
            format!("{d} decimale")
        } else {
            format!("{d} decimali")
        };
        decimals_section.append(Some(&title), Some(&format!("win.display_decimals::{d}")));
    }
    menu.append_section(Some("Decimali"), &decimals_section);

    let appearance_section = gio::Menu::new();
    appearance_section.append(Some("Sistema"), Some("win.appearance::system"));
    appearance_section.append(Some("Chiaro"), Some("win.appearance::light"));
    appearance_section.append(Some("Scuro"), Some("win.appearance::dark"));
    menu.append_section(Some("Aspetto"), &appearance_section);

    // Sottomenu Conversioni generato iterando il catalogo
    let conv_menu = gio::Menu::new();
    let conv_specs = crate::spec::build_conversion_menu_spec(rpn_core::rpn_catalog::FAMILIES);
    for fam in conv_specs {
        let fam_menu = gio::Menu::new();
        for item in fam.items {
            fam_menu.append(
                Some(&item.label),
                Some(&format!("win.conversion::{}", item.index)),
            );
        }
        conv_menu.append_submenu(Some(&fam.family_name), &fam_menu);
    }
    menu.append_submenu(Some("Conversioni"), &conv_menu);

    // Sottomenu Costanti generato iterando il catalogo
    let const_menu = gio::Menu::new();
    let const_specs = crate::spec::build_constant_menu_spec(rpn_core::rpn_catalog::CONSTANTS);
    for item in const_specs {
        const_menu.append(
            Some(&item.label),
            Some(&format!("win.constant::{}", item.index)),
        );
    }
    menu.append_submenu(Some("Costanti"), &const_menu);

    let menu_btn = gtk4::MenuButton::new();
    menu_btn.set_tooltip_text(Some("Formato numerico, conversioni, costanti e aspetto"));
    menu_btn.set_menu_model(Some(&menu));
    menu_btn.add_css_class("calc-btn");
    menu_btn.add_css_class("menu-btn");
    menu_btn.add_css_class("font-11");
    menu_btn.set_size_request(38, 24);
    menu_btn.set_icon_name("open-menu-symbolic");
    menu_btn.set_can_focus(false);
    menu_btn.set_focus_on_click(false);

    let header = libadwaita::HeaderBar::new();
    let title_widget = libadwaita::WindowTitle::new("RPN", "");
    header.set_title_widget(Some(&title_widget));
    header.pack_start(&menu_btn);
    window.set_titlebar(Some(&header));
    window.set_size_request(min_w, min_h);

    let root_fixed = gtk4::Fixed::new();
    root_fixed.add_css_class("main-container");
    // Contenitore senza minimo (Fase 0.9.2): lo ScrolledWindow con policy EXTERNAL non
    // propaga la misura dei figli (minimo 0) e alloca il contenuto all'area visibile della
    // finestra, che e' la misura da cui si calcola la scala. Il GtkFixed da solo riportava come
    // minimo l'estensione dei figli scalati: la finestra cresceva a ogni giro e non si poteva
    // rimpicciolire.
    let stage_scroller = gtk4::ScrolledWindow::new();
    stage_scroller.set_policy(gtk4::PolicyType::External, gtk4::PolicyType::External);
    stage_scroller.set_child(Some(&root_fixed));
    root_fixed.set_size_request(min_w, min_h);

    // 1. Display e commutatori
    let display_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    display_box.add_css_class("display-box");

    let top_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    top_box.set_margin_bottom(8);
    top_box.set_size_request(-1, ERROR_NOTICE_BOX_HEIGHT as i32);

    let angle_spec = angle_button_spec_for_mode(initial_view, initial_angle);
    let angle_button = gtk4::Button::with_label(angle_spec.title);
    disable_button_focus(&angle_button);
    angle_button.set_tooltip_text(Some(angle_spec.tooltip));
    angle_button.add_css_class("calc-btn");
    angle_button.add_css_class("angle-btn");
    angle_button.add_css_class("font-11");
    angle_button.set_size_request(64, 28);
    if initial_view != ViewMode::Scientific {
        angle_button.add_css_class("angle-muted");
    }

    let toggle_spec = toggle_button_spec(initial_view);
    let toggle_btn = gtk4::Button::with_label(toggle_spec.title);
    disable_button_focus(&toggle_btn);
    toggle_btn.set_tooltip_text(Some(toggle_spec.tooltip));
    toggle_btn.add_css_class("calc-btn");
    toggle_btn.add_css_class("toggle-btn");
    toggle_btn.add_css_class("font-11");
    toggle_btn.set_size_request(40, 28);

    // Etichetta d'errore centrata nella fascia (Fase 9e), nascosta di default
    let error_label = gtk4::Label::new(None);
    error_label.add_css_class("error-label");
    error_label.set_valign(gtk4::Align::Center);
    error_label.set_halign(gtk4::Align::Center);
    error_label.set_hexpand(true);
    error_label.set_size_request(-1, ERROR_NOTICE_BOX_HEIGHT as i32);
    error_label.set_visible(false);
    top_box.append(&error_label);

    // Spacer espandibile per allineare a destra l'indicatore e il contatore
    let top_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    top_spacer.set_hexpand(true);
    top_box.append(&top_spacer);

    let format_indicator_label = gtk4::Label::new(None);
    format_indicator_label.add_css_class("format-indicator-label");
    format_indicator_label.set_valign(gtk4::Align::Center);
    let initial_indicator = initial_style.indicator_label().unwrap_or_default();
    format_indicator_label.set_text(&initial_indicator);
    format_indicator_label.set_visible(!initial_indicator.is_empty());
    top_box.append(&format_indicator_label);

    let stack_label = gtk4::Label::new(Some("STACK: 0"));
    stack_label.add_css_class("stack-label");
    stack_label.set_valign(gtk4::Align::Center);
    top_box.append(&stack_label);

    let memory_label = gtk4::Label::new(Some("M"));
    memory_label.add_css_class("memory-label");
    memory_label.set_valign(gtk4::Align::Center);
    let has_m = !initial_registers[0].is_zero();
    memory_label.set_visible(has_m);
    top_box.append(&memory_label);

    display_box.append(&top_box);

    // 4 righe del display (T, Z, Y, X dall'alto in basso con etichette identiche a macOS)
    let row_t = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let display_label_t = gtk4::Label::new(Some(DISPLAY_ROW_PREFIXES[0]));
    display_label_t.add_css_class("display-label-prefix");
    display_label_t.set_xalign(0.0);
    let display_t = gtk4::Label::new(Some(""));
    display_t.add_css_class("display-label");
    display_t.set_xalign(1.0);
    display_t.set_hexpand(true);
    row_t.append(&display_label_t);
    row_t.append(&display_t);
    display_box.append(&row_t);

    let sep_t = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    sep_t.add_css_class("display-separator");
    display_box.append(&sep_t);

    let row_z = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let display_label_z = gtk4::Label::new(Some(DISPLAY_ROW_PREFIXES[1]));
    display_label_z.add_css_class("display-label-prefix");
    display_label_z.set_xalign(0.0);
    let display_z = gtk4::Label::new(Some(""));
    display_z.add_css_class("display-label");
    display_z.set_xalign(1.0);
    display_z.set_hexpand(true);
    row_z.append(&display_label_z);
    row_z.append(&display_z);
    display_box.append(&row_z);

    let sep_z = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    sep_z.add_css_class("display-separator");
    display_box.append(&sep_z);

    let row_y = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    let display_label_y = gtk4::Label::new(Some(DISPLAY_ROW_PREFIXES[2]));
    display_label_y.add_css_class("display-label-prefix");
    display_label_y.set_xalign(0.0);
    let display_y = gtk4::Label::new(Some(""));
    display_y.add_css_class("display-label");
    display_y.set_xalign(1.0);
    display_y.set_hexpand(true);
    row_y.append(&display_label_y);
    row_y.append(&display_y);
    display_box.append(&row_y);

    let sep_y = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    sep_y.add_css_class("display-separator");
    display_box.append(&sep_y);

    let row_x = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    row_x.add_css_class("display-row-x");
    let display_label_x = gtk4::Label::new(Some(DISPLAY_ROW_PREFIXES[3]));
    display_label_x.add_css_class("display-label-prefix");
    display_label_x.add_css_class("prefix-x");
    display_label_x.set_xalign(0.0);
    let display_x = gtk4::Label::new(Some("0"));
    display_x.add_css_class("display-label");
    display_x.add_css_class("display-label-x");
    display_x.set_xalign(1.0);
    display_x.set_hexpand(true);
    row_x.append(&display_label_x);
    row_x.append(&display_x);
    display_box.append(&row_x);

    let sep_x = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    sep_x.add_css_class("display-separator");
    display_box.append(&sep_x);

    let display_h = (initial_view.window_height() - initial_view.display_base_y()) as i32;
    display_box.set_size_request(init_w, display_h);

    // 2. Controlli base e bit della vista programmatore
    let mut programmer_base_buttons = Vec::with_capacity(4);
    for spec in &base_button_specs() {
        let btn = gtk4::Button::with_label(spec.title);
        disable_button_focus(&btn);
        btn.set_tooltip_text(Some(spec.tooltip));
        btn.add_css_class("calc-btn");
        btn.add_css_class("base-btn");
        btn.add_css_class("font-13");
        programmer_base_buttons.push(btn);
    }

    let mut programmer_bit_buttons = Vec::with_capacity(64);
    for byte_idx in 0..8 {
        for bit_in_byte in 0..8 {
            let bit_idx = byte_idx * 8 + bit_in_byte;
            let bit_pos = 63 - bit_idx;
            let btn = gtk4::Button::with_label("0");
            disable_button_focus(&btn);
            btn.set_tooltip_text(Some(&format!("bit {bit_pos} — clicca per capovolgere")));
            btn.add_css_class("calc-btn");
            btn.add_css_class("bit-btn");
            btn.add_css_class("font-9");
            programmer_bit_buttons.push(btn);
        }
    }

    // 3. Tasto seconda funzione (2º)
    let sec_spec = second_button_spec_for_mode(initial_view);
    let second_button = gtk4::Button::with_label(sec_spec.title);
    disable_button_focus(&second_button);
    second_button.set_tooltip_text(Some(sec_spec.tooltip));
    second_button.add_css_class("calc-btn");
    second_button.add_css_class("second-btn");
    second_button.add_css_class("font-13");

    let key_controller = gtk4::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk4::PropagationPhase::Capture);

    let widgets = UiWidgets {
        display_t,
        display_z,
        display_y,
        display_x,
        display_label_t,
        display_label_z,
        display_label_y,
        display_label_x,
        stack_label,
        format_indicator_label,
        memory_label,
        error_label,
        top_spacer,
        top_box: top_box.clone(),
        menu_button: menu_btn,
        format_action: format_action.clone(),
        decimals_action: decimals_action.clone(),
        denominator_action: denominator_action.clone(),
        appearance_action: appearance_action.clone(),
        conversion_action: conversion_action.clone(),
        constant_action: constant_action.clone(),
        angle_button: angle_button.clone(),
        toggle_button: toggle_btn.clone(),
        second_button: second_button.clone(),
        capsule_area: gtk4::Box::new(gtk4::Orientation::Horizontal, 0),
        capsule_box: gtk4::Box::new(gtk4::Orientation::Horizontal, 0),
        scientific_buttons: Vec::new(),
        col5_buttons: Vec::new(),
        bivalent_keypad_buttons: [
            gtk4::Button::new(),
            gtk4::Button::new(),
            gtk4::Button::new(),
        ],
        programmer_base_buttons: programmer_base_buttons.clone(),
        programmer_bit_buttons: programmer_bit_buttons.clone(),
        scientific_grid: gtk4::Grid::new(),
        programmer_box: gtk4::Box::new(gtk4::Orientation::Horizontal, 0),
        programmer_mid_box: gtk4::Box::new(gtk4::Orientation::Vertical, 0),
        root_fixed: root_fixed.clone(),
        stage_scroller: stage_scroller.clone(),
        display_box: display_box.clone(),
        capsule_buttons: Vec::new(),
        memory_buttons: Vec::new(),
        keypad_buttons: Vec::new(),
        programmer_bit_op_buttons: Vec::new(),
        programmer_hex_buttons: Vec::new(),
        key_controller: key_controller.clone(),
    };

    let controller = AppController::new(
        initial_view,
        initial_angle,
        initial_style,
        initial_appearance,
        initial_registers,
        widgets,
        window.clone(),
        provider.clone(),
    );

    // Collega l'azione di cambio formato numerico (Norm, Fix, Sci, Eng)
    let ctrl_for_format = controller.clone();
    format_action.connect_activate(move |act, param| {
        if let Some(val) = param.and_then(|p| p.get::<String>()) {
            act.set_state(&val.to_variant());
            let fmt = crate::prefs::display_format_from_str_lossy(&val);
            ctrl_for_format.select_format(fmt);
        }
    });

    // Collega l'azione di cambio cifre decimali (0..=9)
    let ctrl_for_dec = controller.clone();
    decimals_action.connect_activate(move |act, param| {
        if let Some(val) = param.and_then(|p| p.get::<i32>()) {
            act.set_state(&val.to_variant());
            let d = val.clamp(0, 9) as u8;
            ctrl_for_dec.select_decimals(d);
        }
    });

    let ctrl_for_den = controller.clone();
    denominator_action.connect_activate(move |act, param| {
        if let Some(val) = param.and_then(|p| p.get::<i32>()) {
            act.set_state(&val.to_variant());
            let d = val as u16;
            ctrl_for_den.select_denominator(d);
        }
    });

    // Collega l'azione di cambio aspetto (Sistema, Chiaro, Scuro)
    let ctrl_for_app = controller.clone();
    appearance_action.connect_activate(move |act, param| {
        if let Some(val) = param.and_then(|p| p.get::<String>()) {
            act.set_state(&val.to_variant());
            let mode = crate::prefs::AppearanceMode::from_str_lossy(&val);
            ctrl_for_app.set_appearance(mode);
        }
    });

    // Collega l'azione di conversione unità
    let ctrl_for_conv = controller.clone();
    conversion_action.connect_activate(move |_act, param| {
        if let Some(val) = param.and_then(|p| p.get::<i32>())
            && val >= 0
            && val <= u16::MAX as i32
        {
            ctrl_for_conv.apply_conversion(val as u16);
        }
    });

    // Collega l'azione di inserimento costanti
    let ctrl_for_const = controller.clone();
    constant_action.connect_activate(move |_act, param| {
        if let Some(val) = param.and_then(|p| p.get::<i32>())
            && val >= 0
            && val <= u16::MAX as i32
        {
            ctrl_for_const.apply_constant(val as u16);
        }
    });

    // Collega l'azione del commutatore di vista
    controller
        .0
        .key_buttons
        .borrow_mut()
        .push(("toggle_view".to_string(), toggle_btn.clone()));
    let ctrl_for_toggle = controller.clone();
    toggle_btn.connect_clicked(move |_| {
        ctrl_for_toggle.handle_action("toggle_view");
    });

    // Collega l'azione del commutatore di unità angolare
    controller
        .0
        .key_buttons
        .borrow_mut()
        .push(("deg_rad_toggle".to_string(), angle_button.clone()));
    let ctrl_for_angle = controller.clone();
    angle_button.connect_clicked(move |_| {
        ctrl_for_angle.handle_action("deg_rad_toggle");
    });

    // Collega l'azione del tasto seconda funzione (2º) attraverso l'imbuto handle_action
    controller
        .0
        .key_buttons
        .borrow_mut()
        .push(("2º".to_string(), second_button.clone()));
    let ctrl_for_sec = controller.clone();
    second_button.connect_clicked(move |_| {
        ctrl_for_sec.handle_action("2º");
    });

    // Collega i 4 selettori di base
    for (idx, btn) in programmer_base_buttons.iter().enumerate() {
        let spec = &base_button_specs()[idx];
        controller
            .0
            .key_buttons
            .borrow_mut()
            .push((spec.title.to_string(), btn.clone()));
        controller
            .0
            .key_buttons
            .borrow_mut()
            .push((spec.shortcut.to_string(), btn.clone()));
        let ctrl = controller.clone();
        let base_name = btn.label().unwrap_or_default().to_string();
        btn.connect_clicked(move |_| {
            ctrl.handle_action(&base_name);
        });
    }

    // Collega i 64 pulsanti bit (0 è bit 63, 63 è bit 0)
    for (idx, btn) in programmer_bit_buttons.iter().enumerate() {
        let shortcut = rpn_layout::BIT_SHORTCUTS[idx];
        controller
            .0
            .key_buttons
            .borrow_mut()
            .push((shortcut.to_string(), btn.clone()));
        let ctrl = controller.clone();
        let bit = (63 - idx) as u8;
        btn.connect_clicked(move |_| {
            ctrl.handle_bit_click(bit);
        });
    }

    // Popola i 12 tasti scientifici stabili
    let mut created_sci_buttons = Vec::with_capacity(12);
    for (slot, s) in SCI_SLOTS.iter().enumerate() {
        let btn = gtk4::Button::new();
        disable_button_focus(&btn);
        btn.set_tooltip_text(Some(s.tooltip));
        btn.add_css_class("calc-btn");
        btn.add_css_class("sci-btn");
        update_dual_label(&btn, s.level2_title, s.level1_title, false);

        let ctrl = controller.clone();
        btn.connect_clicked(move |_| {
            ctrl.handle_sci_click(slot);
        });

        controller
            .0
            .key_buttons
            .borrow_mut()
            .push((s.level1_title.to_string(), btn.clone()));
        controller
            .0
            .key_buttons
            .borrow_mut()
            .push((s.level2_title.to_string(), btn.clone()));

        created_sci_buttons.push(btn);
    }

    // Popola le 9 operazioni sui bit
    let mut created_bit_op_buttons = Vec::with_capacity(9);
    for spec in &bit_op_button_specs() {
        let btn = create_button_with_action(spec, &controller, Some("bit-op-btn"), None);
        created_bit_op_buttons.push(btn);
    }

    // Popola le 6 lettere esadecimali A-F
    let mut created_hex_buttons = Vec::with_capacity(6);
    for spec in hex_button_specs().iter() {
        let btn = if spec.title == "C" {
            create_button_with_action(spec, &controller, Some("hex-btn"), Some("C_hex"))
        } else {
            create_button_with_action(spec, &controller, Some("hex-btn"), None)
        };
        created_hex_buttons.push(btn);
    }

    // Popola le 5 capsule standard (x⇄y, LSTx, drop, STO, RCL)
    let cap_specs = capsule_button_specs(false);
    let mut created_capsule_buttons = Vec::with_capacity(5);
    for (idx, cap_def) in CAPSULES.iter().enumerate() {
        let spec = &cap_specs[idx];
        let btn =
            create_button_with_action(spec, &controller, Some("capsule-btn"), Some(cap_def.label));
        created_capsule_buttons.push(btn);
    }

    // Popola i 4 tasti di memoria (MS, MR, M+, M−)
    let mem_specs = memory_button_specs_for_mode(initial_view);
    let mut created_memory_buttons = Vec::with_capacity(4);
    let cat = rpn_layout::catalog_for_view(initial_view);
    for spec in &mem_specs {
        let action_str = cat
            .iter()
            .find(|e| e.primary_label == spec.title)
            .map(|e| e.primary_action.as_action_str())
            .unwrap_or(spec.title);
        let btn =
            create_button_with_action(spec, &controller, Some("capsule-btn"), Some(action_str));
        created_memory_buttons.push(btn);
    }

    // Popola i 25 tasti del tastierino nell'ordine canonico 0..25 di keypad_button_specs
    let kp_specs = keypad_button_specs(false);
    let mut created_keypad_buttons = Vec::with_capacity(25);
    let mut btn_backspace = gtk4::Button::new();
    let mut btn_one = gtk4::Button::new();
    let mut btn_two = gtk4::Button::new();

    for (spec_idx, spec) in kp_specs.iter().enumerate() {
        let btn = match spec_idx {
            16 => {
                // ⌫ con CLX
                let b = gtk4::Button::new();
                disable_button_focus(&b);
                b.set_tooltip_text(Some(
                    "cancella l'ultimo carattere o X — ⌫ · con 2º: azzera il registro X (CLX)",
                ));
                b.add_css_class("calc-btn");
                update_dual_label(&b, "CLX", "⌫", false);
                let ctrl = controller.clone();
                b.connect_clicked(move |_| {
                    ctrl.handle_action("⌫");
                });
                controller
                    .0
                    .key_buttons
                    .borrow_mut()
                    .push(("⌫".to_string(), b.clone()));
                controller
                    .0
                    .key_buttons
                    .borrow_mut()
                    .push(("CLX".to_string(), b.clone()));
                btn_backspace = b.clone();
                b
            }
            4 => {
                // 1 con π
                let b = gtk4::Button::new();
                disable_button_focus(&b);
                b.set_tooltip_text(Some("cifra 1 — 1 · con 2º: pi greco (π)"));
                b.add_css_class("calc-btn");
                update_dual_label(&b, "π", "1", false);
                let ctrl = controller.clone();
                b.connect_clicked(move |_| {
                    ctrl.handle_action("1");
                });
                controller
                    .0
                    .key_buttons
                    .borrow_mut()
                    .push(("1".to_string(), b.clone()));
                controller
                    .0
                    .key_buttons
                    .borrow_mut()
                    .push(("π".to_string(), b.clone()));
                btn_one = b.clone();
                b
            }
            5 => {
                // 2 con e
                let b = gtk4::Button::new();
                disable_button_focus(&b);
                b.set_tooltip_text(Some("cifra 2 — 2 · con 2º: costante di Nepero (e)"));
                b.add_css_class("calc-btn");
                update_dual_label(&b, "e", "2", false);
                let ctrl = controller.clone();
                b.connect_clicked(move |_| {
                    ctrl.handle_action("2");
                });
                controller
                    .0
                    .key_buttons
                    .borrow_mut()
                    .push(("2".to_string(), b.clone()));
                controller
                    .0
                    .key_buttons
                    .borrow_mut()
                    .push(("e".to_string(), b.clone()));
                btn_two = b.clone();
                b
            }
            _ => create_button_with_action(spec, &controller, None, None),
        };
        created_keypad_buttons.push(btn);
    }

    let col5_buttons = vec![
        created_keypad_buttons[20].clone(),
        created_keypad_buttons[21].clone(),
        created_keypad_buttons[22].clone(),
        created_keypad_buttons[23].clone(),
        created_keypad_buttons[24].clone(),
    ];

    unsafe {
        let app_state = Rc::as_ptr(&controller.0) as *mut AppState;
        (*app_state).widgets.capsule_buttons = created_capsule_buttons.clone();
        (*app_state).widgets.memory_buttons = created_memory_buttons.clone();
        (*app_state).widgets.keypad_buttons = created_keypad_buttons.clone();
        (*app_state).widgets.scientific_buttons = created_sci_buttons.clone();
        (*app_state).widgets.col5_buttons = col5_buttons;
        (*app_state).widgets.bivalent_keypad_buttons = [btn_backspace, btn_one, btn_two];
        (*app_state).widgets.programmer_bit_op_buttons = created_bit_op_buttons.clone();
        (*app_state).widgets.programmer_hex_buttons = created_hex_buttons.clone();
    }

    // Collocazione di tutti i componenti nel contenitore Fixed
    root_fixed.put(&display_box, 0.0, 0.0);
    root_fixed.put(&toggle_btn, 0.0, 0.0);
    root_fixed.put(&angle_button, 0.0, 0.0);
    root_fixed.put(&second_button, 0.0, 0.0);
    for btn in &created_capsule_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &created_memory_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &created_keypad_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &created_sci_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &created_bit_op_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &created_hex_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &programmer_base_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }
    for btn in &programmer_bit_buttons {
        root_fixed.put(btn, 0.0, 0.0);
    }

    window.set_child(Some(&stage_scroller));

    // Configura la visualizzazione iniziale
    controller.apply_view_mode(initial_view);
    if initial_scale != Scale::ONE {
        controller.set_scale(initial_scale);
    }

    // La scala si ricalcola dalla misura del contenuto vero (Fase 0.9.2): dopo ogni configure
    // della surface si legge l'allocazione dello scroller (area sotto la barra del titolo),
    // non la surface che comprende ombre e barra.
    let schedule_resize: Rc<dyn Fn()> = Rc::new({
        let ctrl = controller.clone();
        move || {
            // Un solo idle in coda: gli eventi di layout arrivano a raffica durante il
            // trascinamento e questo legge sempre l'ultima misura, senza accodare lavoro.
            if ctrl.0.resize_idle_pending.get() {
                return;
            }
            ctrl.0.resize_idle_pending.set(true);
            let ctrl2 = ctrl.clone();
            glib::idle_add_local_once(move || {
                ctrl2.0.resize_idle_pending.set(false);
                let w = ctrl2.0.widgets.stage_scroller.width();
                let h = ctrl2.0.widgets.stage_scroller.height();
                ctrl2.handle_content_resize(w, h);
            });
        }
    });
    let schedule_for_realize = schedule_resize.clone();
    window.connect_realize(move |win| {
        if let Some(surface) = win.surface() {
            let schedule = schedule_for_realize.clone();
            surface.connect_layout(move |_surface, _width, _height| {
                schedule();
            });
        }
    });
    let schedule_for_map = schedule_resize.clone();
    window.connect_map(move |_win| {
        schedule_for_map();
    });

    // Configura l'aspetto iniziale
    controller.set_appearance(initial_appearance);

    // Ascolta notifiche di cambio tema scuro/chiaro dal sistema libadwaita
    let ctrl_for_dark = controller.clone();
    let sm = libadwaita::StyleManager::default();
    sm.connect_dark_notify(move |sm| {
        ctrl_for_dark.sync_theme_css_classes(sm.is_dark());
    });

    // Controller per eventi da tastiera
    setup_keyboard_events(&window, &controller);

    (window, controller)
}

/// Configura l'ascolto della tastiera per mappare gli input fisici alle azioni.
fn setup_keyboard_events(window: &gtk4::ApplicationWindow, controller: &AppController) {
    let key_controller = &controller.0.widgets.key_controller;
    let ctrl = controller.clone();

    key_controller.connect_key_pressed(move |_ctrl_key, key, _keycode, state| {
        let is_ctrl = state.contains(gdk::ModifierType::CONTROL_MASK)
            || state.contains(gdk::ModifierType::SUPER_MASK);
        let is_alt = state.contains(gdk::ModifierType::ALT_MASK);

        // Ciclo aspetto con Ctrl+Shift+T
        if is_ctrl && state.contains(gdk::ModifierType::SHIFT_MASK) {
            match key {
                gdk::Key::t | gdk::Key::T => {
                    let next = ctrl.appearance_mode().cycle();
                    ctrl.set_appearance(next);
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
        }

        // Scorciatoie con Ctrl (o Cmd)
        if is_ctrl {
            match key {
                gdk::Key::z | gdk::Key::Z => {
                    ctrl.undo();
                    return glib::Propagation::Stop;
                }
                gdk::Key::c | gdk::Key::C => {
                    ctrl.copy_to_clipboard();
                    return glib::Propagation::Stop;
                }
                gdk::Key::v | gdk::Key::V => {
                    if let Some(display) = gdk::Display::default() {
                        let ctrl_clone = ctrl.clone();
                        display
                            .clipboard()
                            .read_text_async(gio::Cancellable::NONE, move |res| {
                                if let Ok(Some(text)) = res {
                                    ctrl_clone.paste_line(&text);
                                }
                            });
                    }
                    return glib::Propagation::Stop;
                }
                gdk::Key::k | gdk::Key::K => {
                    ctrl.toggle_view();
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
        }

        // Scorciatoie con Alt (Option)
        if is_alt {
            let ch_opt = key.to_unicode();
            let action_opt = if let Some(ch) = ch_opt {
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                option_key_to_action(s)
            } else {
                match key {
                    gdk::Key::q | gdk::Key::Q => option_key_to_action("q"),
                    gdk::Key::l | gdk::Key::L => option_key_to_action("l"),
                    gdk::Key::g | gdk::Key::G => option_key_to_action("g"),
                    gdk::Key::s | gdk::Key::S => option_key_to_action("s"),
                    gdk::Key::c | gdk::Key::C => option_key_to_action("c"),
                    gdk::Key::t | gdk::Key::T => option_key_to_action("t"),
                    gdk::Key::u | gdk::Key::U => option_key_to_action("u"),
                    gdk::Key::_3 => option_key_to_action("3"),
                    gdk::Key::w | gdk::Key::W => option_key_to_action("w"),
                    gdk::Key::d | gdk::Key::D => option_key_to_action("d"),
                    gdk::Key::n | gdk::Key::N => option_key_to_action("n"),
                    gdk::Key::b | gdk::Key::B => option_key_to_action("b"),
                    gdk::Key::i | gdk::Key::I => option_key_to_action("i"),
                    gdk::Key::x | gdk::Key::X => option_key_to_action("x"),
                    gdk::Key::y | gdk::Key::Y => option_key_to_action("y"),
                    gdk::Key::p | gdk::Key::P => option_key_to_action("p"),
                    gdk::Key::e | gdk::Key::E => option_key_to_action("e"),
                    gdk::Key::f | gdk::Key::F => option_key_to_action("f"),
                    gdk::Key::h | gdk::Key::H => option_key_to_action("h"),
                    gdk::Key::o | gdk::Key::O => option_key_to_action("o"),
                    gdk::Key::z | gdk::Key::Z => option_key_to_action("z"),
                    gdk::Key::j | gdk::Key::J => option_key_to_action("j"),
                    gdk::Key::k | gdk::Key::K => option_key_to_action("k"),
                    gdk::Key::v | gdk::Key::V => option_key_to_action("v"),
                    gdk::Key::_4 => option_key_to_action("4"),
                    gdk::Key::_5 => option_key_to_action("5"),
                    gdk::Key::_6 => option_key_to_action("6"),
                    gdk::Key::m | gdk::Key::M => option_key_to_action("m"),
                    gdk::Key::r | gdk::Key::R => option_key_to_action("r"),
                    gdk::Key::_2 => option_key_to_action("2"),
                    gdk::Key::a | gdk::Key::A => option_key_to_action("a"),
                    gdk::Key::percent => option_key_to_action("%"),
                    _ => None,
                }
            };
            if let Some(action) = action_opt {
                ctrl.handle_action(action);
                return glib::Propagation::Stop;
            }
        }

        // Tasti standard senza modificatori
        let action_opt: Option<&str> = match key {
            gdk::Key::Return | gdk::Key::KP_Enter => Some("Enter"),
            gdk::Key::BackSpace => Some("⌫"),
            gdk::Key::Escape => Some("Clear"),
            gdk::Key::plus | gdk::Key::KP_Add => Some("+"),
            gdk::Key::minus | gdk::Key::KP_Subtract => Some("−"),
            gdk::Key::asterisk | gdk::Key::KP_Multiply => Some("×"),
            gdk::Key::slash | gdk::Key::KP_Divide => Some("÷"),
            gdk::Key::percent => Some("%"),
            gdk::Key::comma | gdk::Key::period | gdk::Key::KP_Decimal => Some(","),
            gdk::Key::_0 | gdk::Key::KP_0 => Some("0"),
            gdk::Key::_1 | gdk::Key::KP_1 => Some("1"),
            gdk::Key::_2 | gdk::Key::KP_2 => Some("2"),
            gdk::Key::_3 | gdk::Key::KP_3 => Some("3"),
            gdk::Key::_4 | gdk::Key::KP_4 => Some("4"),
            gdk::Key::_5 | gdk::Key::KP_5 => Some("5"),
            gdk::Key::_6 | gdk::Key::KP_6 => Some("6"),
            gdk::Key::_7 | gdk::Key::KP_7 => Some("7"),
            gdk::Key::_8 | gdk::Key::KP_8 => Some("8"),
            gdk::Key::_9 | gdk::Key::KP_9 => Some("9"),
            _ => {
                if let Some(ch) = key.to_unicode() {
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    key_to_action(s)
                } else {
                    None
                }
            }
        };

        if let Some(action) = action_opt {
            ctrl.handle_action(action);
            glib::Propagation::Stop
        } else {
            ctrl.handle_unmapped_key();
            glib::Propagation::Proceed
        }
    });

    window.add_controller(key_controller.clone());
}

/// Esegue il dump della finestra su file PNG.
pub fn dump_window_to_png(
    window: &gtk4::ApplicationWindow,
    path: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let paintable = gtk4::WidgetPaintable::new(Some(window));
    let snapshot = gtk4::Snapshot::new();
    let width = window.width() as f64;
    let height = window.height() as f64;

    // Sfondo coerente con l'aspetto: scuro #1e1e1e o chiaro #f2f2f7
    let is_dark = libadwaita::StyleManager::default().is_dark();
    let rect = gtk4::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let bg_color = if is_dark {
        let (r, g, b) = DARK_WINDOW_BG.to_srgb_f64();
        gdk::RGBA::new(r as f32, g as f32, b as f32, 1.0)
    } else {
        let (r, g, b) = LIGHT_WINDOW_BG.to_srgb_f64();
        gdk::RGBA::new(r as f32, g as f32, b as f32, 1.0)
    };
    snapshot.append_color(&bg_color, &rect);

    paintable.snapshot(&snapshot, width, height);

    let node = snapshot
        .to_node()
        .ok_or_else(|| "impossibile ottenere render node per lo snapshot".to_string())?;

    let renderer = window
        .native()
        .and_then(|n| n.renderer())
        .ok_or_else(|| "nessun renderer GTK disponibile per la finestra".to_string())?;

    let texture = renderer.render_texture(&node, Some(&rect));
    texture.save_to_png(path).map_err(|e| e.to_string())?;

    Ok(())
}

/// Calcola la luminanza media (0.0..255.0) di un'immagine PNG.
pub fn compute_average_luminance_png(path: &std::path::Path) -> Result<f64, String> {
    let file = gio::File::for_path(path);
    let texture = gtk4::gdk::Texture::from_file(&file)
        .map_err(|e| format!("Impossibile caricare PNG '{}': {e}", path.display()))?;
    let width = texture.width() as usize;
    let height = texture.height() as usize;
    if width == 0 || height == 0 {
        return Err("Dimensioni immagine non valide".to_string());
    }
    let stride = width * 4;
    let mut buffer = vec![0u8; stride * height];
    texture.download(&mut buffer, stride);

    let mut total_lum = 0.0f64;
    let total_pixels = width * height;
    for chunk in buffer.as_chunks::<4>().0 {
        let r = chunk[0] as f64;
        let g = chunk[1] as f64;
        let b = chunk[2] as f64;
        // Formula luminanza ITU-R BT.601
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        total_lum += lum;
    }
    Ok(total_lum / (total_pixels as f64))
}

/// Confronta la luminanza media di due immagini PNG (Chiaro e Scuro) verificando che la differenza
/// sia almeno pari alla soglia specificata (predefinito 40.0).
pub fn verify_theme_contrast(
    path_light: &std::path::Path,
    path_dark: &std::path::Path,
) -> Result<(f64, f64, f64), String> {
    let lum_light = compute_average_luminance_png(path_light)?;
    let lum_dark = compute_average_luminance_png(path_dark)?;
    let diff = (lum_light - lum_dark).abs();
    if diff < 40.0 {
        return Err(format!(
            "Differenza di luminanza insufficiente: {:.2} (Chiaro: {:.2}, Scuro: {:.2}) < soglia 40.0",
            diff, lum_light, lum_dark
        ));
    }
    Ok((lum_light, lum_dark, diff))
}

/// Verifica gli invarianti di conformità architetturale della UI GTK (Fase 9g):
/// 1. La finestra dispone di una barra del titolo CSD (`window.titlebar().is_some()`).
/// 2. Il controller della tastiera opera in fase di cattura (`PropagationPhase::Capture`)
///    e il pulsante menu ☰ non prende il fuoco da tastiera (`can_focus == false`).
/// 3. I 12 tasti scientifici hanno altezza naturale conforme alla tavola di geometria
///    (altezza <= 56px) e contengono un Box verticale con due etichette distinte
///    (secondaria in alto, primaria in basso) senza fuoriuscite.
pub fn verify_gtk_invariants(
    window: &gtk4::ApplicationWindow,
    controller: &AppController,
) -> Result<(), String> {
    // Difetto 1: CSD titlebar presente
    let titlebar = window.titlebar().ok_or_else(|| {
        "La finestra non ha una barra del titolo (window.titlebar() e' None)".to_string()
    })?;
    if !titlebar.is::<libadwaita::HeaderBar>() {
        return Err("La barra del titolo non e' una libadwaita::HeaderBar".to_string());
    }

    // Difetto 2: Fase di cattura e focus disabilitato sul menu
    if controller.0.widgets.menu_button.can_focus() {
        return Err("Il pulsante menu ☰ ha can_focus == true (deve essere false)".to_string());
    }
    if controller.0.widgets.key_controller.propagation_phase() != gtk4::PropagationPhase::Capture {
        return Err("Il controller tastiera non e' in PropagationPhase::Capture".to_string());
    }

    // Difetto 3: Tasti scientifici (allocazione conforme a tavola 76x56 con due etichette interne)
    controller.apply_view_mode(ViewMode::Scientific);
    let sci_buttons = &controller.0.widgets.scientific_buttons;
    if sci_buttons.len() != 12 {
        return Err(format!(
            "I tasti scientifici devono essere 12, trovati {}",
            sci_buttons.len()
        ));
    }
    for (i, btn) in sci_buttons.iter().enumerate() {
        let (_min_h, nat_h, _, _) = btn.measure(gtk4::Orientation::Vertical, 76);
        if nat_h > 56 {
            return Err(format!(
                "Tasto scientifico slot {i} ha altezza naturale {nat_h}px > 56px (deve essere <= 56px per la tavola)"
            ));
        }
        let child = btn
            .child()
            .ok_or_else(|| format!("Tasto scientifico slot {i} privo di child widget"))?;
        let vbox = child
            .downcast::<gtk4::Box>()
            .map_err(|_| format!("Child del tasto scientifico slot {i} non e' un gtk4::Box"))?;
        let top_child = vbox
            .first_child()
            .ok_or_else(|| format!("Tasto scientifico slot {i} privo di etichetta secondaria"))?;
        let top_lbl = top_child
            .downcast::<gtk4::Label>()
            .map_err(|_| format!("Etichetta superiore dello slot {i} non e' un gtk4::Label"))?;
        let bot_child = top_lbl
            .next_sibling()
            .ok_or_else(|| format!("Tasto scientifico slot {i} privo di etichetta primaria"))?;
        let _bot_lbl = bot_child
            .downcast::<gtk4::Label>()
            .map_err(|_| format!("Etichetta inferiore dello slot {i} non e' un gtk4::Label"))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La classe del lampo deve avere la sua regola: senza, il tasto non cambierebbe
    /// colore e il lampo sarebbe invisibile (una classe senza stile non fa niente).
    #[test]
    fn test_la_classe_del_lampo_ha_una_regola_per_tema_e_per_gli_arancioni() {
        for regola in [
            "button.calc-btn.key-flash",
            ".theme-light button.calc-btn.key-flash",
            "button.calc-btn.orange-btn.key-flash",
        ] {
            assert!(
                CSS_DATA.contains(regola),
                "manca la regola '{regola}' nel CSS generato"
            );
        }
    }

    /// Fase 9e3: L'etichetta del messaggio d'errore GTK ha una regola CSS dedicata che
    /// definisce il font-size (FONT_SIZE_ERROR_NOTICE = 17px) e l'altezza minima del box (24px).
    #[test]
    fn test_fase_9e3_error_label_css_rule_and_font_size() {
        assert!(
            CSS_DATA.contains(".error-label"),
            "Il CSS generato deve contenere la classe .error-label"
        );
        let expected_font = format!("font-size: {:.0}px;", FONT_SIZE_ERROR_NOTICE);
        assert!(
            CSS_DATA.contains(&expected_font),
            "Il CSS generato deve contenere '{expected_font}' per .error-label"
        );
        let expected_height = format!("min-height: {:.0}px;", ERROR_NOTICE_BOX_HEIGHT);
        assert!(
            CSS_DATA.contains(&expected_height),
            "Il CSS generato deve contenere '{expected_height}' per .error-label"
        );
    }

    /// Il ritardo del lampo e' quello condiviso e il meccanismo che lo spegne e' un timer
    /// glib che scade davvero: qui lo si misura col main context vero, con la stessa
    /// costante che usa la UI.
    ///
    /// La prova sul widget (la classe che appare e sparisce) non sta qui: su macOS
    /// `gtk4::init()` rifiuta l'inizializzazione da un thread di test e sul runner Linux
    /// della CI non c'e' display. Il colore che il lampo mostra lo verifica il confronto
    /// del CSS; il tempo lo verifica questo.
    #[test]
    fn test_il_timer_del_lampo_scade_dopo_il_ritardo_condiviso() {
        let scattato = Rc::new(RefCell::new(false));
        let flag = Rc::clone(&scattato);
        let inizio = std::time::Instant::now();
        glib::timeout_add_local_once(
            std::time::Duration::from_millis(KEY_PRESS_FLASH_MS),
            move || *flag.borrow_mut() = true,
        );

        let context = glib::MainContext::default();
        while !*scattato.borrow() && inizio.elapsed() < std::time::Duration::from_secs(5) {
            while context.pending() {
                let _ = context.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        assert!(
            *scattato.borrow(),
            "il timer del lampo non e' scattato entro 5 s"
        );
        assert!(
            inizio.elapsed() >= std::time::Duration::from_millis(KEY_PRESS_FLASH_MS),
            "il lampo si e' spento troppo presto: {} ms contro i {KEY_PRESS_FLASH_MS} ms attesi",
            inizio.elapsed().as_millis()
        );
    }

    /// Fase 10d: a scala 1.0 (Scale::ONE), il CSS generato e i rettangoli coincidono
    /// esattamente con la tavola 1x canonica e con le regole storiche.
    #[test]
    fn test_fase_10d_scale_1_0_css_e_rect_coincidono_con_tavola_1x() {
        let css_1x = build_css_data(Scale::ONE);
        assert_eq!(css_1x, *CSS_DATA);

        // Verifica che le regole dei font a 1x contengano i valori interi standard
        assert!(css_1x.contains("button.calc-btn.font-24 label {\n    font-size: 24px;\n}"));
        assert!(css_1x.contains("button.calc-btn.font-18 label {\n    font-size: 18px;\n}"));
        assert!(css_1x.contains("button.calc-btn.font-12 label {\n    font-size: 12px;\n}"));
        assert!(css_1x.contains("button.calc-btn.font-9 label {\n    font-size: 9px;\n}"));

        for mode in [
            ViewMode::Standard,
            ViewMode::Scientific,
            ViewMode::Programmer,
        ] {
            let rects_1x = crate::placement::key_rects_for_view(mode);
            let rects_scaled_1 = crate::placement::key_rects_for_view_scaled(mode, Scale::ONE);
            assert_eq!(rects_1x, rects_scaled_1);
        }
    }

    /// Fase 10d: a scala 1.5 e 0.75, le regole CSS dei font emettono esattamente (N * s)px,
    /// e l'altezza del display rimane rigorosamente all'interno della finestra scalata.
    #[test]
    fn test_fase_10d_scale_1_5_e_0_75_css_fonts_e_display_bounds() {
        // --- 1. Scala 1.5x ---
        let scale_1_5 = Scale::new(1.5);
        let css_1_5 = build_css_data(scale_1_5);

        // Font tasti a 1.5x
        assert!(
            css_1_5.contains("button.calc-btn.font-24 label {\n    font-size: 36px;\n}"),
            "font-24 a 1.5x deve essere 36px"
        );
        assert!(
            css_1_5.contains("button.calc-btn.font-18 label {\n    font-size: 27px;\n}"),
            "font-18 a 1.5x deve essere 27px"
        );
        assert!(
            css_1_5.contains("button.calc-btn.font-16 label {\n    font-size: 24px;\n}"),
            "font-16 a 1.5x deve essere 24px"
        );
        assert!(
            css_1_5.contains("button.calc-btn.font-12 label {\n    font-size: 18px;\n}"),
            "font-12 a 1.5x deve essere 18px"
        );

        // Display e fascia a 1.5x
        let expected_disp_main_1_5 = format!(
            "font-size: {:.0}px;",
            scale_1_5.apply(FONT_SIZE_DISPLAY_MAIN as f64)
        );
        assert!(
            css_1_5.contains(&expected_disp_main_1_5),
            "display-label font a 1.5x deve essere {expected_disp_main_1_5}"
        );
        let expected_disp_pfx_1_5 = format!(
            "font-size: {:.0}px;",
            scale_1_5.apply(FONT_SIZE_DISPLAY_PREFIX as f64)
        );
        assert!(
            css_1_5.contains(&expected_disp_pfx_1_5),
            "display-label-prefix font a 1.5x deve essere {expected_disp_pfx_1_5}"
        );
        let expected_error_1_5 = format!(
            "font-size: {:.0}px;",
            scale_1_5.apply(FONT_SIZE_ERROR_NOTICE as f64)
        );
        assert!(
            css_1_5.contains(&expected_error_1_5),
            "error-label font a 1.5x deve essere {expected_error_1_5}"
        );
        let expected_error_box_1_5 = format!(
            "min-height: {:.0}px;",
            scale_1_5.apply(ERROR_NOTICE_BOX_HEIGHT as f64)
        );
        assert!(
            css_1_5.contains(&expected_error_box_1_5),
            "error-label min-height a 1.5x deve essere {expected_error_box_1_5}"
        );

        // --- 2. Scala 0.75x ---
        let scale_0_75 = Scale::new(0.75);
        let css_0_75 = build_css_data(scale_0_75);

        // Font tasti a 0.75x
        assert!(
            css_0_75.contains("button.calc-btn.font-24 label {\n    font-size: 18px;\n}"),
            "font-24 a 0.75x deve essere 18px"
        );
        assert!(
            css_0_75.contains("button.calc-btn.font-16 label {\n    font-size: 12px;\n}"),
            "font-16 a 0.75x deve essere 12px"
        );
        assert!(
            css_0_75.contains("button.calc-btn.font-12 label {\n    font-size: 9px;\n}"),
            "font-12 a 0.75x deve essere 9px"
        );

        // Display e fascia a 0.75x
        let expected_disp_main_0_75 = format!(
            "font-size: {:.0}px;",
            scale_0_75.apply(FONT_SIZE_DISPLAY_MAIN as f64)
        );
        assert!(
            css_0_75.contains(&expected_disp_main_0_75),
            "display-label font a 0.75x deve essere {expected_disp_main_0_75}"
        );
        let expected_disp_pfx_0_75 = format!(
            "font-size: {:.0}px;",
            scale_0_75.apply(FONT_SIZE_DISPLAY_PREFIX as f64)
        );
        assert!(
            css_0_75.contains(&expected_disp_pfx_0_75),
            "display-label-prefix font a 0.75x deve essere {expected_disp_pfx_0_75}"
        );
        let expected_error_0_75 = format!(
            "font-size: {:.0}px;",
            scale_0_75.apply(FONT_SIZE_ERROR_NOTICE as f64)
        );
        assert!(
            css_0_75.contains(&expected_error_0_75),
            "error-label font a 0.75x deve essere {expected_error_0_75}"
        );
        let expected_error_box_0_75 = format!(
            "min-height: {:.0}px;",
            scale_0_75.apply(ERROR_NOTICE_BOX_HEIGHT as f64)
        );
        assert!(
            css_0_75.contains(&expected_error_box_0_75),
            "error-label min-height a 0.75x deve essere {expected_error_box_0_75}"
        );

        // --- 3. Verifica contenimento display per tutte le viste e scale ---
        for scale in [scale_1_5, scale_0_75] {
            for mode in [
                ViewMode::Standard,
                ViewMode::Scientific,
                ViewMode::Programmer,
            ] {
                let win_w = rpn_layout::window_width_for_view(mode, scale);
                let win_h = rpn_layout::window_height_for_view(mode, scale);
                let disp_h = rpn_layout::display_height_for_view(mode, scale);

                assert!(disp_h > 0.0);
                assert!(
                    disp_h < win_h,
                    "altezza display {} deve essere inferiore all'altezza finestra {}",
                    disp_h,
                    win_h
                );
                assert!(win_w > 0.0);
            }
        }
    }

    /// Fase 0.9.2: il markup Pango per le doppie etichette scientifiche non deve contenere l'attributo `size`,
    /// la cui interpretazione in punti tipografici a 96 dpi sovradimensionava i testi a 28 px anziche' 21 px.
    /// La dimensione corretta e' delegata alle regole CSS per le classi `dual-primary` e `dual-secondary`.
    #[test]
    fn test_fase_0_9_2_dual_labels_markup_senza_size_pango_e_css_font_px() {
        for is_second in [false, true] {
            for is_dark in [false, true] {
                let (top, bot) = dual_label_markup("sin", "asin", is_second, is_dark);
                assert!(
                    !top.contains("size="),
                    "il markup superiore '{top}' non deve contenere size="
                );
                assert!(
                    !bot.contains("size="),
                    "il markup inferiore '{bot}' non deve contenere size="
                );
                assert!(top.contains("sin"));
                assert!(bot.contains("asin"));
                if is_second {
                    assert!(
                        top.contains("weight=\"bold\""),
                        "la seconda funzione deve impostare il grassetto sull'etichetta superiore"
                    );
                }
            }
        }

        // Verifica che le classi CSS dual-primary e dual-secondary ricevano le dimensioni font corrette in px
        let css_1x = build_css_data(Scale::ONE);
        let expected_primary_1x = format!("font-size: {:.0}px;", FONT_SIZE_DUAL_PRIMARY);
        let expected_secondary_1x = format!("font-size: {:.0}px;", FONT_SIZE_DUAL_SECONDARY);
        assert!(css_1x.contains(&format!(
            "button.calc-btn.sci-btn label.dual-primary,\nbutton.calc-btn label.dual-primary {{\n    {expected_primary_1x}"
        )));
        assert!(css_1x.contains(&format!(
            "button.calc-btn.sci-btn label.dual-secondary,\nbutton.calc-btn label.dual-secondary {{\n    {expected_secondary_1x}"
        )));

        let s_1_5 = Scale::new(1.5);
        let css_1_5 = build_css_data(s_1_5);
        let expected_primary_1_5 = format!(
            "font-size: {:.0}px;",
            s_1_5.apply(FONT_SIZE_DUAL_PRIMARY as f64)
        );
        let expected_secondary_1_5 = format!(
            "font-size: {:.0}px;",
            s_1_5.apply(FONT_SIZE_DUAL_SECONDARY as f64)
        );
        assert!(
            css_1_5.contains(&expected_primary_1_5),
            "dual-primary a 1.5x deve essere {expected_primary_1_5}"
        );
        assert!(
            css_1_5.contains(&expected_secondary_1_5),
            "dual-secondary a 1.5x deve essere {expected_secondary_1_5}"
        );
    }
}
