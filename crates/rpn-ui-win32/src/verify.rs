//! Modulo di verifica misurabile degli screenshot per `rpn-ui-win32`.
//!
//! Fornisce gli strumenti per verificare programmaticamente che l'immagine
//! prodotta dalla cattura della finestra contenga i controlli della tastiera
//! (pulsanti, etichette, bordi, colori) e per misurare il contrasto di luminanza
//! tra il tema chiaro e il tema scuro.

use std::collections::{HashMap, HashSet};

/// Risultato dell'analisi della regione tastiera dello screenshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotAnalysis {
    /// Larghezza dell'immagine in pixel.
    pub width: u32,
    /// Altezza dell'immagine in pixel.
    pub height: u32,
    /// Coordinata Y di inizio della regione tastiera analizzata.
    pub keyboard_y_start: u32,
    /// Numero totale di pixel analizzati nella regione tastiera.
    pub keyboard_pixels_total: usize,
    /// Numero di pixel con colore diverso dal colore di sfondo stimato.
    pub non_bg_pixels: usize,
    /// Numero di colori distinti riscontrati nella regione tastiera.
    pub unique_colors: usize,
    /// Colore di sfondo stimato (codifica BGR a 24 bit).
    pub bg_color_bgr: u32,
    /// Esito della verifica: vero solo se i pixel non di sfondo e i colori distinti
    /// superano le soglie minime di presenza dei controlli.
    pub is_valid: bool,
    /// Esito della verifica di contenuto: vero se il numero di pixel il cui colore non
    /// appartiene all'insieme dei colori di riempimento noti supera una soglia minima.
    pub is_content_present: bool,
}

/// Soglia minima di pixel diversi dallo sfondo per considerare presente la tastiera.
pub const MIN_KEYBOARD_NON_BG_PIXELS: usize = 1000;

/// Soglia minima di colori distinti nella regione tastiera (bordi, testi, accenti, antialiasing).
pub const MIN_KEYBOARD_UNIQUE_COLORS: usize = 10;

/// Soglia minima di pixel il cui colore non appartiene ai riempimenti noti (testo, antialiasing).
///
/// Scelto per fallire sulle catture `9a_theming_win_dump_light.png` e `_dark.png` (che hanno 0)
/// e passare sulla `8z7_win_dump_light.png` (che ha ~1647 pixel non di riempimento).
pub const MIN_CONTENT_PIXELS: usize = 500;

/// Soglia minima di differenza di luminanza tra tema Chiaro e tema Scuro (su 255.0).
pub const MIN_THEME_LUMINANCE_DELTA: f64 = 40.0;

/// Risultato della misura di contrasto di luminanza tra due screenshot.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemeContrastReport {
    /// Luminanza media stimata dell'immagine in modalità chiara (0.0..255.0).
    pub luminance_light: f64,
    /// Luminanza media stimata dell'immagine in modalità scura (0.0..255.0).
    pub luminance_dark: f64,
    /// Differenza assoluta di luminanza (|luminance_light - luminance_dark|).
    pub delta: f64,
    /// Soglia minima richiesta per superare il controllo.
    pub threshold: f64,
    /// Esito della verifica: true se delta >= threshold.
    pub is_valid: bool,
}

