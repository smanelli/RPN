//! Modulo di verifica misurabile degli screenshot per `rpn-ui-win32`.
//!
//! Fornisce gli strumenti per verificare programmaticamente che l'immagine
//! prodotta dalla cattura della finestra contenga i controlli della tastiera
//! (pulsanti, etichette, bordi, colori) e non soltanto il display con uno
//! sfondo uniforme.

use std::collections::HashMap;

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
}

/// Soglia minima di pixel diversi dallo sfondo per considerare presente la tastiera.
pub const MIN_KEYBOARD_NON_BG_PIXELS: usize = 1000;

/// Soglia minima di colori distinti nella regione tastiera (bordi, testi, accenti, antialiasing).
pub const MIN_KEYBOARD_UNIQUE_COLORS: usize = 10;

/// Analizza un buffer raw di pixel a 32 bit (BGRA o RGBA) nella regione della tastiera.
///
/// La funzione determina la moda dei colori (il colore più frequente, assunto come sfondo)
/// e conta i pixel che se ne discostano, oltre al numero di colori distinti.
pub fn analyze_bgra_pixels(
    width: u32,
    height: u32,
    pixels: &[u8],
    keyboard_y_start: u32,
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

    Ok(ScreenshotAnalysis {
        width,
        height,
        keyboard_y_start,
        keyboard_pixels_total,
        non_bg_pixels,
        unique_colors,
        bg_color_bgr,
        is_valid,
    })
}

/// RAII guard per l'appartamento COM sul thread corrente.
///
/// Inizializza COM e ne garantisce la deinizializzazione tramite `CoUninitialize`
/// al termine del ciclo di vita della guardia, DOPO che tutti gli oggetti COM e smart pointer
/// WIC (IWICFormatConverter, IWICImagingFactory, ecc.) sono stati rilasciati (Drop/Release).
#[cfg(windows)]
pub(crate) struct ComScope {
    need_uninit: bool,
}

#[cfg(windows)]
impl ComScope {
    pub(crate) fn new() -> Result<Self, String> {
        unsafe {
            let hr = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
            let need_uninit = hr.is_ok();
            if hr.is_err() && hr != windows::Win32::Foundation::RPC_E_CHANGED_MODE {
                return Err(format!("CoInitializeEx fallita: {hr}"));
            }
            Ok(Self { need_uninit })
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

/// Carica e analizza un file PNG tramite le API native WIC su Windows.
///
/// Questa funzione è autonoma e indipendente dalla finestra: esegue l'inizializzazione
/// COM in un ambito protetto da `ComScope`, garantendo che tutti gli smart pointer WIC
/// vengano deallocati prima di chiamare `CoUninitialize`.
#[cfg(windows)]
pub fn verify_png_file(path: &std::path::Path) -> Result<ScreenshotAnalysis, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICFormatConverter,
        IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::core::PCWSTR;

    let (width, height, pixels) = {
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

            // converter, frame, decoder, factory escono dallo scope qui e chiamano Release
            // PRIMA che `_com` chiami CoUninitialize()
            Ok::<(u32, u32, Vec<u8>), String>((width, height, pixels))
        }
    }?;

    // La tastiera occupa la porzione inferiore sotto il display:
    // isoliamo la regione a partire dal 35% dell'altezza (y >= (height * 35) / 100).
    let keyboard_y_start = (height * 35) / 100;
    analyze_bgra_pixels(width, height, &pixels, keyboard_y_start)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analysis_fails_on_empty_keyboard_region() {
        let width = 428u32;
        let height = 621u32;
        let y_start = 180u32;

        // Immagine con display fittizio in alto e sotto SOLO sfondo uniforme BTNFACE (240, 240, 240)
        // Questo riproduce esattamente la situazione dello screenshot difettoso della cattura vecchia.
        let mut pixels = vec![0u8; (width * height * 4) as usize];

        // Riempi la regione sotto y_start con colore uniforme (240, 240, 240)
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

        let result = analyze_bgra_pixels(width, height, &pixels, y_start)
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
    }

    #[test]
    fn test_analysis_passes_on_keyboard_with_buttons_and_labels() {
        let width = 428u32;
        let height = 621u32;
        let y_start = 180u32;

        // Immagine con sfondo BTNFACE e 30 pulsanti disegnati con bordi neri, facce bianche e testi
        let mut pixels = vec![240u8; (width * height * 4) as usize];

        // Disegna 30 pulsanti fittizi (5 colonne x 6 righe) con colori variabili
        let btn_w = 60usize;
        let btn_h = 35usize;
        for row in 0..6 {
            for col in 0..5 {
                let start_x = 20 + col * 75;
                let start_y = (y_start as usize) + 20 + row * 60;
                // Variazione di colore per categoria (arancio, blu, grigio, etc.)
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
                                pixels[idx] = 80 + (color_tag % 4) * 10; // bordo B
                                pixels[idx + 1] = 80; // G
                                pixels[idx + 2] = 80; // R
                            } else if (25..=35).contains(&bx) && (15..=20).contains(&by) {
                                // Testo interno con variazioni
                                pixels[idx] = color_tag % 5;
                                pixels[idx + 1] = 10;
                                pixels[idx + 2] = 20;
                            } else {
                                // Faccia pulsante con colori per riga
                                pixels[idx] = 200 + (row as u8) * 8;
                                pixels[idx + 1] = 210 + (col as u8) * 6;
                                pixels[idx + 2] = 220;
                            }
                        }
                    }
                }
            }
        }

        let result = analyze_bgra_pixels(width, height, &pixels, y_start)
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
    }

    #[test]
    fn test_invalid_dimensions_or_bounds_return_err() {
        let buf = vec![0u8; 100];
        assert!(analyze_bgra_pixels(0, 100, &buf, 10).is_err());
        assert!(analyze_bgra_pixels(100, 0, &buf, 10).is_err());
        assert!(analyze_bgra_pixels(10, 10, &buf, 20).is_err()); // y_start >= height
        assert!(analyze_bgra_pixels(100, 100, &buf, 10).is_err()); // buffer troppo corto
    }
}
