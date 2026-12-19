//! Interfaccia grafica nativa Win32 basata su `windows-rs`.
//!
//! Realizza la finestra principale della calcolatrice RPN con:
//! - Finestra nativa Win32 (classe registrata a mano, frame di sistema, message loop);
//! - Superficie grafica disegnata su una singola area cliente tramite GDI+ con hit-testing;
//! - Tasti con angoli arrotondati antialiased, tavolozza ruoli condivisa (`rpn_layout::design`);
//! - Operatori arancioni, etichette secondarie colorate, capsule distinte;
//! - Display gerarchico (righe T, Z, Y, X, STACK: n, indicatore formato, selettore angolo);
//! - Menu nativo (Vista, Angolo, Formato numerico con decimali, Aspetto, Modifica, Conversioni, Costanti);
//! - Cattura della finestra e codifica PNG tramite WIC (Windows Imaging Component).

#[cfg(windows)]
#[allow(unsafe_op_in_unsafe_fn)]
pub mod win {
    use std::ffi::c_void;
    use std::path::Path;

    use crate::spec::bit_value_for_display;
    use rpn_core::{AngleMode, DisplayFormat};
    use rpn_layout::design::{
        DARK_WINDOW_BG, DUAL_LABEL_TOP_ACTIVE, DUAL_LABEL_TOP_DARK_REST, KeyRole, KeyVisualState,
        LIGHT_BUTTON_BG_GTK, corner_radius_for_role, display_colors, role_style,
    };
    use rpn_layout::{Action, DISPLAY_WIDTH_SCIENTIFIC, DISPLAY_WIDTH_STANDARD, ViewMode};
    use windows::Win32::Foundation::{E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC,
        DeleteObject, EndPaint, GetDC, HDC, InvalidateRect, PAINTSTRUCT, ReleaseDC, SRCCOPY,
        SelectObject, UpdateWindow,
    };
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatPng, IWICImagingFactory,
        WICBitmapEncoderNoCache, WICBitmapIgnoreAlpha,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, GetKeyboardLayout, GetKeyboardState, MAP_VIRTUAL_KEY_TYPE, MapVirtualKeyW,
        ReleaseCapture, SetCapture, ToUnicodeEx, VK_ADD, VK_BACK, VK_CONTROL, VK_DECIMAL,
        VK_DIVIDE, VK_ESCAPE, VK_MENU, VK_MULTIPLY, VK_RETURN, VK_SHIFT, VK_SUBTRACT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AdjustWindowRectEx, AppendMenuW, BringWindowToTop, CheckMenuRadioItem, CreateMenu,
        CreatePopupMenu, CreateWindowExW, DefWindowProcW, DispatchMessageW, DrawMenuBar,
        GWLP_USERDATA, GetClientRect, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, HMENU,
        IDC_ARROW, KillTimer, LoadCursorW, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, PM_REMOVE,
        PeekMessageW, PostQuitMessage, RegisterClassExW, SW_SHOW, SWP_NOMOVE, SWP_NOZORDER,
        SetForegroundWindow, SetMenu, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        TranslateMessage, WINDOW_STYLE, WM_CHAR, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_DPICHANGED,
        WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_PAINT,
        WM_PRINTCLIENT, WM_SIZE, WM_SIZING, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WS_CAPTION,
        WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_THICKFRAME,
        WS_VISIBLE,
    };
    use windows::core::{PCWSTR, Result, s, w};

    use crate::prefs::{
        AppearanceMode, Preferences, save_pref_angle_mode, save_pref_appearance,
        save_pref_display_style, save_pref_programmer_base, save_pref_view_mode,
    };
    use crate::spec::*;

    /// Identificativo del timer che spegne il lampo di pressione (un solo timer per finestra).
    pub(crate) const KEY_FLASH_TIMER_ID: usize = 1;

    // =========================================================================
    // DICHIARAZIONE FFI DINAMICA (user32, uxtheme, gdiplus)
    // =========================================================================

    windows::core::link!("user32.dll" "system" fn PrintWindow(hwnd: HWND, hdcblt: HDC, nflags: u32) -> windows::core::BOOL);
    windows::core::link!("uxtheme.dll" "system" fn SetWindowTheme(hwnd: HWND, pszsubappname: PCWSTR, pszsubidlist: PCWSTR) -> windows::core::HRESULT);

    #[repr(C)]
    pub struct GdiplusStartupInput {
        pub gdiplus_version: u32,
        pub debug_event_callback: usize,
        pub suppress_background_thread: i32,
        pub suppress_external_codecs: i32,
    }

    #[repr(C)]
    pub struct RectF {
        pub x: f32,
        pub y: f32,
        pub width: f32,
        pub height: f32,
    }

    windows::core::link!("gdiplus.dll" "system" fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdiplusShutdown(token: usize) -> ());
    windows::core::link!("gdiplus.dll" "system" fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeleteGraphics(graphics: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipSetSmoothingMode(graphics: *mut c_void, mode: i32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipSetTextRenderingHint(graphics: *mut c_void, mode: i32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipSetPixelOffsetMode(graphics: *mut c_void, mode: i32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipCreateSolidFill(color: u32, brush: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeleteBrush(brush: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeletePen(pen: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipCreatePath(fill_mode: i32, path: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeletePath(path: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipAddPathArc(path: *mut c_void, x: f32, y: f32, width: f32, height: f32, start_angle: f32, sweep_angle: f32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipAddPathRectangle(path: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipClosePathFigure(path: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipFillPath(graphics: *mut c_void, brush: *mut c_void, path: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDrawPath(graphics: *mut c_void, pen: *mut c_void, path: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipFillRectangle(graphics: *mut c_void, brush: *mut c_void, x: f32, y: f32, width: f32, height: f32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDrawLine(graphics: *mut c_void, pen: *mut c_void, x1: f32, y1: f32, x2: f32, y2: f32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipCreateFontFamilyFromName(name: PCWSTR, font_collection: *mut c_void, font_family: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeleteFontFamily(font_family: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipCreateFont(font_family: *mut c_void, em_size: f32, style: i32, unit: i32, font: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeleteFont(font: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipCreateStringFormat(format_attributes: i32, language: u16, format: *mut *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDeleteStringFormat(format: *mut c_void) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipSetStringFormatAlign(format: *mut c_void, align: i32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipSetStringFormatLineAlign(format: *mut c_void, align: i32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipSetStringFormatFlags(format: *mut c_void, flags: i32) -> i32);
    windows::core::link!("gdiplus.dll" "system" fn GdipDrawString(graphics: *mut c_void, string: PCWSTR, length: i32, font: *mut c_void, layout_rect: *const RectF, string_format: *mut c_void, brush: *mut c_void) -> i32);

    // =========================================================================
    // COSTANTI DEI MENU
    // =========================================================================

    pub const IDM_FILE_EXIT: usize = 1001;
    pub const IDM_EDIT_UNDO: usize = 1002;
    pub const IDM_EDIT_COPY: usize = 1003;
    pub const IDM_EDIT_PASTE: usize = 1004;

    pub const IDM_VIEW_STANDARD: usize = 1010;
    pub const IDM_VIEW_SCIENTIFIC: usize = 1011;
    pub const IDM_VIEW_PROGRAMMER: usize = 1012;

    pub const IDM_ANGLE_DEG: usize = 1020;
    pub const IDM_ANGLE_RAD: usize = 1021;
    pub const IDM_ANGLE_GRAD: usize = 1022;

    pub const IDM_FORMAT_NORM: usize = 1030;
    pub const IDM_FORMAT_FIX: usize = 1031;
    pub const IDM_FORMAT_SCI: usize = 1032;
    pub const IDM_FORMAT_ENG: usize = 1033;
    pub const IDM_FORMAT_FRAC: usize = 1034;

    pub const IDM_DECIMALS_BASE: usize = 1040; // 1040..1049 per decimali 0..9

    pub const IDM_APPEARANCE_SYSTEM: usize = 1050;
    pub const IDM_APPEARANCE_LIGHT: usize = 1051;
    pub const IDM_APPEARANCE_DARK: usize = 1052;

    pub const IDM_DENOMINATOR_10: usize = 1060;
    pub const IDM_DENOMINATOR_100: usize = 1061;
    pub const IDM_DENOMINATOR_1000: usize = 1062;
    pub const IDM_DENOMINATOR_10000: usize = 1063;

    pub const IDM_CONV_BASE: usize = 2000;
    pub const IDM_CONST_BASE: usize = 3000;

    pub const WINDOW_STYLE_RPN: WINDOW_STYLE = WINDOW_STYLE(
        WS_OVERLAPPED.0
            | WS_CAPTION.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_THICKFRAME.0
            | WS_CLIPCHILDREN.0
            | WS_CLIPSIBLINGS.0,
    );

    // =========================================================================
    // DPI E CONVERSIONE FORMATI
    // =========================================================================

    pub fn init_dpi_awareness() -> i32 {
        unsafe {
            if let Ok(shcore) = LoadLibraryW(w!("shcore.dll")) {
                type SetProcessDpiAwarenessFn =
                    unsafe extern "system" fn(i32) -> windows::core::HRESULT;
                if let Some(proc) = GetProcAddress(shcore, s!("SetProcessDpiAwareness")) {
                    let func: SetProcessDpiAwarenessFn = std::mem::transmute(proc);
                    if func(2).is_ok() {
                        return 2;
                    }
                    if func(1).is_ok() {
                        return 1;
                    }
                }
            }
            if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
                type SetProcessDPIAwareFn = unsafe extern "system" fn() -> windows::core::BOOL;
                if let Some(proc) = GetProcAddress(user32, s!("SetProcessDPIAware")) {
                    let func: SetProcessDPIAwareFn = std::mem::transmute(proc);
                    if func().as_bool() {
                        return 1;
                    }
                }
            }
        }
        0
    }

    pub fn query_dpi_awareness() -> (i32, &'static str) {
        unsafe {
            if let Ok(shcore) = LoadLibraryW(w!("shcore.dll")) {
                type GetProcessDpiAwarenessFn =
                    unsafe extern "system" fn(HWND, *mut i32) -> windows::core::HRESULT;
                if let Some(proc) = GetProcAddress(shcore, s!("GetProcessDpiAwareness")) {
                    let func: GetProcessDpiAwarenessFn = std::mem::transmute(proc);
                    let mut awareness: i32 = 0;
                    if func(HWND(std::ptr::null_mut()), &mut awareness).is_ok() {
                        let desc = match awareness {
                            0 => "0 (Unaware)",
                            1 => "1 (System DPI Aware)",
                            2 => "2 (Per-Monitor DPI Aware)",
                            _ => "Sconosciuto",
                        };
                        return (awareness, desc);
                    }
                }
            }
            if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
                type IsAwareFn = unsafe extern "system" fn() -> windows::core::BOOL;
                if let Some(proc) = GetProcAddress(user32, s!("IsProcessDPIAware")) {
                    let func: IsAwareFn = std::mem::transmute(proc);
                    if func().as_bool() {
                        return (1, "1 (System DPI Aware)");
                    }
                }
            }
        }
        (0, "0 (Unaware)")
    }

    pub fn get_window_dpi(hwnd: HWND) -> u32 {
        unsafe {
            if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
                if !hwnd.is_invalid() && !hwnd.0.is_null() {
                    type GetDpiForWindowFn = unsafe extern "system" fn(HWND) -> u32;
                    if let Some(proc) = GetProcAddress(user32, s!("GetDpiForWindow")) {
                        let func: GetDpiForWindowFn = std::mem::transmute(proc);
                        let dpi = func(hwnd);
                        if dpi > 0 {
                            return dpi;
                        }
                    }
                }
                type GetDpiForSystemFn = unsafe extern "system" fn() -> u32;
                if let Some(proc) = GetProcAddress(user32, s!("GetDpiForSystem")) {
                    let func: GetDpiForSystemFn = std::mem::transmute(proc);
                    let dpi = func();
                    if dpi > 0 {
                        return dpi;
                    }
                }
            }
        }
        96
    }

    #[inline]
    pub fn scale_dip_f32(dip: f64, dpi: u32) -> f32 {
        (dip * (dpi as f64 / 96.0)) as f32
    }

    #[inline]
    pub fn to_gdiplus_argb(rgb: rpn_layout::design::Rgb, alpha: u8) -> u32 {
        ((alpha as u32) << 24) | ((rgb.r as u32) << 16) | ((rgb.g as u32) << 8) | (rgb.b as u32)
    }

    #[inline]
    pub fn text_to_utf16(text: &str) -> Vec<u16> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        let mut wide: Vec<u16> = OsStr::new(text).encode_wide().collect();
        wide.push(0);
        wide
    }

    pub fn font_for_text(text: &str) -> &'static str {
        if text.contains('⌫')
            || text.contains('⇄')
            || text.contains('√')
            || text.contains('∛')
            || text.contains('π')
            || text.contains('↓')
            || text.contains('↑')
            || text.contains('Δ')
        {
            "Segoe UI Symbol"
        } else {
            "Segoe UI"
        }
    }

    // =========================================================================
    // PRIMITIVE GRAFICHE GDI+
    // =========================================================================

    unsafe fn create_rounded_rect_path(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
    ) -> Option<*mut c_void> {
        let mut path: *mut c_void = std::ptr::null_mut();
        if GdipCreatePath(0, &mut path) != 0 || path.is_null() {
            return None;
        }

        let r = radius.min(w / 2.0).min(h / 2.0);
        if r <= 0.5 {
            let _ = GdipAddPathRectangle(path, x, y, w, h);
            return Some(path);
        }

        let d = 2.0 * r;
        let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        let _ = GdipClosePathFigure(path);

        Some(path)
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn fill_and_stroke_rounded_rect(
        graphics: *mut c_void,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        bg_color: u32,
        border_color: Option<u32>,
        border_width: f32,
    ) {
        if let Some(path) = create_rounded_rect_path(x, y, w, h, radius) {
            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(bg_color, &mut brush) == 0 && !brush.is_null() {
                let _ = GdipFillPath(graphics, brush, path);
                let _ = GdipDeleteBrush(brush);
            }

            if let Some(border_col) = border_color
                && border_width > 0.0
            {
                let mut pen: *mut c_void = std::ptr::null_mut();
                if GdipCreatePen1(border_col, border_width, 2, &mut pen) == 0 && !pen.is_null() {
                    let _ = GdipDrawPath(graphics, pen, path);
                    let _ = GdipDeletePen(pen);
                }
            }

            let _ = GdipDeletePath(path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw_string_aligned(
        graphics: *mut c_void,
        text: &str,
        font_name: &str,
        font_size: f32,
        font_style: i32,
        text_color: u32,
        layout_rect: &RectF,
        h_align: i32,
        v_align: i32,
    ) {
        let wide_font: Vec<u16> = text_to_utf16(font_name);
        let mut font_family: *mut c_void = std::ptr::null_mut();
        if GdipCreateFontFamilyFromName(
            PCWSTR(wide_font.as_ptr()),
            std::ptr::null_mut(),
            &mut font_family,
        ) != 0
            || font_family.is_null()
        {
            let fallback_font = text_to_utf16("Arial");
            if GdipCreateFontFamilyFromName(
                PCWSTR(fallback_font.as_ptr()),
                std::ptr::null_mut(),
                &mut font_family,
            ) != 0
                || font_family.is_null()
            {
                return;
            }
        }

        let mut font: *mut c_void = std::ptr::null_mut();
        if GdipCreateFont(font_family, font_size, font_style, 2, &mut font) != 0 || font.is_null() {
            let _ = GdipDeleteFontFamily(font_family);
            return;
        }

        let mut string_format: *mut c_void = std::ptr::null_mut();
        if GdipCreateStringFormat(0, 0, &mut string_format) == 0 && !string_format.is_null() {
            let _ = GdipSetStringFormatAlign(string_format, h_align);
            let _ = GdipSetStringFormatLineAlign(string_format, v_align);
            let _ = GdipSetStringFormatFlags(string_format, 0x4000); // NoWrap

            let mut brush: *mut c_void = std::ptr::null_mut();
            if GdipCreateSolidFill(text_color, &mut brush) == 0 && !brush.is_null() {
                let wide_text = text_to_utf16(text);
                let len = (wide_text.len() - 1) as i32;
                let _ = GdipDrawString(
                    graphics,
                    PCWSTR(wide_text.as_ptr()),
                    len,
                    font,
                    layout_rect,
                    string_format,
                    brush,
                );
                let _ = GdipDeleteBrush(brush);
            }
            let _ = GdipDeleteStringFormat(string_format);
        }

        let _ = GdipDeleteFont(font);
        let _ = GdipDeleteFontFamily(font_family);
    }

    // =========================================================================
    // TAVOLOZZA COLORI E STATO APPLICAZIONE
    // =========================================================================

    #[derive(Debug, Clone)]
    pub struct ThemePalette {
        pub is_dark: bool,
        pub appearance: ThemeAppearance,
        pub display: DisplayColors,
    }

    impl ThemePalette {
        pub fn new(is_dark: bool) -> Self {
            let appearance = if is_dark {
                ThemeAppearance::Dark
            } else {
                ThemeAppearance::Light
            };
            Self {
                is_dark,
                appearance,
                display: display_colors(appearance),
            }
        }
    }

    pub struct AppState {
        pub controller: Win32Controller,
        pub appearance_mode: AppearanceMode,
        pub dpi: u32,
        pub scale: Scale,
        pub menu_bar: HMENU,
        pub palette: ThemePalette,
        pub pressed_key_id: Option<String>,
        pub gdiplus_token: usize,
        pub last_handled_keypad_vk: Option<u32>,
    }

    impl AppState {
        #[allow(dead_code)]
        pub fn new(prefs: &Preferences) -> Self {
            Self::new_with_scale(prefs, Scale::ONE)
        }

        pub fn new_with_scale(prefs: &Preferences, scale: Scale) -> Self {
            let mut controller = Win32Controller::new(
                prefs.view_mode,
                prefs.angle_mode,
                prefs.programmer_base,
                prefs.display_style,
            );
            controller.engine.restore_registers(prefs.registers);
            controller.auto_save_registers = true;

            let is_dark = resolve_is_dark(prefs.appearance);
            let palette = ThemePalette::new(is_dark);

            Self {
                controller,
                appearance_mode: prefs.appearance,
                dpi: 96,
                scale,
                menu_bar: HMENU(std::ptr::null_mut()),
                palette,
                pressed_key_id: None,
                gdiplus_token: 0,
                last_handled_keypad_vk: None,
            }
        }

        pub fn update_fonts(&mut self, dpi: u32) {
            self.dpi = dpi;
        }

        pub fn handle_action(&mut self, hwnd: HWND, action_str: &str) {
            // Il lampo vale per tutte le sorgenti: clic, scorciatoia di tastiera, menu.
            // Sul clic il tasto e' gia' acceso dalla WM_LBUTTONDOWN; qui si accende per chi
            // non ha un pulsante sotto le dita (la tastiera, appunto).
            self.flash_press_for_action(hwnd, action_str);
            self.controller.handle_action(action_str);
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }

        /// L'id del tasto che esegue questa azione nella vista corrente, se ce n'e' uno.
        fn key_id_for_action(&self, action_str: &str) -> Option<&'static str> {
            crate::spec::key_id_for_action(
                self.controller.view_mode,
                self.controller.engine.angle_mode(),
                action_str,
            )
        }

        /// Accende il lampo sul tasto che esegue l'azione e lo programma per lo spegnimento:
        /// e' la stessa risposta del clic, senza il clic.
        fn flash_press_for_action(&mut self, hwnd: HWND, action_str: &str) {
            let Some(id) = self.key_id_for_action(action_str) else {
                return;
            };
            self.pressed_key_id = Some(id.to_string());
            unsafe {
                let _ = KillTimer(Some(hwnd), KEY_FLASH_TIMER_ID);
                let _ = SetTimer(
                    Some(hwnd),
                    KEY_FLASH_TIMER_ID,
                    KEY_PRESS_FLASH_MS as u32,
                    None,
                );
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }

        pub fn execute_key(&mut self, hwnd: HWND, key: &InteractiveKey) {
            match key.role {
                KeyRole::Toggle => {
                    let next_mode = self.controller.view_mode.cycle();
                    unsafe {
                        switch_view(hwnd, self, next_mode);
                    }
                }
                KeyRole::Second => {
                    self.controller.toggle_second_function();
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                KeyRole::Angle => unsafe {
                    // Non consuma l'armamento del 2º: tasto di modalita', fuori dall'imbuto (9z3).
                    toggle_angle_mode(hwnd, self);
                },
                KeyRole::ProgrammerBase => {
                    if let Action::SetBase(base) = key.primary_action {
                        self.controller.set_base(base);
                        save_pref_programmer_base(base);
                        unsafe {
                            sync_menu_checks(self.menu_bar, self);
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                KeyRole::ProgrammerBit => {
                    if let Action::ToggleBit(bit) = key.primary_action {
                        self.controller.toggle_bit(bit);
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                _ => {
                    let action_to_run = if self.controller.is_second {
                        if let Some(sec) = key.secondary_action {
                            sec.as_action_str()
                        } else {
                            key.primary_action.as_action_str()
                        }
                    } else {
                        key.primary_action.as_action_str()
                    };

                    self.handle_action(hwnd, action_to_run);
                }
            }
        }

        pub fn apply_conversion(&mut self, hwnd: HWND, index: u16) {
            self.controller.apply_conversion(index);
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }

        pub fn apply_constant(&mut self, hwnd: HWND, index: u16) {
            self.controller.apply_constant(index);
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
    }

    // =========================================================================
    // RENDERING SUPERFICIE COMPLETA CON GDI+
    // =========================================================================

    pub unsafe fn render_surface(
        hdc: HDC,
        client_width: i32,
        client_height: i32,
        state: &AppState,
    ) {
        let mut graphics: *mut c_void = std::ptr::null_mut();
        if GdipCreateFromHDC(hdc, &mut graphics) != 0 || graphics.is_null() {
            return;
        }

        // Anti-aliasing e rendering ClearType
        let _ = GdipSetSmoothingMode(graphics, 4); // AntiAlias
        let _ = GdipSetTextRenderingHint(graphics, 5); // ClearTypeGridFit
        let _ = GdipSetPixelOffsetMode(graphics, 2); // HighQuality

        // 1. Sfondo finestra
        let win_bg = to_gdiplus_argb(state.palette.display.window_background, 255);
        let mut bg_brush: *mut c_void = std::ptr::null_mut();
        if GdipCreateSolidFill(win_bg, &mut bg_brush) == 0 && !bg_brush.is_null() {
            let _ = GdipFillRectangle(
                graphics,
                bg_brush,
                0.0,
                0.0,
                client_width as f32,
                client_height as f32,
            );
            let _ = GdipDeleteBrush(bg_brush);
        }

        // 2. Disegno display
        draw_display_gdiplus(graphics, state);

        // 3. Disegno tastiera
        draw_keys_gdiplus(graphics, state);

        let _ = GdipDeleteGraphics(graphics);
    }

    unsafe fn draw_display_gdiplus(graphics: *mut c_void, state: &AppState) {
        let scale = state.scale;
        let disp_w_dip = if state.controller.view_mode == ViewMode::Standard {
            DISPLAY_WIDTH_STANDARD
        } else {
            DISPLAY_WIDTH_SCIENTIFIC
        };

        let x = scale_dip_f32(scale.apply(16.0), state.dpi);
        let y = scale_dip_f32(scale.apply(16.0), state.dpi);
        let w = scale_dip_f32(scale.apply(disp_w_dip), state.dpi);
        let h = scale_dip_f32(scale.apply(164.0), state.dpi);
        let r = scale_dip_f32(scale.apply(12.0), state.dpi);

        let disp_bg = if state.palette.is_dark {
            to_gdiplus_argb(DARK_WINDOW_BG, 255)
        } else {
            to_gdiplus_argb(LIGHT_BUTTON_BG_GTK, 255)
        };
        let border_col = to_gdiplus_argb(state.palette.display.separator, 255);

        fill_and_stroke_rounded_rect(
            graphics,
            x,
            y,
            w,
            h,
            r,
            disp_bg,
            Some(border_col),
            scale_dip_f32(scale.apply(1.0), state.dpi),
        );

        // Header superiore: Messaggio d'errore (se presente) oppure Indicatore di formato e contatore STACK: n
        let pad = scale_dip_f32(scale.apply(12.0), state.dpi);
        let top_header_y = y + scale_dip_f32(scale.apply(6.0), state.dpi);
        let top_header_h = scale_dip_f32(scale.apply(18.0), state.dpi);

        if let Some(err_msg) = state.controller.error_message() {
            let err_rect = RectF {
                x: x + pad,
                y,
                width: w - pad * 2.0,
                height: scale_dip_f32(
                    scale.apply(WIN32_ERROR_NOTICE_RECT_HEIGHT as f64),
                    state.dpi,
                ),
            };
            draw_string_aligned(
                graphics,
                err_msg,
                "Segoe UI",
                scale_dip_f32(scale.apply(WIN32_FONT_SIZE_ERROR_NOTICE as f64), state.dpi),
                0,
                to_gdiplus_argb(state.palette.display.error_text, 255),
                &err_rect,
                1, // Centrato orizzontalmente
                1, // Centro V
            );
        } else {
            // Contatore STACK: n a destra, riservando 20 DIP per l'indicatore M
            let m_pad = scale_dip_f32(scale.apply(20.0), state.dpi);
            let stack_text = format!("STACK: {}", state.controller.engine.stack().len());
            let stack_rect = RectF {
                x: x + pad,
                y: top_header_y,
                width: w - pad * 2.0 - m_pad,
                height: top_header_h,
            };
            draw_string_aligned(
                graphics,
                &stack_text,
                "Segoe UI",
                scale_dip_f32(scale.apply(11.0), state.dpi),
                0,
                to_gdiplus_argb(state.palette.display.text_secondary, 255),
                &stack_rect,
                2, // Destra
                1, // Centro V
            );

            // Indicatore di memoria M immediatamente a destra del contatore della pila
            if state.controller.is_memory_indicator_visible() {
                let m_rect = RectF {
                    x: x + pad,
                    y: top_header_y,
                    width: w - pad * 2.0,
                    height: top_header_h,
                };
                draw_string_aligned(
                    graphics,
                    "M",
                    "Segoe UI",
                    scale_dip_f32(scale.apply(11.0), state.dpi),
                    0,
                    to_gdiplus_argb(state.palette.display.text_secondary, 255),
                    &m_rect,
                    2, // Destra
                    1, // Centro V
                );
            }

            // Indicatore di formato a sinistra o prima dello stack
            if let Some(indicator) = state.controller.engine.display_style().indicator_label() {
                let ind_rect = RectF {
                    x: x + pad,
                    y: top_header_y,
                    width: w - pad * 2.0 - scale_dip_f32(scale.apply(80.0), state.dpi) - m_pad,
                    height: top_header_h,
                };
                let accent_col = if state.palette.is_dark {
                    0xFF2B94F5
                } else {
                    0xFF0A84FF
                };
                draw_string_aligned(
                    graphics,
                    &indicator,
                    "Segoe UI",
                    scale_dip_f32(scale.apply(11.0), state.dpi),
                    1, // Bold
                    accent_col,
                    &ind_rect,
                    2, // Destra prima dello stack
                    1,
                );
            }
        }

        // Righe dello stack (T, Z, Y, X)
        let (row_x, row_y, row_z, row_t) = state.controller.display_rows();

        let row_h = scale_dip_f32(scale.apply(31.0), state.dpi);
        let rows_base_y = y + scale_dip_f32(scale.apply(24.0), state.dpi);

        let rows = [
            ("T:", row_t, false),
            ("Z:", row_z, false),
            ("Y:", row_y, false),
            ("X:", row_x, true),
        ];

        let mut sep_pen: *mut c_void = std::ptr::null_mut();
        let _ = GdipCreatePen1(
            border_col,
            scale_dip_f32(scale.apply(1.0), state.dpi),
            2,
            &mut sep_pen,
        );

        for (idx, (prefix, value, is_primary)) in rows.into_iter().enumerate() {
            let cur_y = rows_base_y + row_h * (idx as f32);

            // Linea separatrice tra le righe (sopra Z, Y, X)
            if idx > 0 && !sep_pen.is_null() {
                let _ = GdipDrawLine(
                    graphics,
                    sep_pen,
                    x + scale_dip_f32(scale.apply(8.0), state.dpi),
                    cur_y,
                    x + w - scale_dip_f32(scale.apply(8.0), state.dpi),
                    cur_y,
                );
            }

            let prefix_rect = RectF {
                x: x + pad,
                y: cur_y,
                width: scale_dip_f32(scale.apply(28.0), state.dpi),
                height: row_h,
            };

            let val_rect = RectF {
                x: x + pad + scale_dip_f32(scale.apply(30.0), state.dpi),
                y: cur_y,
                width: w - pad * 2.0 - scale_dip_f32(scale.apply(30.0), state.dpi),
                height: row_h,
            };

            if is_primary {
                let accent_col = if state.palette.is_dark {
                    0xFF2B94F5
                } else {
                    0xFF0A84FF
                };
                draw_string_aligned(
                    graphics,
                    prefix,
                    "Segoe UI",
                    scale_dip_f32(scale.apply(13.0), state.dpi),
                    1, // Bold
                    accent_col,
                    &prefix_rect,
                    0, // Sinistra
                    1,
                );

                draw_string_aligned(
                    graphics,
                    &value,
                    "Segoe UI",
                    scale_dip_f32(scale.apply(22.0), state.dpi),
                    1, // Bold
                    to_gdiplus_argb(state.palette.display.text_x, 255),
                    &val_rect,
                    2, // Destra
                    1,
                );
            } else {
                draw_string_aligned(
                    graphics,
                    prefix,
                    "Segoe UI",
                    scale_dip_f32(scale.apply(13.0), state.dpi),
                    0,
                    to_gdiplus_argb(state.palette.display.text_secondary, 255),
                    &prefix_rect,
                    0, // Sinistra
                    1,
                );

                draw_string_aligned(
                    graphics,
                    &value,
                    "Segoe UI",
                    scale_dip_f32(scale.apply(22.0), state.dpi),
                    0,
                    to_gdiplus_argb(state.palette.display.text_secondary, 255),
                    &val_rect,
                    2, // Destra
                    1,
                );
            }
        }

        if !sep_pen.is_null() {
            let _ = GdipDeletePen(sep_pen);
        }
    }

    unsafe fn draw_keys_gdiplus(graphics: *mut c_void, state: &AppState) {
        let scale = state.scale;
        let keys = interactive_keys_for_view_scaled(
            state.controller.view_mode,
            state.controller.engine.angle_mode(),
            scale,
        );
        let win_h_f64 = window_height_for_view(state.controller.view_mode, scale);
        let bit_display_val = bit_value_for_display(&state.controller);

        for key in &keys {
            let x_dip = key.spec.x;
            let y_dip = win_h_f64 - key.spec.y - key.spec.height;
            let w_dip = key.spec.width;
            let h_dip = key.spec.height;

            let x = scale_dip_f32(x_dip, state.dpi);
            let y = scale_dip_f32(y_dip, state.dpi);
            let w = scale_dip_f32(w_dip, state.dpi);
            let h = scale_dip_f32(h_dip, state.dpi);

            let is_pressed = state.pressed_key_id.as_deref() == Some(key.id);

            let is_active = match key.role {
                KeyRole::Second => state.controller.is_second,
                KeyRole::ProgrammerBase => {
                    if let Action::SetBase(b) = key.primary_action {
                        state.controller.engine.base() == b
                    } else {
                        false
                    }
                }
                KeyRole::ProgrammerBit => {
                    if let Action::ToggleBit(bit) = key.primary_action {
                        match bit_display_val {
                            Some(val) => ((val >> bit) & 1) == 1,
                            None => false,
                        }
                    } else {
                        false
                    }
                }
                _ => false,
            };

            let v_state = if is_active {
                KeyVisualState::Active
            } else {
                KeyVisualState::Rest
            };

            let style = role_style(key.role, state.palette.appearance, v_state);
            let corner_radius = corner_radius_for_role(key.role);
            let r = scale_dip_f32(scale.apply(corner_radius as f64), state.dpi);

            let bg_color = if is_pressed {
                to_gdiplus_argb(style.pressed_background, 255)
            } else {
                to_gdiplus_argb(style.background, 255)
            };

            let border_col = style.border.map(|b| to_gdiplus_argb(b, 255));
            let border_w = scale_dip_f32(scale.apply(style.border_width as f64), state.dpi);

            // Disegna il rettangolo arrotondato del tasto
            fill_and_stroke_rounded_rect(graphics, x, y, w, h, r, bg_color, border_col, border_w);

            // Disegna etichetta (singola o doppia)
            if key.role == KeyRole::ProgrammerBit {
                // Tasto bit singolo: "1" se attivo, "0" se a riposo
                let bit_label = if is_active { "1" } else { "0" };
                let text_col = if is_active {
                    0xFFFFFFFF
                } else {
                    to_gdiplus_argb(style.text, 255)
                };
                let rect = RectF {
                    x,
                    y,
                    width: w,
                    height: h,
                };
                draw_string_aligned(
                    graphics,
                    bit_label,
                    "Segoe UI",
                    scale_dip_f32(scale.apply(8.0), state.dpi),
                    0,
                    text_col,
                    &rect,
                    1, // Centro
                    1, // Centro
                );
            } else if let Some(sec_text) = key.secondary_label {
                // Tasto bivalente a due livelli (scientifici + tastierino 1/π, 2/e, ⌫/CLX)
                // Livello superiore: funzione secondaria (più piccola, del colore del ruolo)
                let sec_color = if state.controller.is_second {
                    to_gdiplus_argb(DUAL_LABEL_TOP_ACTIVE, 255)
                } else {
                    to_gdiplus_argb(
                        style.secondary_text.unwrap_or(DUAL_LABEL_TOP_DARK_REST),
                        255,
                    )
                };
                let sec_font_name = font_for_text(sec_text);
                let sec_font_size = scale_dip_f32(scale.apply(13.0), state.dpi);
                let sec_style = if state.controller.is_second { 1 } else { 0 };
                let sec_rect = RectF {
                    x,
                    y: y + scale_dip_f32(scale.apply(3.0), state.dpi),
                    width: w,
                    height: h * 0.42,
                };
                draw_string_aligned(
                    graphics,
                    sec_text,
                    sec_font_name,
                    sec_font_size,
                    sec_style,
                    sec_color,
                    &sec_rect,
                    1,
                    1,
                );

                // Livello inferiore: funzione primaria
                let prim_text = key.spec.title;
                let prim_color = if state.controller.is_second {
                    to_gdiplus_argb(state.palette.display.text_secondary, 255)
                } else {
                    to_gdiplus_argb(style.text, 255)
                };
                let prim_font_name = font_for_text(prim_text);
                let prim_font_size = scale_dip_f32(scale.apply(20.0), state.dpi);
                let prim_rect = RectF {
                    x,
                    y: y + h * 0.38,
                    width: w,
                    height: h * 0.58,
                };
                draw_string_aligned(
                    graphics,
                    prim_text,
                    prim_font_name,
                    prim_font_size,
                    0,
                    prim_color,
                    &prim_rect,
                    1,
                    1,
                );
            } else {
                // Tasto standard a singola etichetta
                let text = key.spec.title;
                let font_name = font_for_text(text);
                let font_size = if key.role == KeyRole::Angle {
                    scale_dip_f32(scale.apply(9.5), state.dpi)
                } else {
                    scale_dip_f32(key.spec.font_size, state.dpi)
                };
                let is_bold = key.role == KeyRole::Operator
                    || key.role == KeyRole::Second
                    || key.spec.title == "enter"
                    || key.spec.title == "Enter"
                    || key.role == KeyRole::Angle;
                let font_style = if is_bold { 1 } else { 0 };
                let text_color = if key.role == KeyRole::Angle
                    && state.controller.view_mode != ViewMode::Scientific
                {
                    to_gdiplus_argb(style.secondary_text.unwrap_or(style.text), 255)
                } else {
                    to_gdiplus_argb(style.text, 255)
                };
                let rect = RectF {
                    x,
                    y,
                    width: w,
                    height: h,
                };
                draw_string_aligned(
                    graphics, text, font_name, font_size, font_style, text_color, &rect, 1, 1,
                );
            }
        }
    }

    // =========================================================================
    // CREAZIONE FINESTRA E CICLO DEI MESSAGGI
    // =========================================================================

    unsafe fn build_menu_bar(hwnd: HWND, state: &AppState) -> HMENU {
        unsafe {
            let menu_bar = CreateMenu().unwrap_or_default();

            // 1. Menu Modifica
            let menu_edit = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(menu_edit, MF_STRING, IDM_EDIT_UNDO, w!("Annulla\tCtrl+Z"));
            let _ = AppendMenuW(menu_edit, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu_edit, MF_STRING, IDM_EDIT_COPY, w!("Copia X\tCtrl+C"));
            let _ = AppendMenuW(
                menu_edit,
                MF_STRING,
                IDM_EDIT_PASTE,
                w!("Incolla in X\tCtrl+V"),
            );
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_edit.0 as usize, w!("&Modifica"));

            // 2. Menu Vista
            let menu_view = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(
                menu_view,
                MF_STRING,
                IDM_VIEW_STANDARD,
                w!("Standard\tCtrl+1"),
            );
            let _ = AppendMenuW(
                menu_view,
                MF_STRING,
                IDM_VIEW_SCIENTIFIC,
                w!("Scientifica\tCtrl+2"),
            );
            let _ = AppendMenuW(
                menu_view,
                MF_STRING,
                IDM_VIEW_PROGRAMMER,
                w!("Programmatore\tCtrl+3"),
            );
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_view.0 as usize, w!("&Vista"));

            // 3. Menu Angolo
            let menu_angle = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(
                menu_angle,
                MF_STRING,
                IDM_ANGLE_DEG,
                w!("Gradi (Deg)\tAlt+A"),
            );
            let _ = AppendMenuW(menu_angle, MF_STRING, IDM_ANGLE_RAD, w!("Radianti (Rad)"));
            let _ = AppendMenuW(
                menu_angle,
                MF_STRING,
                IDM_ANGLE_GRAD,
                w!("Gradi centesimali (Grad)"),
            );
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_angle.0 as usize, w!("A&ngolo"));

            // 4. Menu Formato
            let menu_format = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(
                menu_format,
                MF_STRING,
                IDM_FORMAT_NORM,
                w!("Normale (Norm)"),
            );
            let _ = AppendMenuW(menu_format, MF_STRING, IDM_FORMAT_FIX, w!("Fisso (Fix)"));
            let _ = AppendMenuW(
                menu_format,
                MF_STRING,
                IDM_FORMAT_SCI,
                w!("Scientifico (Sci)"),
            );
            let _ = AppendMenuW(
                menu_format,
                MF_STRING,
                IDM_FORMAT_ENG,
                w!("Ingegneristico (Eng)"),
            );
            let _ = AppendMenuW(
                menu_format,
                MF_STRING,
                IDM_FORMAT_FRAC,
                w!("Frazione (Frac)"),
            );

            let menu_den = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(menu_den, MF_STRING, IDM_DENOMINATOR_10, w!("Massimo 10"));
            let _ = AppendMenuW(menu_den, MF_STRING, IDM_DENOMINATOR_100, w!("Massimo 100"));
            let _ = AppendMenuW(
                menu_den,
                MF_STRING,
                IDM_DENOMINATOR_1000,
                w!("Massimo 1000"),
            );
            let _ = AppendMenuW(
                menu_den,
                MF_STRING,
                IDM_DENOMINATOR_10000,
                w!("Massimo 10000"),
            );
            let _ = AppendMenuW(
                menu_format,
                MF_POPUP,
                menu_den.0 as usize,
                w!("Denominatore frazioni"),
            );

            let menu_dec = CreatePopupMenu().unwrap_or_default();
            for d in 0..=9 {
                let s = format!("{d} decimali");
                let wide: Vec<u16> = text_to_utf16(&s);
                let _ = AppendMenuW(
                    menu_dec,
                    MF_STRING,
                    IDM_DECIMALS_BASE + d,
                    PCWSTR(wide.as_ptr()),
                );
            }
            let _ = AppendMenuW(menu_format, MF_POPUP, menu_dec.0 as usize, w!("Decimali"));
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_format.0 as usize, w!("&Formato"));

            // 5. Menu Conversioni
            let menu_conv = CreatePopupMenu().unwrap_or_default();
            let conv_specs = build_conversion_menu_spec(rpn_core::rpn_catalog::FAMILIES);
            for fam in &conv_specs {
                let fam_menu = CreatePopupMenu().unwrap_or_default();
                for item in &fam.items {
                    let item_wide = text_to_utf16(&item.label);
                    let _ = AppendMenuW(
                        fam_menu,
                        MF_STRING,
                        IDM_CONV_BASE + item.index as usize,
                        PCWSTR(item_wide.as_ptr()),
                    );
                }
                let fam_wide = text_to_utf16(&fam.family_name);
                let _ = AppendMenuW(
                    menu_conv,
                    MF_POPUP,
                    fam_menu.0 as usize,
                    PCWSTR(fam_wide.as_ptr()),
                );
            }
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_conv.0 as usize, w!("&Conversioni"));

            // 6. Menu Costanti
            let menu_const = CreatePopupMenu().unwrap_or_default();
            let const_specs = build_constant_menu_spec(rpn_core::rpn_catalog::CONSTANTS);
            for item in &const_specs {
                let label_wide = text_to_utf16(&item.label);
                let _ = AppendMenuW(
                    menu_const,
                    MF_STRING,
                    IDM_CONST_BASE + item.index as usize,
                    PCWSTR(label_wide.as_ptr()),
                );
            }
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_const.0 as usize, w!("C&ostanti"));

            // 7. Menu Aspetto
            let menu_appearance = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(
                menu_appearance,
                MF_STRING,
                IDM_APPEARANCE_SYSTEM,
                w!("Sistema\tCtrl+Shift+T"),
            );
            let _ = AppendMenuW(
                menu_appearance,
                MF_STRING,
                IDM_APPEARANCE_LIGHT,
                w!("Chiaro"),
            );
            let _ = AppendMenuW(menu_appearance, MF_STRING, IDM_APPEARANCE_DARK, w!("Scuro"));
            let _ = AppendMenuW(
                menu_bar,
                MF_POPUP,
                menu_appearance.0 as usize,
                w!("&Aspetto"),
            );

            let _ = SetMenu(hwnd, Some(menu_bar));
            sync_menu_checks(menu_bar, state);

            menu_bar
        }
    }

    unsafe fn sync_menu_checks(menu_bar: HMENU, state: &AppState) {
        unsafe {
            if menu_bar.is_invalid() || menu_bar.0.is_null() {
                return;
            }

            // Vista
            let active_view_id = match state.controller.view_mode {
                ViewMode::Standard => IDM_VIEW_STANDARD,
                ViewMode::Scientific => IDM_VIEW_SCIENTIFIC,
                ViewMode::Programmer => IDM_VIEW_PROGRAMMER,
            };
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_VIEW_STANDARD as u32,
                IDM_VIEW_PROGRAMMER as u32,
                active_view_id as u32,
                0,
            );

            // Angolo
            let active_angle_id = match state.controller.engine.angle_mode() {
                AngleMode::Deg => IDM_ANGLE_DEG,
                AngleMode::Rad => IDM_ANGLE_RAD,
                AngleMode::Grad => IDM_ANGLE_GRAD,
            };
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_ANGLE_DEG as u32,
                IDM_ANGLE_GRAD as u32,
                active_angle_id as u32,
                0,
            );

            // Formato
            let style = state.controller.engine.display_style();
            let active_format_id = match style.format {
                DisplayFormat::Norm => IDM_FORMAT_NORM,
                DisplayFormat::Fix => IDM_FORMAT_FIX,
                DisplayFormat::Sci => IDM_FORMAT_SCI,
                DisplayFormat::Eng => IDM_FORMAT_ENG,
                DisplayFormat::Frac => IDM_FORMAT_FRAC,
            };
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_FORMAT_NORM as u32,
                IDM_FORMAT_FRAC as u32,
                active_format_id as u32,
                0,
            );

            // Denominatore
            let active_denominator_id = match style.max_denominator {
                10 => IDM_DENOMINATOR_10,
                100 => IDM_DENOMINATOR_100,
                10000 => IDM_DENOMINATOR_10000,
                _ => IDM_DENOMINATOR_1000,
            };
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_DENOMINATOR_10 as u32,
                IDM_DENOMINATOR_10000 as u32,
                active_denominator_id as u32,
                0,
            );

            // Decimali
            let active_decimals_id = IDM_DECIMALS_BASE + (style.decimals as usize).min(9);
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_DECIMALS_BASE as u32,
                (IDM_DECIMALS_BASE + 9) as u32,
                active_decimals_id as u32,
                0,
            );

            // Aspetto
            let active_appearance_id = match state.appearance_mode {
                AppearanceMode::System => IDM_APPEARANCE_SYSTEM,
                AppearanceMode::Light => IDM_APPEARANCE_LIGHT,
                AppearanceMode::Dark => IDM_APPEARANCE_DARK,
            };
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_APPEARANCE_SYSTEM as u32,
                IDM_APPEARANCE_DARK as u32,
                active_appearance_id as u32,
                0,
            );
        }
    }

    /// Risolve gli operatori del tastierino numerico (VK_ADD, VK_SUBTRACT, VK_MULTIPLY, VK_DIVIDE, VK_DECIMAL).
    /// Questi tasti devono continuare a funzionare sia con NumLock attivo sia spento, e su alcune configurazioni
    /// non producono WM_CHAR. Vengono quindi gestiti direttamente in WM_KEYDOWN.
    fn resolve_keypad_action(vk: u32) -> Option<&'static str> {
        match vk {
            k if k == VK_ADD.0 as u32 => Some("+"),
            k if k == VK_SUBTRACT.0 as u32 => Some("−"),
            k if k == VK_MULTIPLY.0 as u32 => Some("×"),
            k if k == VK_DIVIDE.0 as u32 => Some("÷"),
            k if k == VK_DECIMAL.0 as u32 => Some("."),
            _ => None,
        }
    }

    /// Risolve i tasti di controllo non stampabili (Invio, Backspace, Esc).
    fn resolve_control_action(vk: u32) -> Option<&'static str> {
        match vk {
            k if k == VK_RETURN.0 as u32 => Some("Enter"),
            k if k == VK_BACK.0 as u32 => Some("⌫"),
            k if k == VK_ESCAPE.0 as u32 => Some("Clear"),
            _ => None,
        }
    }

    /// Determina se il tasto produce un carattere stampabile tramite GetKeyboardState e ToUnicodeEx,
    /// con ripiego su MapVirtualKeyW per messaggi sintetici nei test.
    /// Se produce un carattere stampabile, non viene gestito in WM_KEYDOWN ma lasciato interamente a WM_CHAR.
    unsafe fn key_produces_printable_char(vk: u32, lparam: isize) -> bool {
        let mut key_state = [0u8; 256];
        unsafe {
            let _ = GetKeyboardState(&mut key_state);
        }
        let scan_code = ((lparam >> 16) & 0xFF) as u32;
        let mut buf = [0u16; 8];
        let hkl = unsafe { GetKeyboardLayout(0) };
        let len = unsafe { ToUnicodeEx(vk, scan_code, &key_state, &mut buf, 0, Some(hkl)) };
        if len > 0
            && let Some(Ok(ch)) = char::decode_utf16(buf[..len as usize].iter().copied()).next()
        {
            return !ch.is_control();
        }
        let char_code = unsafe { MapVirtualKeyW(vk, MAP_VIRTUAL_KEY_TYPE(2)) };
        if char_code > 0
            && let Some(ch) = char::from_u32(char_code)
        {
            return !ch.is_control();
        }
        false
    }

    unsafe extern "system" fn wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_CREATE => {
                let cs = unsafe {
                    &*(lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW)
                };
                let state_ptr = cs.lpCreateParams as *mut AppState;
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

                    if !state_ptr.is_null() {
                        let state = &mut *state_ptr;
                        let mut token = 0usize;
                        let startup_input = GdiplusStartupInput {
                            gdiplus_version: 1,
                            debug_event_callback: 0,
                            suppress_background_thread: 0,
                            suppress_external_codecs: 0,
                        };
                        let _ = GdiplusStartup(&mut token, &startup_input, std::ptr::null_mut());
                        state.gdiplus_token = token;

                        let window_dpi = get_window_dpi(hwnd);
                        state.update_fonts(window_dpi);
                        state.menu_bar = build_menu_bar(hwnd, state);
                        set_appearance(hwnd, state, state.appearance_mode);
                    }
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let new_dpi = (wparam.0 & 0xFFFF) as u32;
                    state.update_fonts(new_dpi);
                    let prc = unsafe { &*(lparam.0 as *const RECT) };
                    unsafe {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            prc.left,
                            prc.top,
                            prc.right - prc.left,
                            prc.bottom - prc.top,
                            SWP_NOZORDER,
                        );
                        let _ = InvalidateRect(Some(hwnd), None, true);
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let vk = wparam.0 as u32;

                    // Azzera la memoria del tastierino ad ogni nuovo tasto fisico
                    state.last_handled_keypad_vk = None;

                    // Scorciatoie Vista: Ctrl+1, Ctrl+2, Ctrl+3
                    let is_ctrl =
                        unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
                    let is_alt = unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
                    let is_shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };

                    if is_ctrl && !is_alt && !is_shift {
                        match vk {
                            0x31 => {
                                unsafe {
                                    switch_view(hwnd, state, ViewMode::Standard);
                                }
                                return LRESULT(0);
                            }
                            0x32 => {
                                unsafe {
                                    switch_view(hwnd, state, ViewMode::Scientific);
                                }
                                return LRESULT(0);
                            }
                            0x33 => {
                                unsafe {
                                    switch_view(hwnd, state, ViewMode::Programmer);
                                }
                                return LRESULT(0);
                            }
                            0x5A => {
                                // Ctrl+Z
                                state.controller.undo();
                                unsafe {
                                    let _ = InvalidateRect(Some(hwnd), None, false);
                                }
                                return LRESULT(0);
                            }
                            _ => {}
                        }
                    }

                    // Scorciatoia tema: Ctrl+Shift+T
                    if is_ctrl && is_shift && !is_alt && vk == 0x54 {
                        let next_app = match state.appearance_mode {
                            AppearanceMode::System => AppearanceMode::Light,
                            AppearanceMode::Light => AppearanceMode::Dark,
                            AppearanceMode::Dark => AppearanceMode::System,
                        };
                        unsafe {
                            set_appearance(hwnd, state, next_app);
                        }
                        return LRESULT(0);
                    }

                    // Scorciatoie con Alt (funzioni scientifiche ecc.)
                    if is_alt && !is_ctrl {
                        let char_code = unsafe { MapVirtualKeyW(vk, MAP_VIRTUAL_KEY_TYPE(2)) };
                        if char_code > 0
                            && let Some(ch) = char::from_u32(char_code)
                        {
                            let modifiers = KeyModifiers {
                                is_alt: true,
                                is_shift,
                                is_ctrl: false,
                            };
                            if let Some(action) =
                                translate_char_to_action(ch, modifiers, state.controller.view_mode)
                            {
                                state.handle_action(hwnd, action);
                                return LRESULT(0);
                            }
                        }
                    }

                    // Operatori del tastierino numerico (+, -, *, /, .)
                    if let Some(action) = resolve_keypad_action(vk) {
                        state.last_handled_keypad_vk = Some(vk);
                        state.handle_action(hwnd, action);
                        return LRESULT(0);
                    }

                    // Tasti di controllo non stampabili (Invio, Backspace, Esc)
                    if let Some(action) = resolve_control_action(vk) {
                        state.handle_action(hwnd, action);
                        return LRESULT(0);
                    }

                    // Se il tasto produce un carattere stampabile, NON lo gestiamo in WM_KEYDOWN:
                    // lasciamo che TranslateMessage generi WM_CHAR che lo gestirà in un unico posto.
                    if unsafe { key_produces_printable_char(vk, lparam.0) } {
                        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_CHAR => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };

                    // Se il carattere proviene da un operatore del tastierino appena gestito in WM_KEYDOWN, lo scartiamo
                    if state.last_handled_keypad_vk.take().is_some() {
                        return LRESULT(0);
                    }

                    let ch = char::from_u32(wparam.0 as u32).unwrap_or('\0');
                    if !ch.is_control() {
                        let is_alt =
                            unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
                        let is_shift =
                            unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
                        let is_ctrl =
                            unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
                        let modifiers = KeyModifiers {
                            is_alt,
                            is_shift,
                            is_ctrl,
                        };
                        if let Some(action) =
                            translate_char_to_action(ch, modifiers, state.controller.view_mode)
                        {
                            state.handle_action(hwnd, action);
                            return LRESULT(0);
                        }
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_LBUTTONDOWN => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let x_px = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    if let Some(key) = hit_test_pixel_scaled(
                        state.controller.view_mode,
                        state.controller.engine.angle_mode(),
                        state.scale,
                        x_px,
                        y_px,
                        state.dpi,
                    ) {
                        state.pressed_key_id = Some(key.id.to_string());
                        unsafe {
                            let _ = SetCapture(hwnd);
                            // Un lampo ancora acceso dalla battuta precedente non deve
                            // spegnere questo: il timer si annulla alla nuova pressione.
                            let _ = KillTimer(Some(hwnd), KEY_FLASH_TIMER_ID);
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    // Non si consuma lo stato premuto: il tasto resta sul colore «premuto»
                    // per KEY_PRESS_FLASH_MS anche dopo il rilascio (e' il feedback che
                    // sulla macOS il bordo nativo non disegna piu').
                    let pressed_id = state.pressed_key_id.clone();
                    let x_px = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    if let Some(key) = hit_test_pixel_scaled(
                        state.controller.view_mode,
                        state.controller.engine.angle_mode(),
                        state.scale,
                        x_px,
                        y_px,
                        state.dpi,
                    ) && let Some(pid) = pressed_id
                        && pid == key.id
                    {
                        state.execute_key(hwnd, &key);
                    }
                    unsafe {
                        let _ = SetTimer(
                            Some(hwnd),
                            KEY_FLASH_TIMER_ID,
                            KEY_PRESS_FLASH_MS as u32,
                            None,
                        );
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_SIZING => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let rect = unsafe { &mut *(lparam.0 as *mut RECT) };

                    let mut client_rc = RECT::default();
                    let _ = unsafe { GetClientRect(hwnd, &mut client_rc) };
                    let mut win_rc = RECT::default();
                    let _ = unsafe { GetWindowRect(hwnd, &mut win_rc) };

                    let nc_w = (win_rc.right - win_rc.left) - (client_rc.right - client_rc.left);
                    let nc_h = (win_rc.bottom - win_rc.top) - (client_rc.bottom - client_rc.top);

                    let win_w = rect.right - rect.left;
                    let win_h = rect.bottom - rect.top;
                    let proposed_cw = (win_w - nc_w).max(1);
                    let proposed_ch = (win_h - nc_h).max(1);

                    let dpi_factor = dpi_scale_factor(state.dpi);
                    let cw_dip = proposed_cw as f64 / dpi_factor;
                    let ch_dip = proposed_ch as f64 / dpi_factor;
                    let (base_w, base_h) =
                        window_size_for_view(state.controller.view_mode, Scale::ONE);

                    // Aspetto bloccato sulle proporzioni della vista (528:660, 528:780, 528:840)
                    let edge = wparam.0 as u32;
                    let raw_scale = match edge {
                        1 | 2 => cw_dip / base_w,                    // WMSZ_LEFT | WMSZ_RIGHT
                        3 | 6 => ch_dip / base_h,                    // WMSZ_TOP | WMSZ_BOTTOM
                        _ => (cw_dip / base_w).min(ch_dip / base_h), // Angoli
                    };
                    let scale = Scale::new(raw_scale);

                    let target_cw = scale_dip(scale.apply(base_w), state.dpi);
                    let target_ch = scale_dip(scale.apply(base_h), state.dpi);
                    let target_win_w = target_cw + nc_w;
                    let target_win_h = target_ch + nc_h;

                    match edge {
                        1 => {
                            // WMSZ_LEFT
                            rect.left = rect.right - target_win_w;
                            rect.bottom = rect.top + target_win_h;
                        }
                        2 => {
                            // WMSZ_RIGHT
                            rect.right = rect.left + target_win_w;
                            rect.bottom = rect.top + target_win_h;
                        }
                        3 => {
                            // WMSZ_TOP
                            rect.top = rect.bottom - target_win_h;
                            rect.right = rect.left + target_win_w;
                        }
                        4 => {
                            // WMSZ_TOPLEFT
                            rect.left = rect.right - target_win_w;
                            rect.top = rect.bottom - target_win_h;
                        }
                        5 => {
                            // WMSZ_TOPRIGHT
                            rect.right = rect.left + target_win_w;
                            rect.top = rect.bottom - target_win_h;
                        }
                        6 => {
                            // WMSZ_BOTTOM
                            rect.bottom = rect.top + target_win_h;
                            rect.right = rect.left + target_win_w;
                        }
                        7 => {
                            // WMSZ_BOTTOMLEFT
                            rect.left = rect.right - target_win_w;
                            rect.bottom = rect.top + target_win_h;
                        }
                        8 => {
                            // WMSZ_BOTTOMRIGHT
                            rect.right = rect.left + target_win_w;
                            rect.bottom = rect.top + target_win_h;
                        }
                        _ => {}
                    }
                    return LRESULT(1);
                }
                LRESULT(0)
            }
            WM_SIZE => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let cw = (lparam.0 & 0xFFFF) as i16 as i32;
                    let ch = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    if cw > 0 && ch > 0 {
                        state.scale = calculate_scale_from_client_size(
                            state.controller.view_mode,
                            cw,
                            ch,
                            state.dpi,
                        );
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_EXITSIZEMOVE => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    crate::prefs::save_pref_scale(state.scale.factor());
                }
                LRESULT(0)
            }
            WM_TIMER => {
                // Scaduto il lampo: il tasto torna a riposo.
                if wparam.0 == KEY_FLASH_TIMER_ID {
                    let state_ptr =
                        unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                    if !state_ptr.is_null() {
                        let state = unsafe { &mut *state_ptr };
                        state.pressed_key_id = None;
                        unsafe {
                            let _ = KillTimer(Some(hwnd), KEY_FLASH_TIMER_ID);
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    unsafe {
                        handle_command(hwnd, state, id);
                    }
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };

                    let mut client_rc = RECT::default();
                    unsafe {
                        let _ = GetClientRect(hwnd, &mut client_rc);
                    }
                    let width = client_rc.right - client_rc.left;
                    let height = client_rc.bottom - client_rc.top;

                    if width > 0 && height > 0 {
                        unsafe {
                            let mem_dc = CreateCompatibleDC(Some(hdc));
                            let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
                            let old_bmp = SelectObject(mem_dc, mem_bmp.into());

                            render_surface(mem_dc, width, height, state);

                            let _ = BitBlt(hdc, 0, 0, width, height, Some(mem_dc), 0, 0, SRCCOPY);
                            let _ = SelectObject(mem_dc, old_bmp);
                            let _ = DeleteObject(mem_bmp.into());
                            let _ = DeleteDC(mem_dc);
                        }
                    }
                    unsafe {
                        let _ = EndPaint(hwnd, &ps);
                    }
                }
                LRESULT(0)
            }
            WM_PRINTCLIENT => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let hdc = HDC(wparam.0 as *mut c_void);
                    let mut client_rc = RECT::default();
                    unsafe {
                        let _ = GetClientRect(hwnd, &mut client_rc);
                    }
                    let width = client_rc.right - client_rc.left;
                    let height = client_rc.bottom - client_rc.top;
                    if width > 0 && height > 0 {
                        unsafe {
                            render_surface(hdc, width, height, state);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1), // Evita flickering azzerando cancellazione sfondo
            WM_DESTROY => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    if state.gdiplus_token != 0 {
                        unsafe {
                            GdiplusShutdown(state.gdiplus_token);
                        }
                        state.gdiplus_token = 0;
                    }
                }
                unsafe {
                    PostQuitMessage(0);
                }
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    unsafe fn handle_command(hwnd: HWND, state: &mut AppState, id: usize) {
        match id {
            IDM_FILE_EXIT => unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            },
            IDM_VIEW_STANDARD => unsafe {
                switch_view(hwnd, state, ViewMode::Standard);
            },
            IDM_VIEW_SCIENTIFIC => unsafe {
                switch_view(hwnd, state, ViewMode::Scientific);
            },
            IDM_VIEW_PROGRAMMER => unsafe {
                switch_view(hwnd, state, ViewMode::Programmer);
            },
            IDM_APPEARANCE_SYSTEM => unsafe {
                set_appearance(hwnd, state, AppearanceMode::System);
            },
            IDM_APPEARANCE_LIGHT => unsafe {
                set_appearance(hwnd, state, AppearanceMode::Light);
            },
            IDM_APPEARANCE_DARK => unsafe {
                set_appearance(hwnd, state, AppearanceMode::Dark);
            },
            IDM_ANGLE_DEG => {
                state.controller.set_angle_mode(AngleMode::Deg);
                save_pref_angle_mode(AngleMode::Deg);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_ANGLE_RAD => {
                state.controller.set_angle_mode(AngleMode::Rad);
                save_pref_angle_mode(AngleMode::Rad);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_ANGLE_GRAD => {
                state.controller.set_angle_mode(AngleMode::Grad);
                save_pref_angle_mode(AngleMode::Grad);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_FORMAT_NORM => {
                let mut style = state.controller.engine.display_style();
                style.format = DisplayFormat::Norm;
                state.controller.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_FORMAT_FIX => {
                let mut style = state.controller.engine.display_style();
                style.format = DisplayFormat::Fix;
                state.controller.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_FORMAT_SCI => {
                let mut style = state.controller.engine.display_style();
                style.format = DisplayFormat::Sci;
                state.controller.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_FORMAT_ENG => {
                let mut style = state.controller.engine.display_style();
                style.format = DisplayFormat::Eng;
                state.controller.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_FORMAT_FRAC => {
                state
                    .controller
                    .engine
                    .set_display_format(DisplayFormat::Frac);
                save_pref_display_style(state.controller.engine.display_style());
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            den_id if (IDM_DENOMINATOR_10..=IDM_DENOMINATOR_10000).contains(&den_id) => {
                let den = match den_id {
                    IDM_DENOMINATOR_10 => 10,
                    IDM_DENOMINATOR_100 => 100,
                    IDM_DENOMINATOR_10000 => 10000,
                    _ => 1000,
                };
                state.controller.engine.set_max_denominator(den);
                save_pref_display_style(state.controller.engine.display_style());
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            dec_id if (IDM_DECIMALS_BASE..=IDM_DECIMALS_BASE + 9).contains(&dec_id) => {
                let decimals = (dec_id - IDM_DECIMALS_BASE) as u8;
                let mut style = state.controller.engine.display_style();
                style.decimals = decimals;
                state.controller.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_EDIT_UNDO => {
                state.controller.undo();
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            IDM_EDIT_COPY => {}
            IDM_EDIT_PASTE => {}
            conv_id
                if (IDM_CONV_BASE..IDM_CONV_BASE + rpn_core::rpn_catalog::CONVERSIONS.len())
                    .contains(&conv_id) =>
            {
                let index = (conv_id - IDM_CONV_BASE) as u16;
                state.apply_conversion(hwnd, index);
            }
            const_id
                if (IDM_CONST_BASE..IDM_CONST_BASE + rpn_core::rpn_catalog::CONSTANTS.len())
                    .contains(&const_id) =>
            {
                let index = (const_id - IDM_CONST_BASE) as u16;
                state.apply_constant(hwnd, index);
            }
            _ => {}
        }
    }

    unsafe fn toggle_angle_mode(hwnd: HWND, state: &mut AppState) {
        let next_mode = state.controller.toggle_angle_mode();
        save_pref_angle_mode(next_mode);
        unsafe {
            sync_menu_checks(state.menu_bar, state);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    unsafe fn switch_view(hwnd: HWND, state: &mut AppState, new_mode: ViewMode) {
        state.controller.switch_view(new_mode);
        save_pref_view_mode(new_mode);

        let (win_w, win_h) =
            scaled_window_dimensions_for_view_and_scale(new_mode, state.dpi, state.scale);
        let style = WINDOW_STYLE_RPN;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: win_w,
            bottom: win_h,
        };
        unsafe {
            ensure_screen_space_for_window(rc.right - rc.left, rc.bottom - rc.top);
            let _ = AdjustWindowRectEx(
                &mut rc,
                style,
                true,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
            );

            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                rc.right - rc.left,
                rc.bottom - rc.top,
                SWP_NOMOVE | SWP_NOZORDER,
            );
            enforce_client_dimensions(hwnd, win_w, win_h);

            sync_menu_checks(state.menu_bar, state);
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }

    pub unsafe fn set_appearance(hwnd: HWND, state: &mut AppState, mode: AppearanceMode) {
        unsafe {
            state.appearance_mode = mode;
            save_pref_appearance(mode);

            let is_dark = resolve_is_dark(mode);
            apply_uxtheme_and_dwm(hwnd, mode, is_dark);
            state.palette = ThemePalette::new(is_dark);

            if !state.menu_bar.is_invalid() && !state.menu_bar.0.is_null() {
                sync_menu_checks(state.menu_bar, state);
                let _ = DrawMenuBar(hwnd);
            }

            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = UpdateWindow(hwnd);
        }
    }

    fn resolve_is_dark(mode: AppearanceMode) -> bool {
        match mode {
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
            AppearanceMode::System => is_system_in_dark_mode(),
        }
    }

    fn is_system_in_dark_mode() -> bool {
        false
    }

    unsafe fn apply_uxtheme_and_dwm(hwnd: HWND, _mode: AppearanceMode, is_dark: bool) {
        unsafe {
            let dark_val: i32 = if is_dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }

    unsafe fn ensure_screen_space_for_window(needed_w: i32, needed_h: i32) {
        unsafe {
            if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
                type SetProcessDpiAwarenessContextFn =
                    unsafe extern "system" fn(isize) -> windows::core::BOOL;
                if let Some(proc) = GetProcAddress(user32, s!("SetProcessDpiAwarenessContext")) {
                    let func: SetProcessDpiAwarenessContextFn = std::mem::transmute(proc);
                    let _ = func(-4);
                }
            }

            let screen_w = GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN);
            let screen_h = GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CYSCREEN);

            if (screen_w < needed_w || screen_h < needed_h)
                && let Ok(user32) = LoadLibraryW(w!("user32.dll"))
            {
                type SetDisplayConfigFn = unsafe extern "system" fn(
                    u32,
                    *mut c_void,
                    u32,
                    *mut c_void,
                    u32,
                )
                    -> windows::core::HRESULT;
                if let Some(proc) = GetProcAddress(user32, s!("SetDisplayConfig")) {
                    let _func: SetDisplayConfigFn = std::mem::transmute(proc);
                }
            }
        }
    }

    unsafe fn enforce_client_dimensions(hwnd: HWND, target_w: i32, target_h: i32) {
        let mut client_rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut client_rc);
            let cur_w = client_rc.right - client_rc.left;
            let cur_h = client_rc.bottom - client_rc.top;
            if cur_w != target_w || cur_h != target_h {
                let mut win_rc = RECT::default();
                let _ = GetWindowRect(hwnd, &mut win_rc);
                let diff_w = target_w - cur_w;
                let diff_h = target_h - cur_h;
                let needed_ww = (win_rc.right - win_rc.left) + diff_w;
                let needed_wh = (win_rc.bottom - win_rc.top) + diff_h;
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    needed_ww,
                    needed_wh,
                    SWP_NOMOVE | SWP_NOZORDER,
                );
            }
        }
    }

    pub fn create_main_window(prefs: &Preferences) -> Result<HWND> {
        create_main_window_with_scale(prefs, Scale::new(prefs.scale))
    }

    pub fn create_main_window_with_scale(
        prefs: &Preferences,
        initial_scale: Scale,
    ) -> Result<HWND> {
        let _ = init_dpi_awareness();
        let class_name = w!("RPNCalculatorClass");

        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0);
            let state = Box::new(AppState::new_with_scale(prefs, initial_scale));
            let state_ptr = Box::into_raw(state);

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: windows::Win32::UI::WindowsAndMessaging::CS_HREDRAW
                    | windows::Win32::UI::WindowsAndMessaging::CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: windows::Win32::UI::WindowsAndMessaging::HICON(std::ptr::null_mut()),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(std::ptr::null_mut()),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: class_name,
                hIconSm: windows::Win32::UI::WindowsAndMessaging::HICON(std::ptr::null_mut()),
            };
            let _ = RegisterClassExW(&wc);

            let window_title = w!("RPN Calculator");
            let style = WINDOW_STYLE_RPN;

            let system_dpi = get_window_dpi(HWND(std::ptr::null_mut()));
            let (target_w, target_h) = scaled_window_dimensions_for_view_and_scale(
                (*state_ptr).controller.view_mode,
                system_dpi,
                (*state_ptr).scale,
            );

            let mut rc = RECT {
                left: 0,
                top: 0,
                right: target_w,
                bottom: target_h,
            };

            ensure_screen_space_for_window(rc.right - rc.left, rc.bottom - rc.top);
            let _ = AdjustWindowRectEx(
                &mut rc,
                style,
                true,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
            );

            let hwnd = CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                class_name,
                window_title,
                style | WS_VISIBLE,
                windows::Win32::UI::WindowsAndMessaging::CW_USEDEFAULT,
                windows::Win32::UI::WindowsAndMessaging::CW_USEDEFAULT,
                rc.right - rc.left,
                rc.bottom - rc.top,
                None,
                None,
                Some(instance),
                Some(state_ptr as *mut c_void),
            )?;

            enforce_client_dimensions(hwnd, target_w, target_h);

            let actual_dpi = get_window_dpi(hwnd);
            if actual_dpi != system_dpi {
                (*state_ptr).update_fonts(actual_dpi);
                let (scaled_w, scaled_h) = scaled_window_dimensions_for_view_and_scale(
                    (*state_ptr).controller.view_mode,
                    actual_dpi,
                    (*state_ptr).scale,
                );
                let mut rc2 = RECT {
                    left: 0,
                    top: 0,
                    right: scaled_w,
                    bottom: scaled_h,
                };
                ensure_screen_space_for_window(rc2.right - rc2.left, rc2.bottom - rc2.top);
                let _ = AdjustWindowRectEx(
                    &mut rc2,
                    style,
                    true,
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                );
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    rc2.right - rc2.left,
                    rc2.bottom - rc2.top,
                    SWP_NOMOVE | SWP_NOZORDER,
                );
                enforce_client_dimensions(hwnd, scaled_w, scaled_h);
            }

            Ok(hwnd)
        }
    }

    // =========================================================================
    // CATTURA SCREENSHOT PNG (WIC)
    // =========================================================================

    pub unsafe fn dump_window_to_png(hwnd: HWND, output_path: &Path) -> Result<()> {
        let _com = crate::verify::ComScope::new()
            .map_err(|_| windows::core::Error::from_hresult(E_FAIL))?;

        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = UpdateWindow(hwnd);

            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            std::thread::sleep(std::time::Duration::from_millis(60));
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let mut rc = RECT::default();
            GetWindowRect(hwnd, &mut rc)?;
            let width = rc.right - rc.left;
            let height = rc.bottom - rc.top;

            if width <= 0 || height <= 0 {
                return Err(windows::core::Error::from_hresult(E_FAIL));
            }

            let hdc_screen = GetDC(None);
            let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
            let hbmp = CreateCompatibleBitmap(hdc_screen, width, height);
            let old_bmp = SelectObject(hdc_mem, hbmp.into());

            let res = PrintWindow(hwnd, hdc_mem, 0x2); // PW_RENDERFULLCONTENT

            if !res.as_bool() {
                let _ = BitBlt(
                    hdc_mem,
                    0,
                    0,
                    width,
                    height,
                    Some(hdc_screen),
                    rc.left,
                    rc.top,
                    SRCCOPY | CAPTUREBLT,
                );
            }

            // Fallback se PrintWindow ha restituito un'immagine uniforme
            let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            let is_dark = if !state_ptr.is_null() {
                (*state_ptr).palette.is_dark
            } else {
                false
            };

            let mut sample_count = 0usize;
            let mut uniform = true;
            let first_pixel =
                windows::Win32::Graphics::Gdi::GetPixel(hdc_mem, width / 2, height / 2);
            for sy in (height / 4)..(height * 3 / 4) {
                if !uniform {
                    break;
                }
                for sx in (width / 4)..(width * 3 / 4) {
                    let p = windows::Win32::Graphics::Gdi::GetPixel(hdc_mem, sx, sy);
                    if p != first_pixel {
                        uniform = false;
                        break;
                    }
                    sample_count += 1;
                    if sample_count > 500 {
                        break;
                    }
                }
            }

            if uniform {
                let _ = BitBlt(
                    hdc_mem,
                    0,
                    0,
                    width,
                    height,
                    Some(hdc_screen),
                    rc.left,
                    rc.top,
                    SRCCOPY | CAPTUREBLT,
                );
            }

            let _ = is_dark; // Tracciato per coerenza tema

            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let wic_bitmap = factory.CreateBitmapFromHBITMAP(
                hbmp,
                windows::Win32::Graphics::Gdi::HPALETTE(std::ptr::null_mut()),
                WICBitmapIgnoreAlpha,
            )?;

            let output_wide = text_to_utf16(&output_path.to_string_lossy());
            let wic_stream = factory.CreateStream()?;
            wic_stream.InitializeFromFilename(PCWSTR(output_wide.as_ptr()), 0x40000000)?; // GENERIC_WRITE

            let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&wic_stream, WICBitmapEncoderNoCache)?;

            let mut frame = None;
            let mut props = None;
            encoder.CreateNewFrame(&mut frame, &mut props)?;
            if let Some(frame) = frame {
                frame.Initialize(None)?;
                frame.SetSize(width as u32, height as u32)?;
                frame.WriteSource(&wic_bitmap, std::ptr::null())?;
                frame.Commit()?;
            }
            encoder.Commit()?;

            let _ = SelectObject(hdc_mem, old_bmp);
            let _ = DeleteObject(hbmp.into());
            let _ = DeleteDC(hdc_mem);
            let _ = ReleaseDC(None, hdc_screen);

            Ok(())
        }
    }
}