/// Calcola la luminanza media di un buffer di pixel BGRA (0.0..255.0).
/// Formula ITU-R BT.601: `0.299 * R + 0.587 * G + 0.114 * B`.
pub fn compute_average_luminance_bgra(
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<f64, String> {
    if width == 0 || height == 0 {
        return Err("Dimensioni immagine non valide (zero)".to_string());
    }
    let total_pixels = (width as usize) * (height as usize);
    let expected_len = total_pixels
        .checked_mul(4)
        .ok_or_else(|| "Overflow nel calcolo dimensioni buffer".to_string())?;

    if pixels.len() < expected_len {
        return Err(format!(
            "Buffer pixel incompleto: attesi {expected_len} byte, trovati {}",
            pixels.len()
        ));
    }

    let mut sum_lum = 0.0f64;
    for chunk in pixels[..expected_len].as_chunks::<4>().0 {
        let b = chunk[0] as f64;
        let g = chunk[1] as f64;
        let r = chunk[2] as f64;
        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        sum_lum += lum;
    }

    Ok(sum_lum / (total_pixels as f64))
}

/// Confronta la luminanza di due buffer di pixel (Chiaro e Scuro) e valida la soglia minima di contrasto.
pub fn verify_theme_contrast_bgra(
    pixels_light: &[u8],
    w_light: u32,
    h_light: u32,
    pixels_dark: &[u8],
    w_dark: u32,
    h_dark: u32,
    threshold: f64,
) -> Result<ThemeContrastReport, String> {
    let lum_light = compute_average_luminance_bgra(w_light, h_light, pixels_light)?;
    let lum_dark = compute_average_luminance_bgra(w_dark, h_dark, pixels_dark)?;
    let delta = (lum_light - lum_dark).abs();
    let is_valid = delta >= threshold;

    Ok(ThemeContrastReport {
        luminance_light: lum_light,
        luminance_dark: lum_dark,
        delta,
        threshold,
        is_valid,
    })
}

/// Analizza un buffer raw di pixel a 32 bit (BGRA o RGBA) nella regione della tastiera.
///
/// La funzione determina la moda dei colori (il colore più frequente, assunto come sfondo)
/// e conta i pixel che se ne discostano, oltre al numero di colori distinti.
pub fn analyze_bgra_pixels(
    width: u32,
    height: u32,
    pixels: &[u8],
    keyboard_y_start: u32,
    known_fill_colors_bgr: &HashSet<u32>,
) -> Result<ScreenshotAnalysis, String> {
    if width == 0 || height == 0 {
        return Err("Dimensioni immagine non valide (zero)".to_string());
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|wh| wh.checked_mul(4))
        .ok_or_else(|| "Dimensioni immagine troppo grandi per il calcolo del buffer".to_string())?;

    if pixels.len() < expected_len {
        return Err(format!(
            "Buffer pixel incompleto: attesi {expected_len} byte, trovati {}",
            pixels.len()
        ));
    }

    if keyboard_y_start >= height {
        return Err(format!(
            "keyboard_y_start ({keyboard_y_start}) >= altezza ({height})"
        ));
    }

    let mut color_histogram: HashMap<u32, usize> = HashMap::new();
    let mut keyboard_pixels_total = 0usize;
    let mut content_pixels_count = 0usize;

    for y in keyboard_y_start..height {
        let row_start = (y as usize) * (width as usize) * 4;
        for x in 0..width {
            let idx = row_start + (x as usize) * 4;
            let b = pixels[idx] as u32;
            let g = pixels[idx + 1] as u32;
            let r = pixels[idx + 2] as u32;
            let bgr = b | (g << 8) | (r << 16);

            *color_histogram.entry(bgr).or_insert(0) += 1;
            keyboard_pixels_total += 1;

            // Conta pixel di contenuto: quelli la cui tinta non è un colore di riempimento noto
            if !known_fill_colors_bgr.contains(&bgr) {
                content_pixels_count += 1;
            }
        }
    }

    // Colore di sfondo presunto: quello con il conteggio massimo (moda)
    let (bg_color_bgr, bg_count) = color_histogram
        .iter()
        .max_by_key(|&(_, &count)| count)
        .map(|(&color, &count)| (color, count))
        .unwrap_or((0, 0));

    let non_bg_pixels = keyboard_pixels_total.saturating_sub(bg_count);
    let unique_colors = color_histogram.len();

    let is_valid =
        non_bg_pixels >= MIN_KEYBOARD_NON_BG_PIXELS && unique_colors >= MIN_KEYBOARD_UNIQUE_COLORS;
    let is_content_present = content_pixels_count >= MIN_CONTENT_PIXELS;

    Ok(ScreenshotAnalysis {
        width,
        height,
        keyboard_y_start,
        keyboard_pixels_total,
        non_bg_pixels,
        unique_colors,
        bg_color_bgr,
        is_valid,
        is_content_present,
    })
}

/// Guardia RAII per l'inizializzazione COM sul thread corrente.
#[cfg(windows)]
pub(crate) struct ComScope {
    need_uninit: bool,
}

#[cfg(windows)]
impl ComScope {
    pub(crate) fn new() -> Result<Self, String> {
        use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        if hr == S_OK || hr == S_FALSE {
            Ok(Self { need_uninit: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self { need_uninit: false })
        } else {
            Err(format!("CoInitializeEx fallita con HRESULT: {hr:?}"))
        }
    }
}

#[cfg(windows)]
impl Drop for ComScope {
    fn drop(&mut self) {
        if self.need_uninit {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    }
}

/// Carica i pixel BGRA di un file PNG tramite WIC.
#[cfg(windows)]
pub fn load_png_bgra_pixels(path: &std::path::Path) -> Result<(u32, u32, Vec<u8>), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICFormatConverter,
        IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::core::PCWSTR;

    let _com = ComScope::new()?;

    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("WIC factory fallita: {e}"))?;

        let mut path_wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        path_wide.push(0);

        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(path_wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| format!("Impossibile aprire file PNG '{}': {e}", path.display()))?;

        let frame = decoder
            .GetFrame(0)
            .map_err(|e| format!("GetFrame(0) fallita: {e}"))?;

        let mut width = 0u32;
        let mut height = 0u32;
        frame
            .GetSize(&mut width, &mut height)
            .map_err(|e| format!("GetSize fallita: {e}"))?;

        let converter: IWICFormatConverter = factory
            .CreateFormatConverter()
            .map_err(|e| format!("CreateFormatConverter fallita: {e}"))?;

        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(|e| format!("Initialize converter fallita: {e}"))?;

        let buffer_size = (width as usize)
            .checked_mul(height as usize)
            .and_then(|wh| wh.checked_mul(4))
            .ok_or_else(|| "Dimensioni immagine fuori scala".to_string())?;

        let mut pixels = vec![0u8; buffer_size];
        converter
            .CopyPixels(std::ptr::null(), width * 4, &mut pixels)
            .map_err(|e| format!("CopyPixels fallita: {e}"))?;

        Ok((width, height, pixels))
    }
}

