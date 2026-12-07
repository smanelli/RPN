//! Interfaccia grafica nativa Win32 basata su `windows-rs`.
//!
//! Realizza la finestra principale della calcolatrice RPN con:
//! - Finestra nativa Win32 (classe registrata a mano, frame di sistema, messaggio loop);
//! - Pulsanti nativi Win32 (classe BUTTON);
//! - Pulsanti owner-drawn (BS_OWNERDRAW) per gli slot scientifici a doppia funzione;
//! - Display con le 4 righe (T, Z, Y, X), contatore STACK: n e indicatore di formato;
//! - Menu nativo (Vista, Angolo, Formato numerico con decimali, Modifica);
//! - Cattura della finestra e codifica PNG tramite WIC (Windows Imaging Component).

#[cfg(windows)]
pub mod win {
    use std::ffi::c_void;
    use std::path::Path;

    use rpn_core::{AngleMode, Base, Command, DisplayFormat, Engine, Op, Value};
    use rpn_layout::*;
    use windows::Win32::Foundation::{
        COLORREF, E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CAPTUREBLT, COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_GRAYTEXT,
        COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWFRAME, COLOR_WINDOWTEXT,
        CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DT_CENTER,
        DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
        DrawTextW, EndPaint, FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, FW_BOLD,
        FW_NORMAL, FillRect, GetDC, GetSysColor, GetSysColorBrush, HBRUSH, HDC, HFONT,
        InvalidateRect, PAINTSTRUCT, ROP_CODE, ReleaseDC, SRCCOPY, SelectObject, SetBkMode,
        SetTextColor, TRANSPARENT, UpdateWindow,
    };
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatPng, IWICImagingFactory,
        WICBitmapEncoderNoCache, WICBitmapIgnoreAlpha,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        EnableWindow, GetKeyState, GetKeyboardState, MAP_VIRTUAL_KEY_TYPE, MapVirtualKeyW,
        ToUnicode, VK_ADD, VK_BACK, VK_CONTROL, VK_DECIMAL, VK_DIVIDE, VK_ESCAPE, VK_MENU,
        VK_MULTIPLY, VK_NUMPAD0, VK_NUMPAD9, VK_RETURN, VK_SHIFT, VK_SUBTRACT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AdjustWindowRectEx, AppendMenuW, BS_OWNERDRAW, BS_PUSHBUTTON, BringWindowToTop, CS_HREDRAW,
        CS_VREDRAW, CheckMenuRadioItem, CreateMenu, CreatePopupMenu, CreateWindowExW,
        DefWindowProcW, DestroyWindow, DispatchMessageW, DrawMenuBar, GWLP_USERDATA, GetClientRect,
        GetWindowLongPtrW, GetWindowRect, HMENU, IDC_ARROW, LoadCursorW, MF_POPUP, MF_SEPARATOR,
        MF_STRING, MSG, PM_REMOVE, PeekMessageW, PostQuitMessage, RegisterClassExW, SW_HIDE,
        SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetForegroundWindow,
        SetMenu, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage,
        WINDOW_STYLE, WM_CHAR, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORDLG,
        WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_KEYDOWN,
        WM_PAINT, WM_SETFONT, WM_SYSKEYDOWN, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
        WS_CLIPSIBLINGS, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    };
    use windows::core::{PCSTR, PCWSTR, Result, s, w};

    // Dichiarazione FFI con collegamento a user32.dll e uxtheme.dll
    windows::core::link!("user32.dll" "system" fn PrintWindow(hwnd: HWND, hdcblt: HDC, nflags: u32) -> windows::core::BOOL);
    windows::core::link!("uxtheme.dll" "system" fn SetWindowTheme(hwnd: HWND, pszsubappname: PCWSTR, pszsubidlist: PCWSTR) -> windows::core::HRESULT);

    use crate::prefs::{
        AppearanceMode, Preferences, save_pref_angle_mode, save_pref_appearance,
        save_pref_display_style, save_pref_programmer_base, save_pref_view_mode,
    };
    use crate::spec::{
        DISPLAY_ROW_PREFIXES, KeyModifiers, PendingOutcome, PendingState, compute_display_rows,
        scale_dip, scaled_window_dimensions_for_view, to_win_x_dpi, to_win_y_dpi,
        translate_char_to_action,
    };

    /// Livello di consapevolezza DPI attivato per il processo.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DpiAwarenessLevel {
        Unaware = 0,
        System = 1,
        PerMonitor = 2,
        PerMonitorV2 = 3,
    }

    /// Dichiara la consapevolezza DPI del processo prima della creazione della finestra.
    /// Ordine di fallback dichiarato nel resoconto:
    /// 1. SetProcessDpiAwarenessContext con DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 (-4) [Win10 1703+]
    /// 2. SetProcessDpiAwareness con PROCESS_PER_MONITOR_DPI_AWARE (2) [Win8.1 / Shcore.dll]
    /// 3. SetProcessDPIAware [Windows Vista+ / user32.dll]
    pub fn init_dpi_awareness() -> DpiAwarenessLevel {
        unsafe {
            // 1. Prova SetProcessDpiAwarenessContext (user32.dll)
            if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
                type SetContextFn = unsafe extern "system" fn(isize) -> windows::core::BOOL;
                if let Some(proc) = GetProcAddress(user32, s!("SetProcessDpiAwarenessContext")) {
                    let func: SetContextFn = std::mem::transmute(proc);
                    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
                    if func(-4).as_bool() {
                        return DpiAwarenessLevel::PerMonitorV2;
                    }
                }
            }

            // 2. Ripiego 1: SetProcessDpiAwareness (shcore.dll)
            if let Ok(shcore) = LoadLibraryW(w!("shcore.dll")) {
                type SetDpiFn = unsafe extern "system" fn(i32) -> windows::core::HRESULT;
                if let Some(proc) = GetProcAddress(shcore, s!("SetProcessDpiAwareness")) {
                    let func: SetDpiFn = std::mem::transmute(proc);
                    // PROCESS_PER_MONITOR_DPI_AWARE = 2
                    if func(2).is_ok() {
                        return DpiAwarenessLevel::PerMonitor;
                    }
                }
            }

            // 3. Ripiego 2: SetProcessDPIAware (user32.dll)
            if let Ok(user32) = LoadLibraryW(w!("user32.dll")) {
                type SetDpiAwareFn = unsafe extern "system" fn() -> windows::core::BOOL;
                if let Some(proc) = GetProcAddress(user32, s!("SetProcessDPIAware")) {
                    let func: SetDpiAwareFn = std::mem::transmute(proc);
                    if func().as_bool() {
                        return DpiAwarenessLevel::System;
                    }
                }
            }
        }
        DpiAwarenessLevel::Unaware
    }

    /// Interroga la consapevolezza DPI effettiva del processo corrente.
    /// Restituisce (valore_numerico, descrizione).
    pub fn query_dpi_awareness() -> (u32, &'static str) {
        unsafe {
            if let Ok(shcore) = LoadLibraryW(w!("shcore.dll")) {
                type GetAwarenessFn =
                    unsafe extern "system" fn(isize, *mut i32) -> windows::core::HRESULT;
                if let Some(proc) = GetProcAddress(shcore, s!("GetProcessDpiAwareness")) {
                    let func: GetAwarenessFn = std::mem::transmute(proc);
                    let mut val: i32 = 0;
                    if func(0, &mut val).is_ok() {
                        let desc = match val {
                            0 => "0 (Unaware)",
                            1 => "1 (System DPI Aware)",
                            2 => "2 (Per-Monitor DPI Aware)",
                            _ => "Sconosciuto",
                        };
                        return (val as u32, desc);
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

    /// Legge il DPI della finestra tramite GetDpiForWindow (con ripiego a GetDpiForSystem o 96).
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

    /// Stile standard della finestra dell'applicazione RPN:
    /// include `WS_CAPTION` per consentire ad `AdjustWindowRectEx` di calcolare correttamente
    /// la cornice (bordi, barra del titolo e menu) affinché l'area cliente coincida esattamente
    /// con la dimensione richiesta dalla tavola di layout `rpn-layout`.
    pub const WINDOW_STYLE_RPN: WINDOW_STYLE = WINDOW_STYLE(
        WS_OVERLAPPED.0
            | WS_CAPTION.0
            | WS_SYSMENU.0
            | WS_MINIMIZEBOX.0
            | WS_CLIPCHILDREN.0
            | WS_CLIPSIBLINGS.0,
    );

    // ID comandi di menu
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

    #[repr(i32)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[allow(dead_code)]
    pub enum PreferredAppMode {
        Default = 0,
        AllowDark = 1,
        ForceDark = 2,
        ForceLight = 3,
        Max = 4,
    }

    /// Rileva se il sistema operativo Windows è impostato in tema scuro tramite uxtheme.dll.
    pub unsafe fn is_system_dark_mode() -> bool {
        unsafe {
            let uxtheme = LoadLibraryW(w!("uxtheme.dll")).unwrap_or_default();
            if !uxtheme.is_invalid() {
                // Ordinale 132: ShouldAppsUseDarkMode
                if let Some(proc) = GetProcAddress(uxtheme, PCSTR(132 as *const u8)) {
                    let should_dark: unsafe extern "system" fn() -> windows::core::BOOL =
                        std::mem::transmute(proc);
                    return should_dark().as_bool();
                }
            }
            false
        }
    }

    /// Risolve se il tema effettivo deve essere scuro in base all'aspetto selezionato.
    pub fn resolve_is_dark(mode: AppearanceMode) -> bool {
        match mode {
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
            AppearanceMode::System => unsafe { is_system_dark_mode() },
        }
    }

    /// Tavolozza dinamica dei colori e pennelli per tema chiaro e scuro.
    #[derive(Debug, Clone)]
    pub struct ThemePalette {
        pub is_dark: bool,
        pub brush_window: HBRUSH,
        pub brush_display: HBRUSH,
        pub brush_display_border: HBRUSH,
        pub color_display_text_x: COLORREF,
        pub color_display_text_other: COLORREF,
        pub color_display_indicator: COLORREF,
        pub brush_button_face: HBRUSH,
        pub brush_button_border: HBRUSH,
        pub color_button_primary: COLORREF,
        pub color_button_secondary: COLORREF,
        pub color_button_secondary_active: COLORREF,
    }

    impl ThemePalette {
        pub fn new(is_dark: bool) -> Self {
            if is_dark {
                // Colori tema scuro (#1e1e1e)
                let brush_window = unsafe { CreateSolidBrush(COLORREF(0x001E1E1E)) };
                let brush_display = unsafe { CreateSolidBrush(COLORREF(0x001E1E1E)) };
                let brush_display_border = unsafe { CreateSolidBrush(COLORREF(0x003A3838)) };
                let color_display_text_x = COLORREF(0x00FFFFFF);
                let color_display_text_other = COLORREF(0x00938E8E);
                let color_display_indicator = COLORREF(0x002B94F5);
                let brush_button_face = unsafe { CreateSolidBrush(COLORREF(0x003C3A3A)) };
                let brush_button_border = unsafe { CreateSolidBrush(COLORREF(0x00555555)) };
                let color_button_primary = COLORREF(0x00FFFFFF);
                let color_button_secondary = COLORREF(0x00938E8E);
                let color_button_secondary_active = COLORREF(0x002B94F5);

                Self {
                    is_dark: true,
                    brush_window,
                    brush_display,
                    brush_display_border,
                    color_display_text_x,
                    color_display_text_other,
                    color_display_indicator,
                    brush_button_face,
                    brush_button_border,
                    color_button_primary,
                    color_button_secondary,
                    color_button_secondary_active,
                }
            } else {
                // Colori tema chiaro standard Win32
                let brush_window = unsafe { GetSysColorBrush(COLOR_BTNFACE) };
                let brush_display = unsafe { GetSysColorBrush(COLOR_WINDOW) };
                let brush_display_border = unsafe { GetSysColorBrush(COLOR_WINDOWFRAME) };
                let color_display_text_x = unsafe { COLORREF(GetSysColor(COLOR_WINDOWTEXT)) };
                let color_display_text_other = unsafe { COLORREF(GetSysColor(COLOR_GRAYTEXT)) };
                let color_display_indicator = COLORREF(0x002B94F5);
                let brush_button_face = unsafe { GetSysColorBrush(COLOR_BTNFACE) };
                let brush_button_border = unsafe { GetSysColorBrush(COLOR_WINDOWFRAME) };
                let color_button_primary = unsafe { COLORREF(GetSysColor(COLOR_BTNTEXT)) };
                let color_button_secondary = unsafe { COLORREF(GetSysColor(COLOR_GRAYTEXT)) };
                let color_button_secondary_active = COLORREF(0x002B94F5);

                Self {
                    is_dark: false,
                    brush_window,
                    brush_display,
                    brush_display_border,
                    color_display_text_x,
                    color_display_text_other,
                    color_display_indicator,
                    brush_button_face,
                    brush_button_border,
                    color_button_primary,
                    color_button_secondary,
                    color_button_secondary_active,
                }
            }
        }

        pub unsafe fn cleanup(&self) {
            if self.is_dark {
                unsafe {
                    let _ = DeleteObject(self.brush_window.into());
                    let _ = DeleteObject(self.brush_display.into());
                    let _ = DeleteObject(self.brush_display_border.into());
                    let _ = DeleteObject(self.brush_button_face.into());
                    let _ = DeleteObject(self.brush_button_border.into());
                }
            }
        }
    }

    // Base ID per controlli pulsante
    pub const IDC_BUTTON_BASE: usize = 2000;
    pub const IDC_SCI_SLOT_BASE: usize = 3000; // 3000..3011 per i 12 slot scientifici
    pub const IDC_HEX_BASE: usize = 4000; // 4000..4005 per A-F
    pub const IDC_BIT_OP_BASE: usize = 5000; // 5000..5008 per operazioni bit
    pub const IDC_BASE_BTN_BASE: usize = 6000; // 6000..6003 per HEX, DEC, OCT, BIN
    pub const IDC_BIT_BTN_BASE: usize = 7000; // 7000..7063 per i 64 bit

    pub const IDC_BTN_TOGGLE: usize = 8001;
    pub const IDC_BTN_SECOND: usize = 8002;

    /// Informazioni associate a un controllo pulsante.
    #[derive(Debug, Clone)]
    #[allow(dead_code)]
    pub struct ButtonItem {
        pub hwnd: HWND,
        pub id: usize,
        pub title: &'static str,
        pub action_str: &'static str,
        pub secondary_label: Option<&'static str>,
        pub secondary_action_str: Option<&'static str>,
        pub spec: ButtonSpec,
    }

    /// Stato interno del controller applicativo Win32.
    pub struct AppState {
        pub engine: Engine,
        pub buffer: String,
        pub pending: PendingState,
        pub view_mode: ViewMode,
        pub appearance_mode: AppearanceMode,
        pub palette: ThemePalette,
        pub is_second: bool,
        pub buttons: Vec<ButtonItem>,
        pub sci_buttons: [HWND; 12],
        pub hex_buttons: [HWND; 6],
        pub bit_op_buttons: [HWND; 9],
        pub base_buttons: [HWND; 4],
        pub bit_buttons: [HWND; 64],
        pub btn_toggle: HWND,
        pub btn_second: HWND,
        pub menu_bar: HMENU,
        pub font_normal: HFONT,
        pub font_bold: HFONT,
        pub font_small: HFONT,
        pub font_display_large: HFONT,
        pub font_display_mid: HFONT,
        pub font_display_small: HFONT,
        pub font_symbol_bold: HFONT,
        pub font_symbol_normal: HFONT,
        #[allow(dead_code)]
        pub brush_bg: HBRUSH,
        #[allow(dead_code)]
        pub brush_display: HBRUSH,
        pub brush_orange: HBRUSH,
        pub dpi: u32,
        pub last_handled_keydown_vk: Option<u32>,
    }

    impl AppState {
        pub fn new(prefs: &Preferences) -> Self {
            let mut engine = Engine::new();
            engine.set_angle_mode(prefs.angle_mode);
            engine.set_base(prefs.programmer_base);
            engine.set_display_style(prefs.display_style);

            let font_normal = unsafe { create_font("Segoe UI", 16, FW_NORMAL.0 as i32) };
            let font_bold = unsafe { create_font("Segoe UI", 16, FW_BOLD.0 as i32) };
            let font_small = unsafe { create_font("Segoe UI", 12, FW_NORMAL.0 as i32) };
            let font_display_large = unsafe { create_font("Segoe UI", 24, FW_BOLD.0 as i32) };
            let font_display_mid = unsafe { create_font("Segoe UI", 14, FW_NORMAL.0 as i32) };
            let font_display_small = unsafe { create_font("Segoe UI", 11, FW_NORMAL.0 as i32) };
            let font_symbol_bold = unsafe { create_font("Segoe UI Symbol", 16, FW_BOLD.0 as i32) };
            let font_symbol_normal =
                unsafe { create_font("Segoe UI Symbol", 16, FW_NORMAL.0 as i32) };

            let brush_bg = unsafe { GetSysColorBrush(COLOR_BTNFACE) };
            let brush_display = unsafe { GetSysColorBrush(COLOR_WINDOW) };
            let brush_orange = unsafe { CreateSolidBrush(COLORREF(0x002B94F5)) }; // arancio #F5942B in BGR

            let appearance_mode = prefs.appearance;
            let is_dark = resolve_is_dark(appearance_mode);
            let palette = ThemePalette::new(is_dark);

            Self {
                engine,
                buffer: String::new(),
                pending: PendingState::None,
                view_mode: prefs.view_mode,
                appearance_mode,
                palette,
                is_second: false,
                buttons: Vec::new(),
                sci_buttons: [HWND::default(); 12],
                hex_buttons: [HWND::default(); 6],
                bit_op_buttons: [HWND::default(); 9],
                base_buttons: [HWND::default(); 4],
                bit_buttons: [HWND::default(); 64],
                btn_toggle: HWND::default(),
                btn_second: HWND::default(),
                menu_bar: HMENU::default(),
                font_normal,
                font_bold,
                font_small,
                font_display_large,
                font_display_mid,
                font_display_small,
                font_symbol_bold,
                font_symbol_normal,
                brush_bg,
                brush_display,
                brush_orange,
                dpi: 96,
                last_handled_keydown_vk: None,
            }
        }

        pub fn update_fonts(&mut self, dpi: u32) {
            self.dpi = dpi;
            unsafe {
                let _ = DeleteObject(self.font_normal.into());
                let _ = DeleteObject(self.font_bold.into());
                let _ = DeleteObject(self.font_small.into());
                let _ = DeleteObject(self.font_display_large.into());
                let _ = DeleteObject(self.font_display_mid.into());
                let _ = DeleteObject(self.font_display_small.into());
                let _ = DeleteObject(self.font_symbol_bold.into());
                let _ = DeleteObject(self.font_symbol_normal.into());

                self.font_normal =
                    create_font("Segoe UI", scale_dip(16.0, dpi), FW_NORMAL.0 as i32);
                self.font_bold = create_font("Segoe UI", scale_dip(16.0, dpi), FW_BOLD.0 as i32);
                self.font_small = create_font("Segoe UI", scale_dip(12.0, dpi), FW_NORMAL.0 as i32);
                self.font_display_large =
                    create_font("Segoe UI", scale_dip(24.0, dpi), FW_BOLD.0 as i32);
                self.font_display_mid =
                    create_font("Segoe UI", scale_dip(14.0, dpi), FW_NORMAL.0 as i32);
                self.font_display_small =
                    create_font("Segoe UI", scale_dip(11.0, dpi), FW_NORMAL.0 as i32);
                self.font_symbol_bold =
                    create_font("Segoe UI Symbol", scale_dip(16.0, dpi), FW_BOLD.0 as i32);
                self.font_symbol_normal =
                    create_font("Segoe UI Symbol", scale_dip(16.0, dpi), FW_NORMAL.0 as i32);
            }
        }

        pub fn handle_action(&mut self, hwnd: HWND, action_str: &str) {
            // 1. Se siamo in attesa (STO, STO+op o RCL), gestisci l'esito della macchina a stati
            if let Some((outcome, next_state)) = self.pending.handle_key(action_str) {
                self.pending = next_state;
                match outcome {
                    PendingOutcome::Execute(cmd) => {
                        let _ = self.engine.apply_command(cmd);
                    }
                    PendingOutcome::CancelAndClear => {
                        self.engine.clear();
                        self.buffer.clear();
                    }
                    PendingOutcome::CancelAndIgnore | PendingOutcome::Continue => {}
                }
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
                return;
            }

            // 2. Azioni standard a riposo
            match action_str {
                "1" => {
                    if self.is_second {
                        self.push_number();
                        let _ = self.engine.apply(Op::Pi);
                        self.is_second = false;
                        self.sync_dual_labels();
                    } else {
                        self.buffer.push('1');
                    }
                }
                "2" => {
                    if self.is_second {
                        self.push_number();
                        let _ = self.engine.apply(Op::E);
                        self.is_second = false;
                        self.sync_dual_labels();
                    } else {
                        self.buffer.push('2');
                    }
                }
                "0" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "A" | "B" | "D" | "E" | "F"
                | "," | "." => {
                    self.buffer.push_str(action_str);
                }
                "C_hex" => {
                    self.buffer.push('C');
                }
                "enter" | "Enter" | "ENTER↑" => {
                    self.push_number();
                    let _ = self.engine.apply(Op::Enter);
                }
                "C" => {
                    self.engine.clear();
                    self.buffer.clear();
                }
                "⌫" | "Backspace" => {
                    if self.is_second {
                        self.buffer.clear();
                        let _ = self.engine.apply(Op::ClearX);
                        self.is_second = false;
                        self.sync_dual_labels();
                    } else if !self.buffer.is_empty() {
                        self.buffer.pop();
                    } else {
                        let _ = self.engine.apply(Op::ClearX);
                    }
                }
                "CLX" | "clx" | "CLx" => {
                    self.buffer.clear();
                    let _ = self.engine.apply(Op::ClearX);
                }
                "+/−" | "+/-" | "n" => {
                    if !self.buffer.is_empty() {
                        if self.buffer.starts_with('-') {
                            self.buffer.remove(0);
                        } else {
                            self.buffer.insert(0, '-');
                        }
                    } else {
                        let _ = self.engine.apply(Op::Neg);
                    }
                }
                "STO" => {
                    self.push_number();
                    self.pending = PendingState::Store;
                }
                "RCL" => {
                    self.push_number();
                    self.pending = PendingState::Recall;
                }
                "2º" => {
                    self.is_second = !self.is_second;
                    self.sync_dual_labels();
                }
                "x⇄y" | "swap" => {
                    self.push_number();
                    let _ = self.engine.apply(Op::Swap);
                }
                "LSTx" | "lastx" => {
                    self.push_number();
                    let _ = self.engine.apply(Op::LastX);
                }
                "drop" => {
                    self.push_number();
                    let _ = self.engine.apply(Op::Drop);
                }
                _ => {
                    if let Some(op) = action_to_op(action_str) {
                        self.push_number();
                        let _ = self.engine.apply(op);
                    }
                }
            }

            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
        }

        pub fn apply_conversion(&mut self, hwnd: HWND, index: u16) {
            self.pending = PendingState::None;
            self.push_number();
            let _ = self.engine.apply(Op::Conv(index));
            if !hwnd.is_invalid() {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
        }

        pub fn apply_constant(&mut self, hwnd: HWND, index: u16) {
            self.pending = PendingState::None;
            self.push_number();
            let _ = self.engine.apply(Op::Const(index));
            if !hwnd.is_invalid() {
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
        }

        fn push_number(&mut self) {
            if !self.buffer.is_empty() {
                let normalized = self.buffer.replace(',', ".");
                let _ = self.engine.eval_line(&normalized);
                self.buffer.clear();
            }
        }

        fn sync_dual_labels(&self) {
            unsafe {
                for btn in &self.sci_buttons {
                    let _ = InvalidateRect(Some(*btn), None, true);
                }
                for btn_item in &self.buttons {
                    if btn_item.secondary_label.is_some() {
                        let _ = InvalidateRect(Some(btn_item.hwnd), None, true);
                    }
                }
            }
        }
    }

    unsafe fn create_font(name: &str, height: i32, weight: i32) -> HFONT {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        let mut name_wide: Vec<u16> = OsStr::new(name).encode_wide().collect();
        name_wide.push(0);

        unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                windows::Win32::Graphics::Gdi::FONT_CHARSET(0),
                FONT_OUTPUT_PRECISION(0),
                FONT_CLIP_PRECISION(0),
                FONT_QUALITY(0),
                0,
                PCWSTR(name_wide.as_ptr()),
            )
        }
    }

    /// Crea e visualizza la finestra principale Win32 con consapevolezza DPI e dimensioni scalate.
    pub fn create_main_window(prefs: &Preferences) -> Result<HWND> {
        // Inizializza la consapevolezza DPI prima di qualsiasi operazione sulle finestre
        let _ = init_dpi_awareness();

        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);

            let class_name = w!("RPNCalculatorWin32");
            let wnd_class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: windows::Win32::UI::WindowsAndMessaging::HICON::default(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: class_name,
                hIconSm: windows::Win32::UI::WindowsAndMessaging::HICON::default(),
            };

            let _ = RegisterClassExW(&wnd_class);

            let initial_dpi = get_window_dpi(HWND(std::ptr::null_mut()));
            let (win_w, win_h) = scaled_window_dimensions_for_view(prefs.view_mode, initial_dpi);
            let style = WINDOW_STYLE_RPN;
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: win_w,
                bottom: win_h,
            };
            let _ = AdjustWindowRectEx(
                &mut rc,
                style,
                true,
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
            );

            ensure_screen_space_for_window(rc.right - rc.left, rc.bottom - rc.top);

            let mut app_state = Box::new(AppState::new(prefs));
            app_state.dpi = initial_dpi;
            let app_state_ptr = Box::into_raw(app_state);

            let hwnd = CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                class_name,
                w!("RPN"),
                style,
                0,
                0,
                rc.right - rc.left,
                rc.bottom - rc.top,
                None,
                None,
                Some(instance),
                Some(app_state_ptr as *const c_void),
            )?;

            let final_dpi = get_window_dpi(hwnd);
            let (target_w, target_h) =
                scaled_window_dimensions_for_view(prefs.view_mode, final_dpi);
            enforce_client_dimensions(hwnd, target_w, target_h);

            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = UpdateWindow(hwnd);

            Ok(hwnd)
        }
    }

    /// Assicura che la risoluzione dello schermo sia sufficiente a contenere la finestra
    /// senza che il DWM o Windows ne tronchino le dimensioni (es. in ambienti CI headless).
    unsafe fn ensure_screen_space_for_window(required_width: i32, required_height: i32) {
        use windows::Win32::Graphics::Gdi::{
            CDS_TYPE, ChangeDisplaySettingsW, DEVMODEW, DM_PELSHEIGHT, DM_PELSWIDTH,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        if screen_w < required_width || screen_h < required_height {
            let devmode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                dmPelsWidth: 1920,
                dmPelsHeight: 1080,
                dmFields: DM_PELSWIDTH | DM_PELSHEIGHT,
                ..Default::default()
            };
            unsafe {
                let _ = ChangeDisplaySettingsW(Some(&devmode), CDS_TYPE(0));
            }
        }
    }

    /// Verifica e corregge le dimensioni del frame della finestra per garantire che l'area cliente
    /// corrisponda esattamente a (target_w, target_h), compensando differenze di menu bar o bordi.
    unsafe fn enforce_client_dimensions(hwnd: HWND, target_w: i32, target_h: i32) {
        unsafe {
            let mut client_rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut client_rc);
            let cur_cw = client_rc.right - client_rc.left;
            let cur_ch = client_rc.bottom - client_rc.top;
            if cur_cw != target_w || cur_ch != target_h {
                let mut win_rc = RECT::default();
                let _ = GetWindowRect(hwnd, &mut win_rc);
                let cur_ww = win_rc.right - win_rc.left;
                let cur_wh = win_rc.bottom - win_rc.top;
                let needed_ww = cur_ww + (target_w - cur_cw);
                let needed_wh = cur_wh + (target_h - cur_ch);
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

    /// Costruisce la barra dei menu Win32 nativa.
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
            let _ = AppendMenuW(menu_angle, MF_STRING, IDM_ANGLE_DEG, w!("Gradi (Deg)"));
            let _ = AppendMenuW(menu_angle, MF_STRING, IDM_ANGLE_RAD, w!("Radianti (Rad)"));
            let _ = AppendMenuW(
                menu_angle,
                MF_STRING,
                IDM_ANGLE_GRAD,
                w!("Gradi centesimali (Grad)"),
            );
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_angle.0 as usize, w!("&Angolo"));

            // 4. Menu Formato numerico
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
            let _ = AppendMenuW(menu_format, MF_SEPARATOR, 0, PCWSTR::null());

            // Sottomenu denominatore massimo
            let menu_denominators = CreatePopupMenu().unwrap_or_default();
            let _ = AppendMenuW(menu_denominators, MF_STRING, IDM_DENOMINATOR_10, w!("10"));
            let _ = AppendMenuW(menu_denominators, MF_STRING, IDM_DENOMINATOR_100, w!("100"));
            let _ = AppendMenuW(
                menu_denominators,
                MF_STRING,
                IDM_DENOMINATOR_1000,
                w!("1000"),
            );
            let _ = AppendMenuW(
                menu_denominators,
                MF_STRING,
                IDM_DENOMINATOR_10000,
                w!("10000"),
            );
            let _ = AppendMenuW(
                menu_format,
                MF_POPUP,
                menu_denominators.0 as usize,
                w!("Denominatore massimo"),
            );

            // Sottomenu decimali 0..9
            let menu_decimals = CreatePopupMenu().unwrap_or_default();
            let decimal_labels = [
                w!("0"),
                w!("1"),
                w!("2"),
                w!("3"),
                w!("4"),
                w!("5"),
                w!("6"),
                w!("7"),
                w!("8"),
                w!("9"),
            ];
            for (idx, label) in decimal_labels.iter().enumerate() {
                let _ = AppendMenuW(menu_decimals, MF_STRING, IDM_DECIMALS_BASE + idx, *label);
            }
            let _ = AppendMenuW(
                menu_format,
                MF_POPUP,
                menu_decimals.0 as usize,
                w!("Decimali"),
            );
            let _ = AppendMenuW(menu_bar, MF_POPUP, menu_format.0 as usize, w!("&Formato"));

            // 5. Menu Conversioni
            let menu_conv = CreatePopupMenu().unwrap_or_default();
            let conv_specs =
                crate::spec::build_conversion_menu_spec(rpn_core::rpn_catalog::FAMILIES);
            for fam in &conv_specs {
                let fam_menu = CreatePopupMenu().unwrap_or_default();
                for item in &fam.items {
                    let label_wide: Vec<u16> = item
                        .label
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    let _ = AppendMenuW(
                        fam_menu,
                        MF_STRING,
                        IDM_CONV_BASE + item.index as usize,
                        PCWSTR(label_wide.as_ptr()),
                    );
                }
                let fam_wide: Vec<u16> = fam
                    .family_name
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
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
            let const_specs =
                crate::spec::build_constant_menu_spec(rpn_core::rpn_catalog::CONSTANTS);
            for item in &const_specs {
                let label_wide: Vec<u16> = item
                    .label
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect();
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

    /// Sincronizza i segni di spunta nei menu con lo stato corrente.
    unsafe fn sync_menu_checks(menu_bar: HMENU, state: &AppState) {
        unsafe {
            // Spunta Vista
            let active_view_id = match state.view_mode {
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

            // Spunta Angolo
            let active_angle_id = match state.engine.angle_mode() {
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

            // Spunta Formato
            let style = state.engine.display_style();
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

            // Spunta Denominatore massimo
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

            // Spunta Decimali
            let active_decimals_id = IDM_DECIMALS_BASE + (style.decimals as usize).min(9);
            let _ = CheckMenuRadioItem(
                menu_bar,
                IDM_DECIMALS_BASE as u32,
                (IDM_DECIMALS_BASE + 9) as u32,
                active_decimals_id as u32,
                0,
            );

            // Spunta Aspetto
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

            let _ = DrawMenuBar(state.btn_toggle);
        }
    }

    /// Risolve un evento da tastiera (WM_KEYDOWN / WM_SYSKEYDOWN) in un'azione canonica.
    unsafe fn resolve_keyboard_action(
        vk: u32,
        lparam: isize,
        view_mode: ViewMode,
    ) -> Option<&'static str> {
        let is_alt = unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
        let is_shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
        let is_ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
        let modifiers = KeyModifiers {
            is_alt,
            is_shift,
            is_ctrl,
        };

        // 1. Tasti di controllo diretti
        if vk == VK_RETURN.0 as u32 {
            return Some("enter");
        }
        if vk == VK_BACK.0 as u32 {
            return Some("⌫");
        }
        if vk == VK_ESCAPE.0 as u32 {
            return Some("C");
        }
        if vk == VK_ADD.0 as u32 {
            return Some("+");
        }
        if vk == VK_SUBTRACT.0 as u32 {
            return Some("−");
        }
        if vk == VK_MULTIPLY.0 as u32 {
            return Some("×");
        }
        if vk == VK_DIVIDE.0 as u32 {
            return Some("÷");
        }
        if vk == VK_DECIMAL.0 as u32 {
            return Some(".");
        }
        if (VK_NUMPAD0.0 as u32..=VK_NUMPAD9.0 as u32).contains(&vk) {
            let digit = (b'0' + (vk - VK_NUMPAD0.0 as u32) as u8) as char;
            return translate_char_to_action(digit, modifiers, view_mode);
        }

        // 2. Se è premuto Alt (Option): usa MapVirtualKeyW per estrarre il carattere ASCII di base
        if is_alt {
            let char_code = unsafe { MapVirtualKeyW(vk, MAP_VIRTUAL_KEY_TYPE(2)) };
            if char_code > 0
                && let Some(ch) = char::from_u32(char_code)
            {
                return translate_char_to_action(ch, modifiers, view_mode);
            }
        }

        // 3. Traduzione tramite ToUnicode con lo stato della tastiera corrente
        let mut key_state = [0u8; 256];
        unsafe {
            let _ = GetKeyboardState(&mut key_state);
        }
        let scan_code = ((lparam >> 16) & 0xFF) as u32;
        let mut buf = [0u16; 8];
        let len = unsafe { ToUnicode(vk, scan_code, Some(&key_state), &mut buf, 0) };
        if len > 0
            && let Some(Ok(ch)) = char::decode_utf16(buf[..len as usize].iter().copied()).next()
        {
            return translate_char_to_action(ch, modifiers, view_mode);
        }

        // 4. Ripiego tramite MapVirtualKeyW (es. nei test sintetici dove GetKeyboardState è vuoto)
        let char_code = unsafe { MapVirtualKeyW(vk, MAP_VIRTUAL_KEY_TYPE(2)) };
        if char_code > 0
            && let Some(ch) = char::from_u32(char_code)
        {
            let effective_ch = if is_shift {
                match ch {
                    '1' => '!',
                    '5' => '%',
                    _ => ch,
                }
            } else {
                ch.to_ascii_lowercase()
            };
            return translate_char_to_action(effective_ch, modifiers, view_mode);
        }

        None
    }

    /// Procedura principale dei messaggi per la finestra Win32.
    pub unsafe extern "system" fn wnd_proc(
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
                        let window_dpi = get_window_dpi(hwnd);
                        state.update_fonts(window_dpi);
                        state.menu_bar = build_menu_bar(hwnd, state);
                        init_child_controls(hwnd, state);
                        sync_view_controls(hwnd, state);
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
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                        let (tw, th) = scaled_window_dimensions_for_view(state.view_mode, new_dpi);
                        enforce_client_dimensions(hwnd, tw, th);
                        sync_view_controls(hwnd, state);
                        let _ = InvalidateRect(Some(hwnd), None, true);
                    }
                    return LRESULT(0);
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let vk = wparam.0 as u32;
                    if let Some(action) =
                        unsafe { resolve_keyboard_action(vk, lparam.0, state.view_mode) }
                    {
                        state.last_handled_keydown_vk = Some(vk);
                        state.handle_action(hwnd, action);
                        return LRESULT(0);
                    } else if state.pending != PendingState::None {
                        state.pending = PendingState::None;
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, true);
                        }
                        return LRESULT(0);
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_CHAR => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    if state.last_handled_keydown_vk.take().is_some() {
                        return LRESULT(0);
                    }
                    let char_code = wparam.0 as u32;
                    if let Some(ch) = char::from_u32(char_code) {
                        let is_shift =
                            (unsafe { GetKeyState(VK_SHIFT.0 as i32) } as u16 & 0x8000) != 0;
                        let is_ctrl =
                            (unsafe { GetKeyState(VK_CONTROL.0 as i32) } as u16 & 0x8000) != 0;
                        let modifiers = KeyModifiers {
                            is_alt: false,
                            is_shift,
                            is_ctrl,
                        };
                        if let Some(action) =
                            translate_char_to_action(ch, modifiers, state.view_mode)
                        {
                            state.handle_action(hwnd, action);
                            return LRESULT(0);
                        } else if state.pending != PendingState::None {
                            state.pending = PendingState::None;
                            unsafe {
                                let _ = InvalidateRect(Some(hwnd), None, true);
                            }
                            return LRESULT(0);
                        }
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_COMMAND => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if state_ptr.is_null() {
                    return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                }
                let state = unsafe { &mut *state_ptr };
                let id = wparam.0 & 0xFFFF;

                unsafe {
                    handle_command(hwnd, state, id);
                }
                LRESULT(0)
            }
            WM_DRAWITEM => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let dis = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                    if dis.CtlID >= IDC_SCI_SLOT_BASE as u32
                        && dis.CtlID < (IDC_SCI_SLOT_BASE + 12) as u32
                    {
                        let slot_idx = (dis.CtlID - IDC_SCI_SLOT_BASE as u32) as usize;
                        let slot = &SCI_SLOTS[slot_idx];
                        unsafe {
                            draw_dual_label_button(
                                dis,
                                state,
                                slot.level1_title,
                                slot.level2_title,
                            );
                        }
                        return LRESULT(1);
                    }
                    if let Some(btn_item) =
                        state.buttons.iter().find(|b| b.id == dis.CtlID as usize)
                    {
                        if let Some(sec_label) = btn_item.secondary_label {
                            unsafe {
                                draw_dual_label_button(dis, state, btn_item.title, sec_label);
                            }
                        } else {
                            unsafe {
                                draw_single_label_button(dis, state, btn_item.title);
                            }
                        }
                        return LRESULT(1);
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_PAINT => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let mut ps = PAINTSTRUCT::default();
                    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                    unsafe {
                        let mut client_rc = RECT::default();
                        let _ = GetClientRect(hwnd, &mut client_rc);
                        let _ = FillRect(hdc, &client_rc, state.palette.brush_window);
                        paint_display(hwnd, hdc, state);
                        let _ = EndPaint(hwnd, &ps);
                    }
                    return LRESULT(0);
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_ERASEBKGND => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let hdc = HDC(wparam.0 as *mut _);
                    let mut client_rc = RECT::default();
                    unsafe {
                        let _ = GetClientRect(hwnd, &mut client_rc);
                        let _ = FillRect(hdc, &client_rc, state.palette.brush_window);
                    }
                    return LRESULT(1);
                }
                LRESULT(1)
            }
            WM_CTLCOLORBTN | WM_CTLCOLORSTATIC | WM_CTLCOLORDLG => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let hdc = HDC(wparam.0 as *mut _);
                    unsafe {
                        SetBkMode(hdc, TRANSPARENT);
                        if state.palette.is_dark {
                            SetTextColor(hdc, state.palette.color_button_primary);
                            return LRESULT(state.palette.brush_button_face.0 as isize);
                        } else {
                            return LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize);
                        }
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_DESTROY => {
                let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };
                if !state_ptr.is_null() {
                    let state = unsafe { Box::from_raw(state_ptr) };
                    unsafe {
                        let _ = DeleteObject(state.font_normal.into());
                        let _ = DeleteObject(state.font_bold.into());
                        let _ = DeleteObject(state.font_small.into());
                        let _ = DeleteObject(state.font_display_large.into());
                        let _ = DeleteObject(state.font_display_mid.into());
                        let _ = DeleteObject(state.font_display_small.into());
                        let _ = DeleteObject(state.font_symbol_bold.into());
                        let _ = DeleteObject(state.font_symbol_normal.into());
                        let _ = DeleteObject(state.brush_orange.into());
                        state.palette.cleanup();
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

    /// Inizializza i pulsanti nativi figli della finestra.
    unsafe fn init_child_controls(hwnd: HWND, state: &mut AppState) {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        let instance = unsafe { HINSTANCE(GetModuleHandleW(None).unwrap_or_default().0) };
        let (_, win_h) = scaled_window_dimensions_for_view(state.view_mode, state.dpi);

        // 1. Tasti scientifici (12 slot owner-drawn)
        for i in 0..12 {
            let slot = &SCI_SLOTS[i];
            let x = to_win_x_dpi(slot.x, state.dpi);
            let y = to_win_y_dpi(win_h, slot.y, 76.0, state.dpi);
            let w = scale_dip(76.0, state.dpi);
            let h = scale_dip(76.0, state.dpi);
            let id = IDC_SCI_SLOT_BASE + i;

            let btn = unsafe {
                CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    PCWSTR::null(),
                    WINDOW_STYLE(WS_CHILD.0 | BS_OWNERDRAW as u32 | WS_TABSTOP.0),
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut c_void)),
                    Some(instance),
                    None,
                )
                .unwrap_or_default()
            };

            state.sci_buttons[i] = btn;
        }

        // 2. Tasti esadecimali A-F (Programmatore)
        let hex_specs = hex_button_specs();
        for (i, spec) in hex_specs.iter().enumerate() {
            let x = to_win_x_dpi(spec.x, state.dpi);
            let y = to_win_y_dpi(win_h, spec.y, spec.height, state.dpi);
            let w = scale_dip(spec.width, state.dpi);
            let h = scale_dip(spec.height, state.dpi);
            let id = IDC_HEX_BASE + i;
            let mut title_wide: Vec<u16> = OsStr::new(spec.title).encode_wide().collect();
            title_wide.push(0);

            let btn = unsafe {
                CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    PCWSTR(title_wide.as_ptr()),
                    WINDOW_STYLE(WS_CHILD.0 | BS_PUSHBUTTON as u32 | WS_TABSTOP.0),
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut c_void)),
                    Some(instance),
                    None,
                )
                .unwrap_or_default()
            };
            unsafe {
                let _ = SendMessageW(
                    btn,
                    WM_SETFONT,
                    Some(WPARAM(state.font_bold.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            state.hex_buttons[i] = btn;
        }

        // 3. Tasti operazioni bit (Programmatore)
        let bit_op_specs = bit_op_button_specs();
        for (i, spec) in bit_op_specs.iter().enumerate() {
            let x = to_win_x_dpi(spec.x, state.dpi);
            let y = to_win_y_dpi(win_h, spec.y, spec.height, state.dpi);
            let w = scale_dip(spec.width, state.dpi);
            let h = scale_dip(spec.height, state.dpi);
            let id = IDC_BIT_OP_BASE + i;
            let mut title_wide: Vec<u16> = OsStr::new(spec.title).encode_wide().collect();
            title_wide.push(0);

            let btn = unsafe {
                CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    PCWSTR(title_wide.as_ptr()),
                    WINDOW_STYLE(WS_CHILD.0 | BS_PUSHBUTTON as u32 | WS_TABSTOP.0),
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut c_void)),
                    Some(instance),
                    None,
                )
                .unwrap_or_default()
            };
            unsafe {
                let _ = SendMessageW(
                    btn,
                    WM_SETFONT,
                    Some(WPARAM(state.font_small.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            state.bit_op_buttons[i] = btn;
        }

        // 4. Tasti basi HEX, DEC, OCT, BIN (Programmatore)
        let base_specs = base_button_specs();
        for (i, spec) in base_specs.iter().enumerate() {
            let x = to_win_x_dpi(spec.x, state.dpi);
            let y = to_win_y_dpi(win_h, spec.y, spec.height, state.dpi);
            let w = scale_dip(spec.width, state.dpi);
            let h = scale_dip(spec.height, state.dpi);
            let id = IDC_BASE_BTN_BASE + i;
            let mut title_wide: Vec<u16> = OsStr::new(spec.title).encode_wide().collect();
            title_wide.push(0);

            let btn = unsafe {
                CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    PCWSTR(title_wide.as_ptr()),
                    WINDOW_STYLE(WS_CHILD.0 | BS_PUSHBUTTON as u32 | WS_TABSTOP.0),
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut c_void)),
                    Some(instance),
                    None,
                )
                .unwrap_or_default()
            };
            unsafe {
                let _ = SendMessageW(
                    btn,
                    WM_SETFONT,
                    Some(WPARAM(state.font_small.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            state.base_buttons[i] = btn;
        }

        // 5. Riga 64 bit (Programmatore)
        let bit_specs = bit_row_specs();
        for (i, spec) in bit_specs.iter().enumerate() {
            let x = to_win_x_dpi(spec.x, state.dpi);
            let y = to_win_y_dpi(win_h, spec.y, spec.height, state.dpi);
            let w = scale_dip(spec.width, state.dpi);
            let h = scale_dip(spec.height, state.dpi);
            let id = IDC_BIT_BTN_BASE + i;

            let btn = unsafe {
                CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    w!("0"),
                    WINDOW_STYLE(WS_CHILD.0 | BS_PUSHBUTTON as u32),
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut c_void)),
                    Some(instance),
                    None,
                )
                .unwrap_or_default()
            };
            unsafe {
                let _ = SendMessageW(
                    btn,
                    WM_SETFONT,
                    Some(WPARAM(state.font_small.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            state.bit_buttons[i] = btn;
        }

        // 6. Commutatore vista (Std/Sci/Prog)
        let toggle_spec = toggle_button_spec(state.view_mode);
        let toggle_x = to_win_x_dpi(toggle_spec.x, state.dpi);
        let toggle_y = to_win_y_dpi(win_h, toggle_spec.y, toggle_spec.height, state.dpi);
        let toggle_w = scale_dip(toggle_spec.width, state.dpi);
        let toggle_h = scale_dip(toggle_spec.height, state.dpi);
        let mut toggle_title_wide: Vec<u16> = OsStr::new(toggle_spec.title).encode_wide().collect();
        toggle_title_wide.push(0);

        let btn_toggle = unsafe {
            CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                w!("BUTTON"),
                PCWSTR(toggle_title_wide.as_ptr()),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | BS_PUSHBUTTON as u32 | WS_TABSTOP.0),
                toggle_x,
                toggle_y,
                toggle_w,
                toggle_h,
                Some(hwnd),
                Some(HMENU(IDC_BTN_TOGGLE as *mut c_void)),
                Some(instance),
                None,
            )
            .unwrap_or_default()
        };
        unsafe {
            let _ = SendMessageW(
                btn_toggle,
                WM_SETFONT,
                Some(WPARAM(state.font_small.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        state.btn_toggle = btn_toggle;

        // 7. Commutatore 2º funzione
        let second_spec = second_button_spec_for_mode(state.view_mode);
        let second_x = to_win_x_dpi(second_spec.x, state.dpi);
        let second_y = to_win_y_dpi(win_h, second_spec.y, second_spec.height, state.dpi);
        let second_w = scale_dip(second_spec.width, state.dpi);
        let second_h = scale_dip(second_spec.height, state.dpi);
        let btn_second = unsafe {
            CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                w!("BUTTON"),
                w!("2º"),
                WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | BS_PUSHBUTTON as u32 | WS_TABSTOP.0),
                second_x,
                second_y,
                second_w,
                second_h,
                Some(hwnd),
                Some(HMENU(IDC_BTN_SECOND as *mut c_void)),
                Some(instance),
                None,
            )
            .unwrap_or_default()
        };
        unsafe {
            let _ = SendMessageW(
                btn_second,
                WM_SETFONT,
                Some(WPARAM(state.font_small.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        state.btn_second = btn_second;

        // 8. Tastierino (25 tasti in base) e Capsule (5 tasti)
        let keypad_standard = keypad_button_specs(false);
        let capsules = capsule_button_specs(false);
        let mut all_specs = Vec::new();
        all_specs.extend(keypad_standard);
        all_specs.extend(capsules);

        for (i, spec) in all_specs.iter().enumerate() {
            let x = to_win_x_dpi(spec.x, state.dpi);
            let y = to_win_y_dpi(win_h, spec.y, spec.height, state.dpi);
            let w = scale_dip(spec.width, state.dpi);
            let h = scale_dip(spec.height, state.dpi);
            let id = IDC_BUTTON_BASE + i;

            // Giro della tavola condivisa: cerca se il tasto ha una seconda funzione
            let (sec_label, sec_action) = crate::spec::button_dual_info_for_title(spec.title);

            // Tasto bivalente, tema scuro o glifo '⌫' (per Segoe UI Symbol): owner-drawn
            let (style, title_text) = if sec_label.is_some()
                || state.palette.is_dark
                || spec.title.contains('⌫')
            {
                (
                    WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | BS_OWNERDRAW as u32 | WS_TABSTOP.0),
                    "",
                )
            } else {
                (
                    WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | BS_PUSHBUTTON as u32 | WS_TABSTOP.0),
                    spec.title,
                )
            };

            let mut title_wide: Vec<u16> = OsStr::new(title_text).encode_wide().collect();
            title_wide.push(0);

            let btn = unsafe {
                CreateWindowExW(
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                    w!("BUTTON"),
                    PCWSTR(title_wide.as_ptr()),
                    style,
                    x,
                    y,
                    w,
                    h,
                    Some(hwnd),
                    Some(HMENU(id as *mut c_void)),
                    Some(instance),
                    None,
                )
                .unwrap_or_default()
            };

            let font = if spec.height > 40.0 {
                state.font_normal
            } else {
                state.font_small
            };
            unsafe {
                let _ = SendMessageW(
                    btn,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }

            let action_str = key_to_action(spec.title).unwrap_or(spec.title);
            state.buttons.push(ButtonItem {
                hwnd: btn,
                id,
                title: spec.title,
                action_str,
                secondary_label: sec_label,
                secondary_action_str: sec_action,
                spec: *spec,
            });
        }
    }

    /// Sincronizza posizioni e visibilità dei controlli in base alla vista attiva.
    unsafe fn sync_view_controls(hwnd: HWND, state: &mut AppState) {
        let (_, win_h) = scaled_window_dimensions_for_view(state.view_mode, state.dpi);

        unsafe {
            // Aggiorna titolo del pulsante toggle
            let toggle_spec = toggle_button_spec(state.view_mode);
            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            let mut toggle_title: Vec<u16> = OsStr::new(toggle_spec.title).encode_wide().collect();
            toggle_title.push(0);
            let _ = SetWindowTextW(state.btn_toggle, PCWSTR(toggle_title.as_ptr()));
            let _ = SetWindowPos(
                state.btn_toggle,
                None,
                to_win_x_dpi(toggle_spec.x, state.dpi),
                to_win_y_dpi(win_h, toggle_spec.y, toggle_spec.height, state.dpi),
                scale_dip(toggle_spec.width, state.dpi),
                scale_dip(toggle_spec.height, state.dpi),
                SWP_NOZORDER,
            );

            // Aggiorna posizione pulsante 2º
            let second_spec = second_button_spec_for_mode(state.view_mode);
            let show_second = state.view_mode != ViewMode::Programmer;
            let _ = SetWindowPos(
                state.btn_second,
                None,
                to_win_x_dpi(second_spec.x, state.dpi),
                to_win_y_dpi(win_h, second_spec.y, second_spec.height, state.dpi),
                scale_dip(second_spec.width, state.dpi),
                scale_dip(second_spec.height, state.dpi),
                SWP_NOZORDER,
            );
            let _ = ShowWindow(
                state.btn_second,
                if show_second { SW_SHOW } else { SW_HIDE },
            );

            // Tasti scientifici: visibili solo in modalità Scientifica
            let show_sci = state.view_mode == ViewMode::Scientific;
            for (i, btn) in state.sci_buttons.iter().enumerate() {
                let slot = &SCI_SLOTS[i];
                let _ = SetWindowPos(
                    *btn,
                    None,
                    to_win_x_dpi(slot.x, state.dpi),
                    to_win_y_dpi(win_h, slot.y, 76.0, state.dpi),
                    scale_dip(76.0, state.dpi),
                    scale_dip(76.0, state.dpi),
                    SWP_NOZORDER,
                );
                let _ = ShowWindow(*btn, if show_sci { SW_SHOW } else { SW_HIDE });
            }

            // Tasti programmatore: visibili solo in modalità Programmatore
            let show_prog = state.view_mode == ViewMode::Programmer;
            for (i, btn) in state.hex_buttons.iter().enumerate() {
                let spec = &hex_button_specs()[i];
                let _ = SetWindowPos(
                    *btn,
                    None,
                    to_win_x_dpi(spec.x, state.dpi),
                    to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                    scale_dip(spec.width, state.dpi),
                    scale_dip(spec.height, state.dpi),
                    SWP_NOZORDER,
                );
                let _ = ShowWindow(*btn, if show_prog { SW_SHOW } else { SW_HIDE });
            }
            for (i, btn) in state.bit_op_buttons.iter().enumerate() {
                let spec = &bit_op_button_specs()[i];
                let _ = SetWindowPos(
                    *btn,
                    None,
                    to_win_x_dpi(spec.x, state.dpi),
                    to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                    scale_dip(spec.width, state.dpi),
                    scale_dip(spec.height, state.dpi),
                    SWP_NOZORDER,
                );
                let _ = ShowWindow(*btn, if show_prog { SW_SHOW } else { SW_HIDE });
            }
            for (i, btn) in state.base_buttons.iter().enumerate() {
                let spec = &base_button_specs()[i];
                let _ = SetWindowPos(
                    *btn,
                    None,
                    to_win_x_dpi(spec.x, state.dpi),
                    to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                    scale_dip(spec.width, state.dpi),
                    scale_dip(spec.height, state.dpi),
                    SWP_NOZORDER,
                );
                let _ = ShowWindow(*btn, if show_prog { SW_SHOW } else { SW_HIDE });
            }
            for (i, btn) in state.bit_buttons.iter().enumerate() {
                let spec = &bit_row_specs()[i];
                let _ = SetWindowPos(
                    *btn,
                    None,
                    to_win_x_dpi(spec.x, state.dpi),
                    to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                    scale_dip(spec.width, state.dpi),
                    scale_dip(spec.height, state.dpi),
                    SWP_NOZORDER,
                );
                let _ = ShowWindow(*btn, if show_prog { SW_SHOW } else { SW_HIDE });
            }

            // Sincronizza tastierino (25 tasti in base) e capsule (5 tasti)
            let is_sci_or_prog =
                state.view_mode == ViewMode::Scientific || state.view_mode == ViewMode::Programmer;
            let current_keypad_specs = keypad_button_specs(is_sci_or_prog);
            let current_capsule_specs = capsule_button_specs(is_sci_or_prog);

            // Primi 20 tasti (griglia 4x5 del tastierino)
            for (i, spec) in current_keypad_specs.iter().take(20).enumerate() {
                if let Some(btn) = state.buttons.get(i) {
                    let _ = SetWindowPos(
                        btn.hwnd,
                        None,
                        to_win_x_dpi(spec.x, state.dpi),
                        to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                        scale_dip(spec.width, state.dpi),
                        scale_dip(spec.height, state.dpi),
                        SWP_NOZORDER,
                    );
                    let _ = ShowWindow(btn.hwnd, SW_SHOW);
                }
            }

            // 5ª colonna (indici 20..25): visibile solo in standard
            let show_col5 = state.view_mode == ViewMode::Standard;
            for i in 20..25 {
                if let Some(btn) = state.buttons.get(i) {
                    if show_col5 {
                        let spec = &btn.spec;
                        let _ = SetWindowPos(
                            btn.hwnd,
                            None,
                            to_win_x_dpi(spec.x, state.dpi),
                            to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                            scale_dip(spec.width, state.dpi),
                            scale_dip(spec.height, state.dpi),
                            SWP_NOZORDER,
                        );
                        let _ = ShowWindow(btn.hwnd, SW_SHOW);
                    } else {
                        let _ = ShowWindow(btn.hwnd, SW_HIDE);
                    }
                }
            }

            // 5 capsule (indici 25..30)
            for (c_idx, spec) in current_capsule_specs.iter().enumerate() {
                let btn_idx = 25 + c_idx;
                if let Some(btn) = state.buttons.get(btn_idx) {
                    let _ = SetWindowPos(
                        btn.hwnd,
                        None,
                        to_win_x_dpi(spec.x, state.dpi),
                        to_win_y_dpi(win_h, spec.y, spec.height, state.dpi),
                        scale_dip(spec.width, state.dpi),
                        scale_dip(spec.height, state.dpi),
                        SWP_NOZORDER,
                    );
                    let _ = ShowWindow(btn.hwnd, SW_SHOW);
                }
            }

            // Se in programmatore, sincronizza lo stato dei tasti base e i bit
            if show_prog {
                sync_programmer_controls(state);
            }

            // Ridisegna l'intera finestra
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
    }

    /// Sincronizza lo stato dei controlli specifici della vista programmatore.
    unsafe fn sync_programmer_controls(state: &AppState) {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        let active_base = state.engine.base();
        let is_hex = active_base == Base::Hex;
        for btn in &state.hex_buttons {
            unsafe {
                let _ = EnableWindow(*btn, is_hex);
            }
        }

        // Se c'è un intero sullo stack, rifletti i suoi bit sui 64 pulsanti
        let int_val = match state.engine.top() {
            Some(Value::Int(i)) => i as u64,
            _ => 0,
        };

        for (bit_idx, btn) in state.bit_buttons.iter().enumerate() {
            let bit_pos = 63 - bit_idx;
            let bit_on = (int_val >> bit_pos) & 1 == 1;
            let text = if bit_on { "1" } else { "0" };
            let mut text_w: Vec<u16> = OsStr::new(text).encode_wide().collect();
            text_w.push(0);
            unsafe {
                let _ = SetWindowTextW(*btn, PCWSTR(text_w.as_ptr()));
            }
        }
    }

    /// Disegna un pulsante a funzione singola (owner-drawn).
    unsafe fn draw_single_label_button(dis: &DRAWITEMSTRUCT, state: &AppState, title: &str) {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let is_pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;

        unsafe {
            // Sfondo
            let brush_bg = if is_pressed {
                GetSysColorBrush(COLOR_HIGHLIGHT)
            } else {
                state.palette.brush_button_face
            };
            let _ = FillRect(hdc, &rc, brush_bg);

            // Bordo
            let brush_frame = state.palette.brush_button_border;
            let mut border_rc = rc;
            border_rc.bottom = border_rc.top + 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = rc;
            border_rc.top = border_rc.bottom - 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = rc;
            border_rc.right = border_rc.left + 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = rc;
            border_rc.left = border_rc.right - 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);

            let _ = SetBkMode(hdc, TRANSPARENT);

            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;

            let mut text_wide: Vec<u16> = OsStr::new(title).encode_wide().collect();
            text_wide.push(0);

            let mut draw_rc = rc;
            if is_pressed {
                draw_rc.left += 1;
                draw_rc.top += 1;
            }

            let font = if title.contains('⌫') {
                state.font_symbol_bold
            } else {
                state.font_normal
            };
            let old_font = SelectObject(hdc, font.into());
            let color = if is_pressed {
                COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT))
            } else {
                state.palette.color_button_primary
            };
            let _ = SetTextColor(hdc, color);
            let _ = DrawTextW(
                hdc,
                &mut text_wide,
                &mut draw_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            let _ = SelectObject(hdc, old_font);
        }
    }

    /// Disegna un pulsante a due funzioni (owner-drawn):
    /// - Funzione secondaria sopra (più piccola, font_small);
    /// - Funzione primaria sotto (più grande, font_bold).
    unsafe fn draw_dual_label_button(
        dis: &DRAWITEMSTRUCT,
        state: &AppState,
        primary_title: &str,
        secondary_title: &str,
    ) {
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let is_pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;

        unsafe {
            // Sfondo del pulsante
            let brush_bg = if is_pressed {
                GetSysColorBrush(COLOR_HIGHLIGHT)
            } else {
                state.palette.brush_button_face
            };
            let _ = FillRect(hdc, &rc, brush_bg);

            // Bordo
            let brush_frame = state.palette.brush_button_border;
            let mut border_rc = rc;
            border_rc.bottom = border_rc.top + 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = rc;
            border_rc.top = border_rc.bottom - 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = rc;
            border_rc.right = border_rc.left + 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = rc;
            border_rc.left = border_rc.right - 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);

            let _ = SetBkMode(hdc, TRANSPARENT);

            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;

            // Livello 2 (sopra): funzione secondaria (es. π, e, CLX, radice quadrata)
            let mut level2_wide: Vec<u16> = OsStr::new(secondary_title).encode_wide().collect();
            level2_wide.push(0);

            let mut rc_top = rc;
            rc_top.bottom = rc.top + (rc.bottom - rc.top) / 2;
            if is_pressed {
                rc_top.left += 1;
                rc_top.top += 1;
            }

            let font_level2 = if secondary_title.contains('⌫') {
                state.font_symbol_normal
            } else {
                state.font_small
            };
            let old_font = SelectObject(hdc, font_level2.into());
            let color_level2 = if state.is_second {
                state.palette.color_button_secondary_active
            } else if is_pressed {
                COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT))
            } else {
                state.palette.color_button_secondary
            };
            let _ = SetTextColor(hdc, color_level2);
            let mut draw_rc_top = rc_top;
            let _ = DrawTextW(
                hdc,
                &mut level2_wide,
                &mut draw_rc_top,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            // Livello 1 (sotto): funzione primaria (es. 1, 2, ⌫, quadrato)
            let mut level1_wide: Vec<u16> = OsStr::new(primary_title).encode_wide().collect();
            level1_wide.push(0);

            let mut rc_bottom = rc;
            rc_bottom.top = rc_top.bottom;
            if is_pressed {
                rc_bottom.left += 1;
                rc_bottom.top += 1;
            }

            let font_level1 = if primary_title.contains('⌫') {
                state.font_symbol_bold
            } else {
                state.font_bold
            };
            let _ = SelectObject(hdc, font_level1.into());
            let color_level1 = if is_pressed {
                COLORREF(GetSysColor(COLOR_HIGHLIGHTTEXT))
            } else {
                state.palette.color_button_primary
            };
            let _ = SetTextColor(hdc, color_level1);
            let mut draw_rc_bottom = rc_bottom;
            let _ = DrawTextW(
                hdc,
                &mut level1_wide,
                &mut draw_rc_bottom,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            let _ = SelectObject(hdc, old_font);
        }
    }

    /// Ridisegna l'area di display (righe T, Z, Y, X, STACK: n, indicatore formato).
    unsafe fn paint_display(hwnd: HWND, hdc: HDC, state: &AppState) {
        let mut client_rc = RECT::default();
        unsafe {
            let _ = GetClientRect(hwnd, &mut client_rc);

            let win_w = client_rc.right - client_rc.left;
            let display_margin = scale_dip(16.0, state.dpi);
            let display_h = scale_dip(160.0, state.dpi);
            let display_rc = RECT {
                left: display_margin,
                top: display_margin,
                right: win_w - display_margin,
                bottom: display_margin + display_h,
            };

            // Sfondo display
            let _ = FillRect(hdc, &display_rc, state.palette.brush_display);

            // Bordo display
            let brush_frame = state.palette.brush_display_border;
            let mut border_rc = display_rc;
            border_rc.bottom = border_rc.top + 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = display_rc;
            border_rc.top = border_rc.bottom - 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = display_rc;
            border_rc.right = border_rc.left + 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);
            border_rc = display_rc;
            border_rc.left = border_rc.right - 1;
            let _ = FillRect(hdc, &border_rc, brush_frame);

            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = SetTextColor(hdc, state.palette.color_display_text_other);

            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;

            // Barra superiore: indicatore formato e contatore STACK: n
            let count = state.engine.stack().len();
            let stack_text = format!("STACK: {count}");
            let mut stack_wide: Vec<u16> = OsStr::new(&stack_text).encode_wide().collect();
            stack_wide.push(0);

            let pad = scale_dip(8.0, state.dpi);
            let header_top_offset = scale_dip(4.0, state.dpi);
            let header_bot_offset = scale_dip(22.0, state.dpi);
            let mut header_rc = RECT {
                left: display_rc.left + pad,
                top: display_rc.top + header_top_offset,
                right: display_rc.right - pad,
                bottom: display_rc.top + header_bot_offset,
            };

            let old_font = SelectObject(hdc, state.font_display_small.into());
            let _ = DrawTextW(
                hdc,
                &mut stack_wide,
                &mut header_rc,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
            );

            // Indicatore di formato (se diverso da Norm)
            if let Some(indicator) = state.engine.display_style().indicator_label() {
                let mut ind_rc = header_rc;
                ind_rc.right -= scale_dip(80.0, state.dpi);
                let mut ind_wide: Vec<u16> = OsStr::new(&indicator).encode_wide().collect();
                ind_wide.push(0);
                let _ = SetTextColor(hdc, state.palette.color_display_indicator);
                let _ = DrawTextW(
                    hdc,
                    &mut ind_wide,
                    &mut ind_rc,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
                let _ = SetTextColor(hdc, state.palette.color_display_text_other);
            }

            // 4 righe T, Z, Y, X
            let (x_str, y_str, z_str, t_str) =
                compute_display_rows(&state.engine, &state.buffer, state.pending);
            let rows = [
                (DISPLAY_ROW_PREFIXES[0], t_str, false),
                (DISPLAY_ROW_PREFIXES[1], z_str, false),
                (DISPLAY_ROW_PREFIXES[2], y_str, false),
                (DISPLAY_ROW_PREFIXES[3], x_str, true),
            ];

            let row_height = scale_dip(30.0, state.dpi);
            let base_y = display_rc.top + scale_dip(26.0, state.dpi);
            let prefix_w = scale_dip(32.0, state.dpi);

            for (idx, (prefix, val, is_x)) in rows.iter().enumerate() {
                let y = base_y + (idx as i32) * row_height;
                let mut row_prefix_rc = RECT {
                    left: display_rc.left + pad,
                    top: y,
                    right: display_rc.left + pad + prefix_w,
                    bottom: y + row_height,
                };
                let mut row_val_rc = RECT {
                    left: display_rc.left + pad + prefix_w,
                    top: y,
                    right: display_rc.right - pad,
                    bottom: y + row_height,
                };

                // Prefisso (T:, Z:, Y:, X:)
                let mut prefix_wide: Vec<u16> = OsStr::new(prefix).encode_wide().collect();
                prefix_wide.push(0);
                if *is_x {
                    let _ = SelectObject(hdc, state.font_bold.into());
                    let _ = SetTextColor(hdc, state.palette.color_display_indicator);
                } else {
                    let _ = SelectObject(hdc, state.font_display_small.into());
                    let _ = SetTextColor(hdc, state.palette.color_display_text_other);
                }
                let _ = DrawTextW(
                    hdc,
                    &mut prefix_wide,
                    &mut row_prefix_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );

                // Valore della riga
                let mut val_wide: Vec<u16> = OsStr::new(val).encode_wide().collect();
                val_wide.push(0);
                if *is_x {
                    let _ = SelectObject(hdc, state.font_display_large.into());
                    let _ = SetTextColor(hdc, state.palette.color_display_text_x);
                } else {
                    let _ = SelectObject(hdc, state.font_display_mid.into());
                    let _ = SetTextColor(hdc, state.palette.color_display_text_other);
                }
                let _ = DrawTextW(
                    hdc,
                    &mut val_wide,
                    &mut row_val_rc,
                    DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
            }

            let _ = SelectObject(hdc, old_font);
        }
    }

    /// Applica le API di uxtheme (SetPreferredAppMode, AllowDarkModeForWindow, FlushMenuThemes)
    /// e DwmSetWindowAttribute (DWMWA_USE_IMMERSIVE_DARK_MODE).
    pub unsafe fn apply_uxtheme_and_dwm(hwnd: HWND, mode: AppearanceMode, is_dark: bool) {
        unsafe {
            let uxtheme = LoadLibraryW(w!("uxtheme.dll")).unwrap_or_default();
            if !uxtheme.is_invalid() {
                // Ordinale 135: SetPreferredAppMode
                if let Some(proc) = GetProcAddress(uxtheme, PCSTR(135 as *const u8)) {
                    let set_mode: unsafe extern "system" fn(PreferredAppMode) -> PreferredAppMode =
                        std::mem::transmute(proc);
                    let app_mode = match mode {
                        AppearanceMode::System => PreferredAppMode::AllowDark,
                        AppearanceMode::Light => PreferredAppMode::ForceLight,
                        AppearanceMode::Dark => PreferredAppMode::ForceDark,
                    };
                    set_mode(app_mode);
                } else {
                    eprintln!(
                        "rpn-app-win32: SetPreferredAppMode non esposta da uxtheme.dll su questa versione di Windows; ripiego sul tema di sistema."
                    );
                }

                // Ordinale 133: AllowDarkModeForWindow
                if let Some(proc) = GetProcAddress(uxtheme, PCSTR(133 as *const u8)) {
                    let allow_dark: unsafe extern "system" fn(
                        HWND,
                        windows::core::BOOL,
                    )
                        -> windows::core::BOOL = std::mem::transmute(proc);
                    let allow = match mode {
                        AppearanceMode::Light => windows::core::BOOL::from(false),
                        _ => windows::core::BOOL::from(true),
                    };
                    let _ = allow_dark(hwnd, allow);
                }

                // Ordinale 136: FlushMenuThemes
                if let Some(proc) = GetProcAddress(uxtheme, PCSTR(136 as *const u8)) {
                    let flush: unsafe extern "system" fn() = std::mem::transmute(proc);
                    flush();
                }
            } else {
                eprintln!(
                    "rpn-app-win32: uxtheme.dll non disponibile su questa versione di Windows; ripiego sul tema di sistema."
                );
            }

            // Barra del titolo con DwmSetWindowAttribute
            let dark_val = windows::core::BOOL::from(is_dark);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const _ as *const _,
                std::mem::size_of::<windows::core::BOOL>() as u32,
            );
        }
    }

    /// Aggiorna il tema visivo dei controlli standard pulsante figli della finestra.
    pub unsafe fn update_child_controls_theme(state: &AppState, is_dark: bool) {
        unsafe {
            let theme_name = if is_dark {
                w!("DarkMode_Explorer")
            } else {
                w!("Explorer")
            };
            for btn in &state.buttons {
                let _ = SetWindowTheme(btn.hwnd, theme_name, PCWSTR::null());
                let _ = InvalidateRect(Some(btn.hwnd), None, true);
            }
            if !state.btn_toggle.is_invalid() {
                let _ = SetWindowTheme(state.btn_toggle, theme_name, PCWSTR::null());
                let _ = InvalidateRect(Some(state.btn_toggle), None, true);
            }
            if !state.btn_second.is_invalid() {
                let _ = SetWindowTheme(state.btn_second, theme_name, PCWSTR::null());
                let _ = InvalidateRect(Some(state.btn_second), None, true);
            }
        }
    }

    /// Imposta e applica immediatamente la modalità dell'aspetto senza richiedere riavvio.
    pub unsafe fn set_appearance(hwnd: HWND, state: &mut AppState, mode: AppearanceMode) {
        unsafe {
            state.appearance_mode = mode;
            save_pref_appearance(mode);

            let is_dark = resolve_is_dark(mode);
            apply_uxtheme_and_dwm(hwnd, mode, is_dark);
            state.palette.cleanup();
            state.palette = ThemePalette::new(is_dark);
            update_child_controls_theme(state, is_dark);

            if !state.menu_bar.is_invalid() {
                sync_menu_checks(state.menu_bar, state);
                let _ = DrawMenuBar(hwnd);
            }

            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = UpdateWindow(hwnd);
        }
    }

    /// Gestisce i comandi di pulsanti e menu.
    unsafe fn handle_command(hwnd: HWND, state: &mut AppState, id: usize) {
        match id {
            IDM_FILE_EXIT => unsafe {
                let _ = DestroyWindow(hwnd);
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
                state.engine.set_angle_mode(AngleMode::Deg);
                save_pref_angle_mode(AngleMode::Deg);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_ANGLE_RAD => {
                state.engine.set_angle_mode(AngleMode::Rad);
                save_pref_angle_mode(AngleMode::Rad);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_ANGLE_GRAD => {
                state.engine.set_angle_mode(AngleMode::Grad);
                save_pref_angle_mode(AngleMode::Grad);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_FORMAT_NORM => {
                let mut style = state.engine.display_style();
                style.format = DisplayFormat::Norm;
                state.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_FORMAT_FIX => {
                let mut style = state.engine.display_style();
                style.format = DisplayFormat::Fix;
                state.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_FORMAT_SCI => {
                let mut style = state.engine.display_style();
                style.format = DisplayFormat::Sci;
                state.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_FORMAT_ENG => {
                let mut style = state.engine.display_style();
                style.format = DisplayFormat::Eng;
                state.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_FORMAT_FRAC => {
                state.engine.set_display_format(DisplayFormat::Frac);
                save_pref_display_style(state.engine.display_style());
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            den_id if (IDM_DENOMINATOR_10..=IDM_DENOMINATOR_10000).contains(&den_id) => {
                let den = match den_id {
                    IDM_DENOMINATOR_10 => 10,
                    IDM_DENOMINATOR_100 => 100,
                    IDM_DENOMINATOR_10000 => 10000,
                    _ => 1000,
                };
                state.engine.set_max_denominator(den);
                save_pref_display_style(state.engine.display_style());
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            dec_id if (IDM_DECIMALS_BASE..=IDM_DECIMALS_BASE + 9).contains(&dec_id) => {
                let decimals = (dec_id - IDM_DECIMALS_BASE) as u8;
                let mut style = state.engine.display_style();
                style.decimals = decimals;
                state.engine.set_display_style(style);
                save_pref_display_style(style);
                unsafe {
                    sync_menu_checks(state.menu_bar, state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            IDM_EDIT_UNDO => {
                let _ = state.engine.undo();
                state.buffer.clear();
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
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
            IDC_BTN_TOGGLE => {
                let next_mode = state.view_mode.cycle();
                unsafe {
                    switch_view(hwnd, state, next_mode);
                }
            }
            IDC_BTN_SECOND => {
                state.is_second = !state.is_second;
                state.sync_dual_labels();
            }
            sci_id if (IDC_SCI_SLOT_BASE..IDC_SCI_SLOT_BASE + 12).contains(&sci_id) => {
                let slot = sci_id - IDC_SCI_SLOT_BASE;
                if let Some(action) = scientific_action_for_slot(slot, state.is_second) {
                    state.handle_action(hwnd, action);
                    state.is_second = false;
                    state.sync_dual_labels();
                }
            }
            base_id if (IDC_BASE_BTN_BASE..IDC_BASE_BTN_BASE + 4).contains(&base_id) => {
                let base = match base_id - IDC_BASE_BTN_BASE {
                    0 => Base::Hex,
                    1 => Base::Dec,
                    2 => Base::Oct,
                    3 => Base::Bin,
                    _ => Base::Dec,
                };
                state.engine.set_base(base);
                save_pref_programmer_base(base);
                unsafe {
                    sync_programmer_controls(state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            hex_id if (IDC_HEX_BASE..IDC_HEX_BASE + 6).contains(&hex_id) => {
                let letters = ["A", "B", "C", "D", "E", "F"];
                let idx = hex_id - IDC_HEX_BASE;
                state.handle_action(hwnd, letters[idx]);
            }
            bit_op_id if (IDC_BIT_OP_BASE..IDC_BIT_OP_BASE + 9).contains(&bit_op_id) => {
                let ops = ["not", "and", "or", "xor", "<<", ">>", "rol", "ror", "bswap"];
                let idx = bit_op_id - IDC_BIT_OP_BASE;
                state.handle_action(hwnd, ops[idx]);
            }
            bit_id if (IDC_BIT_BTN_BASE..IDC_BIT_BTN_BASE + 64).contains(&bit_id) => {
                let bit_idx = bit_id - IDC_BIT_BTN_BASE;
                let bit = (63 - bit_idx) as u8;
                state.push_number();
                if let Some(Value::Int(_)) = state.engine.top() {
                    let _ = state.engine.apply_command(Command::ToggleBit(bit));
                }
                unsafe {
                    sync_programmer_controls(state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            btn_id if btn_id >= IDC_BUTTON_BASE => {
                let idx = btn_id - IDC_BUTTON_BASE;
                if idx < state.buttons.len() {
                    let btn = &state.buttons[idx];
                    let (action_to_run, should_disarm) = if state.is_second
                        && let Some(sec_action) = btn.secondary_action_str
                    {
                        (sec_action, true)
                    } else {
                        (btn.action_str, false)
                    };

                    if should_disarm {
                        state.is_second = false;
                        state.sync_dual_labels();
                    }
                    state.handle_action(hwnd, action_to_run);
                }
            }
            _ => {}
        }
    }

    /// Commuta la modalità di visualizzazione della finestra ridimensionando il frame.
    unsafe fn switch_view(hwnd: HWND, state: &mut AppState, new_mode: ViewMode) {
        state.view_mode = new_mode;
        save_pref_view_mode(new_mode);

        let (win_w, win_h) = scaled_window_dimensions_for_view(new_mode, state.dpi);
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
            sync_view_controls(hwnd, state);
        }
    }

    /// Cattura la finestra corrente e la codifica in formato PNG usando WIC.
    ///
    /// Utilizza `PrintWindow` con il flag `PW_RENDERFULLCONTENT` (0x02) per delegare
    /// a DWM il rendering completo della finestra con i controlli figli (la tastiera)
    /// e gli elementi di sistema (barra del titolo e barra dei menu nativa).
    ///
    /// Se `PrintWindow` dovesse restituire errore o generare una regione uniforme priva di controlli,
    /// esegue il fallback a caldo sulla cattura diretta del rettangolo finestra dallo schermo
    /// tramite `BitBlt` con `CAPTUREBLT | SRCCOPY`.
    pub unsafe fn dump_window_to_png(hwnd: HWND, output_path: &Path) -> Result<()> {
        let _com = crate::verify::ComScope::new()
            .map_err(|_| windows::core::Error::from_hresult(E_FAIL))?;

        unsafe {
            // Porta la finestra in primo piano e forza il ridisegno
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = UpdateWindow(hwnd);

            // Drena la coda messaggi Win32 per consentire l'elaborazione dei messaggi
            // di creazione, layout e disegno di tutti i pulsanti figli (WM_CREATE, WM_PAINT, WM_DRAWITEM)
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

            // 1. Cattura primaria: PrintWindow con PW_RENDERFULLCONTENT (chiede a DWM il rendering con i figli)
            // 1. Cattura primaria: PrintWindow con PW_RENDERFULLCONTENT (chiede a DWM il rendering con i figli)
            let res = PrintWindow(hwnd, hdc_mem, 0x2); // PW_RENDERFULLCONTENT

            // Se PrintWindow fallisce, fallback su BitBlt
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
                    ROP_CODE(CAPTUREBLT.0 | SRCCOPY.0),
                );
            }

            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            // WICBitmapIgnoreAlpha assicura che il canale alpha a zero di GDI non renda trasparente l'immagine PNG
            let wic_bitmap = factory.CreateBitmapFromHBITMAP(
                hbmp,
                windows::Win32::Graphics::Gdi::HPALETTE::default(),
                WICBitmapIgnoreAlpha,
            )?;

            use std::ffi::OsStr;
            use std::os::windows::ffi::OsStrExt;
            let mut path_wide: Vec<u16> =
                OsStr::new(output_path.as_os_str()).encode_wide().collect();
            path_wide.push(0);

            let wic_stream = factory.CreateStream()?;
            wic_stream.InitializeFromFilename(PCWSTR(path_wide.as_ptr()), 0x40000000)?; // GENERIC_WRITE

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