/// Insieme dei colori di riempimento noti per un dato tema, usati per il controllo del contenuto.
///
/// Ritorna un `HashSet` di colori BGR a 24 bit.
pub fn known_fill_colors_bgr(is_dark: bool) -> HashSet<u32> {
    if is_dark {
        [
            0x1E1E1E, // Sfondo finestra/display
            0x3A3A3C, // Faccia pulsanti
            0x38383A, // Bordo display
            0x555555, // Bordo pulsanti
        ]
        .iter()
        .cloned()
        .collect()
    } else {
        [
            0xF0F0F0, // Sfondo finestra/faccia pulsanti (COLOR_BTNFACE)
            0xFFFFFF, // Sfondo display (COLOR_WINDOW)
            0x000000, // Bordo display/pulsanti (COLOR_WINDOWFRAME)
        ]
        .iter()
        .cloned()
        .collect()
    }
}

/// Carica e analizza un file PNG tramite le API native WIC su Windows.
#[cfg(windows)]
pub fn verify_png_file(
    path: &std::path::Path,
    is_dark: bool,
) -> Result<ScreenshotAnalysis, String> {
    let (width, height, pixels) = load_png_bgra_pixels(path)?;
    let keyboard_y_start = (height * 35) / 100;
    let fills = known_fill_colors_bgr(is_dark);
    analyze_bgra_pixels(width, height, &pixels, keyboard_y_start, &fills)
}

/// Confronta la luminanza di due file PNG tramite WIC su Windows.
#[cfg(windows)]
pub fn compare_png_files_luminance(
    path_light: &std::path::Path,
    path_dark: &std::path::Path,
) -> Result<ThemeContrastReport, String> {
    let (w1, h1, pix1) = load_png_bgra_pixels(path_light)?;
    let (w2, h2, pix2) = load_png_bgra_pixels(path_dark)?;
    verify_theme_contrast_bgra(&pix1, w1, h1, &pix2, w2, h2, MIN_THEME_LUMINANCE_DELTA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analysis_fails_on_empty_keyboard_region() {
        let width = 428u32;
        let height = 621u32;
        let y_start = 180u32;

        let mut pixels = vec![0u8; (width * height * 4) as usize];
        for y in y_start..height {
            let row_start = (y as usize) * (width as usize) * 4;
            for x in 0..width {
                let idx = row_start + (x as usize) * 4;
                pixels[idx] = 240; // B
                pixels[idx + 1] = 240; // G
                pixels[idx + 2] = 240; // R
                pixels[idx + 3] = 255; // A
            }
        }

        let fills: HashSet<u32> = [0xF0F0F0].iter().cloned().collect();
        let result = analyze_bgra_pixels(width, height, &pixels, y_start, &fills)
            .expect("analisi eseguita con successo");

        assert_eq!(result.width, width);
        assert_eq!(result.height, height);
        assert_eq!(result.keyboard_y_start, y_start);
        assert_eq!(
            result.non_bg_pixels, 0,
            "Una regione vuota deve avere 0 pixel non di sfondo"
        );
        assert_eq!(
            result.unique_colors, 1,
            "Una regione vuota deve avere 1 solo colore (lo sfondo)"
        );
        assert!(
            !result.is_valid,
            "Il controllo misurabile DEVE fallire sulla cattura vecchia con regione vuota"
        );
        assert!(
            !result.is_content_present,
            "Il controllo contenuto DEVE fallire su un riempimento uniforme"
        );
    }

    #[test]
    fn test_analysis_passes_on_keyboard_with_buttons_and_labels() {
        let width = 428u32;
        let height = 621u32;
        let y_start = 180u32;

        let mut pixels = vec![240u8; (width * height * 4) as usize];
        let btn_w = 60usize;
        let btn_h = 35usize;
        for row in 0..6 {
            for col in 0..5 {
                let start_x = 20 + col * 75;
                let start_y = (y_start as usize) + 20 + row * 60;
                let color_tag = (row * 5 + col) as u8;

                for by in 0..btn_h {
                    for bx in 0..btn_w {
                        let px = start_x + bx;
                        let py = start_y + by;
                        if px < (width as usize) && py < (height as usize) {
                            let idx = (py * (width as usize) + px) * 4;
                            let is_border =
                                bx == 0 || bx == btn_w - 1 || by == 0 || by == btn_h - 1;
                            if is_border {
                                pixels[idx] = 80 + (color_tag % 4) * 10;
                                pixels[idx + 1] = 80;
                                pixels[idx + 2] = 80;
                            } else if (25..=35).contains(&bx) && (15..=20).contains(&by) {
                                // Simulate text
                                pixels[idx] = color_tag % 5;
                                pixels[idx + 1] = 10;
                                pixels[idx + 2] = 20;
                            } else {
                                pixels[idx] = 200 + (row as u8) * 8;
                                pixels[idx + 1] = 210 + (col as u8) * 6;
                                pixels[idx + 2] = 220;
                            }
                        }
                    }
                }
            }
        }

        let fills: HashSet<u32> = [0xF0F0F0, 0xCCCCCC, 0x333333].iter().cloned().collect();
        let result = analyze_bgra_pixels(width, height, &pixels, y_start, &fills)
            .expect("analisi eseguita con successo");

        assert!(
            result.non_bg_pixels >= MIN_KEYBOARD_NON_BG_PIXELS,
            "La tastiera con pulsanti deve avere almeno {MIN_KEYBOARD_NON_BG_PIXELS} pixel diversi dallo sfondo (trovati: {})",
            result.non_bg_pixels
        );
        assert!(
            result.unique_colors >= MIN_KEYBOARD_UNIQUE_COLORS,
            "La tastiera con pulsanti deve avere almeno {MIN_KEYBOARD_UNIQUE_COLORS} colori distinti (trovati: {})",
            result.unique_colors
        );
        assert!(
            result.is_valid,
            "Il controllo misurabile DEVE passare quando i controlli della tastiera sono presenti"
        );
        assert!(
            result.is_content_present,
            "Il controllo contenuto DEVE passare con la tastiera disegnata"
        );
    }

    #[test]
    fn test_invalid_dimensions_or_bounds_return_err() {
        let buf = vec![0u8; 100];
        let fills = HashSet::new();
        assert!(analyze_bgra_pixels(0, 100, &buf, 10, &fills).is_err());
        assert!(analyze_bgra_pixels(100, 0, &buf, 10, &fills).is_err());
        assert!(analyze_bgra_pixels(10, 10, &buf, 20, &fills).is_err());
        assert!(analyze_bgra_pixels(100, 100, &buf, 10, &fills).is_err());
    }

    #[test]
    fn test_theme_contrast_passes_on_light_and_dark() {
        let width = 100u32;
        let height = 100u32;

        // Immagine chiara: pixel quasi bianchi (240, 240, 240) -> lum ~ 240
        let pixels_light = vec![240u8; (width * height * 4) as usize];

        // Immagine scura: pixel scuri (30, 30, 30) -> lum ~ 30
        let pixels_dark = vec![30u8; (width * height * 4) as usize];

        let report = verify_theme_contrast_bgra(
            &pixels_light,
            width,
            height,
            &pixels_dark,
            width,
            height,
            40.0,
        )
        .expect("confronto contrasto riuscito");

        assert!(report.is_valid);
        assert!(
            report.delta >= 40.0,
            "Delta {} deve superare la soglia 40.0",
            report.delta
        );
        assert!((report.luminance_light - 240.0).abs() < 1.0);
        assert!((report.luminance_dark - 30.0).abs() < 1.0);
    }

    #[test]
    fn test_theme_contrast_fails_on_identical_images() {
        let width = 100u32;
        let height = 100u32;

        // Immagine confrontata con se stessa: delta deve essere 0.0 < 40.0
        let pixels = vec![200u8; (width * height * 4) as usize];

        let report =
            verify_theme_contrast_bgra(&pixels, width, height, &pixels, width, height, 40.0)
                .expect("confronto riuscito");

        assert!(
            !report.is_valid,
            "Il controllo contrasto DEVE fallire quando le immagini sono identiche!"
        );
        assert_eq!(report.delta, 0.0);
    }
}
