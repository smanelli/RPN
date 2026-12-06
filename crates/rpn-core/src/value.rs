//! Rappresentazione dei valori sullo stack e nei registri.
//!
//! Vedi Fase 8a: `Value { Real(f64), Int(i64) }` e Fase 8c.

use std::fmt;

use crate::engine::Base;
#[path = "value/fraction.rs"]
mod fraction;

/// Payload numerico per i numeri reali a virgola mobile.
pub type Num = f64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    Real(Num),
    Int(i64),
}

impl Value {
    #[must_use]
    pub const fn from_num(n: Num) -> Self {
        Self::Real(n)
    }

    #[must_use]
    pub const fn as_f64(&self) -> f64 {
        match *self {
            Self::Real(v) => v,
            Self::Int(i) => i as f64,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Real(v) => write!(f, "{v}"),
            Self::Int(i) => write!(f, "{i}"),
        }
    }
}

/// Formato di visualizzazione dei numeri reali.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayFormat {
    #[default]
    Norm,
    Fix,
    Sci,
    Eng,
    Frac,
}

impl std::fmt::Display for DisplayFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Norm => write!(f, "norm"),
            Self::Fix => write!(f, "fix"),
            Self::Sci => write!(f, "sci"),
            Self::Eng => write!(f, "eng"),
            Self::Frac => write!(f, "frac"),
        }
    }
}

/// Impostazione dello stile di visualizzazione e del numero di decimali (0..=9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayStyle {
    pub format: DisplayFormat,
    pub decimals: u8,
    pub max_denominator: u16,
}

impl Default for DisplayStyle {
    fn default() -> Self {
        Self {
            format: DisplayFormat::Norm,
            decimals: 4,
            max_denominator: 1000,
        }
    }
}

impl DisplayStyle {
    #[must_use]
    pub const fn new(format: DisplayFormat, decimals: u8) -> Self {
        Self {
            format,
            decimals: if decimals > 9 { 9 } else { decimals },
            max_denominator: 1000,
        }
    }

    /// Etichetta per l'indicatore a display quando il formato non è Norm (es. "FIX 2").
    #[must_use]
    pub fn indicator_label(&self) -> Option<String> {
        match self.format {
            DisplayFormat::Norm => None,
            DisplayFormat::Fix => Some(format!("FIX {}", self.decimals)),
            DisplayFormat::Sci => Some(format!("SCI {}", self.decimals)),
            DisplayFormat::Eng => Some(format!("ENG {}", self.decimals)),
            DisplayFormat::Frac => Some(format!("FRAC {}", self.max_denominator)),
        }
    }
}

impl std::fmt::Display for DisplayStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.format {
            DisplayFormat::Norm => write!(f, "norm"),
            DisplayFormat::Fix => write!(f, "fix {}", self.decimals),
            DisplayFormat::Sci => write!(f, "sci {}", self.decimals),
            DisplayFormat::Eng => write!(f, "eng {}", self.decimals),
            DisplayFormat::Frac => write!(f, "frac {}", self.max_denominator),
        }
    }
}

fn format_fix(v: f64, decimals: u8) -> String {
    if !v.is_finite() || v.abs() >= 1e12 {
        return format!("{v}");
    }
    let d = (decimals as usize).min(9);
    let s = format!("{v:.d$}");
    if s.starts_with("-0")
        && s.trim_start_matches('-')
            .chars()
            .all(|c| c == '0' || c == '.')
    {
        s[1..].to_string()
    } else {
        s
    }
}

fn format_sci(v: f64, decimals: u8) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    let d = (decimals as usize).min(9);
    let s = format!("{v:.*e}", d);
    if s.starts_with("-0") {
        let (mant, _) = s.split_once('e').unwrap_or((&s, ""));
        if mant
            .trim_start_matches('-')
            .chars()
            .all(|c| c == '0' || c == '.')
        {
            return s[1..].to_string();
        }
    }
    s
}

fn format_eng(v: f64, decimals: u8) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    let d = (decimals as usize).min(9);
    if v == 0.0 {
        return if d == 0 {
            "0e0".to_string()
        } else {
            format!("0.{:0<width$}e0", "", width = d)
        };
    }

    let is_neg = v.is_sign_negative();
    let abs_v = v.abs();

    let sci = format!("{abs_v:e}");
    let Some((m_str, exp_str)) = sci.split_once('e') else {
        return format!("{v}");
    };
    let exp: i32 = exp_str.parse().unwrap_or(0);

    let shift = exp.rem_euclid(3);
    let eng_exp = exp - shift;

    let mantissa_val: f64 = m_str.parse().unwrap_or(abs_v);
    let factor = match shift {
        1 => 10.0,
        2 => 100.0,
        _ => 1.0,
    };
    let eng_mantissa = mantissa_val * factor;

    let mut rounded = format!("{eng_mantissa:.d$}");

    let final_exp = if rounded.starts_with("1000") {
        let new_exp = eng_exp + 3;
        if d == 0 {
            rounded = "1".to_string();
        } else {
            rounded = format!("1.{:0<width$}", "", width = d);
        }
        new_exp
    } else {
        eng_exp
    };

    if rounded.chars().all(|c| c == '0' || c == '.') {
        format!("{rounded}e{final_exp}")
    } else {
        let sign = if is_neg { "-" } else { "" };
        format!("{sign}{rounded}e{final_exp}")
    }
}

fn format_frac(v: f64, max_denominator: u16) -> String {
    if let Some((integer, num, den)) = fraction::as_fraction(v, max_denominator) {
        if integer != 0 && num != 0 {
            format!("{} {}/{}", integer, num, den)
        } else if integer == 0 && num != 0 {
            if v.is_sign_negative() {
                format!("-{}/{}", num, den)
            } else {
                format!("{}/{}", num, den)
            }
        } else {
            format!("{}", integer)
        }
    } else {
        format!("{}", v)
    }
}

/// Formatta un valore in base alla base numerica e allo stile di visualizzazione specificato.
///
/// - `Value::Real(v)`:
///   - `Norm`: rappresentazione `{v}` standard (più corta).
///   - `Fix n`: esattamente `n` decimali (arrotondati). Se non finito o $|v| \ge 10^{12}$, ripiega su `Norm`.
///   - `Sci n`: una cifra prima del punto e `n` dopo, esponente decimale standard (es. `1.23e4`).
///   - `Eng n`: esponente multiplo di 3, `n` decimali nella parte significativa (es. `12.35e3`).
/// - `Value::Int(i)`: continua a mostrarsi come intero secondo la `Base` specificata (il formato non
///   trasforma un intero in un decimale).
#[must_use]
pub fn format_value_styled(value: &Value, base: Base, style: DisplayStyle) -> String {
    match *value {
        Value::Real(v) => match style.format {
            DisplayFormat::Norm => format!("{v}"),
            DisplayFormat::Fix => format_fix(v, style.decimals),
            DisplayFormat::Sci => format_sci(v, style.decimals),
            DisplayFormat::Eng => format_eng(v, style.decimals),
            DisplayFormat::Frac => format_frac(v, style.max_denominator),
        },
        Value::Int(i) => match base {
            Base::Dec => format!("{i}"),
            Base::Hex => format!("{:X}", i as u64),
            Base::Oct => format!("{:o}", i as u64),
            Base::Bin => format!("{:b}", i as u64),
        },
    }
}

/// Formatta un valore in base alla base numerica specificata, con stile predefinito (`Norm`).
#[must_use]
pub fn format_value(value: &Value, base: Base) -> String {
    format_value_styled(value, base, DisplayStyle::default())
}

/// Ritorna il carattere Unicode corrispondente se il valore è un intero rappresentabile in `u32`
/// e corrisponde a un punto di codice Unicode valido.
///
/// Serve alla UI per mostrare il carattere corrispondente a un intero ASCII/Unicode.
#[must_use]
pub fn char_for(value: &Value) -> Option<char> {
    match *value {
        Value::Int(i) => {
            let u = u32::try_from(i).ok()?;
            char::from_u32(u)
        }
        Value::Real(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_value_display_real_whole() {
        assert_eq!(Value::Real(7.0).to_string(), "7");
    }

    #[test]
    fn test_value_display_real_fractional() {
        assert_eq!(Value::Real(0.5).to_string(), "0.5");
    }

    #[test]
    fn test_value_display_int() {
        assert_eq!(Value::Int(-42).to_string(), "-42");
    }

    #[test]
    fn test_value_methods() {
        assert_eq!(Value::from_num(2.5), Value::Real(2.5));
        assert_eq!(Value::Real(2.5).as_f64(), 2.5);
        assert_eq!(Value::Int(-42).as_f64(), -42.0);
    }

    #[test]
    fn test_format_value_real() {
        assert_eq!(format_value(&Value::Real(1.9), Base::Dec), "1.9");
        assert_eq!(format_value(&Value::Real(1.9), Base::Hex), "1.9");
        assert_eq!(format_value(&Value::Real(1.9), Base::Oct), "1.9");
        assert_eq!(format_value(&Value::Real(1.9), Base::Bin), "1.9");
    }

    #[test]
    fn test_format_value_int() {
        // Decimale con segno
        assert_eq!(format_value(&Value::Int(255), Base::Dec), "255");
        assert_eq!(format_value(&Value::Int(-255), Base::Dec), "-255");

        // Esadecimale (parola a 64 bit senza segno)
        assert_eq!(format_value(&Value::Int(255), Base::Hex), "FF");
        assert_eq!(
            format_value(&Value::Int(-255), Base::Hex),
            "FFFFFFFFFFFFFF01"
        );
        assert_eq!(format_value(&Value::Int(-1), Base::Hex), "FFFFFFFFFFFFFFFF");

        // Ottale
        assert_eq!(format_value(&Value::Int(255), Base::Oct), "377");
        assert_eq!(
            format_value(&Value::Int(-255), Base::Oct),
            "1777777777777777777401"
        );

        // Binario
        assert_eq!(format_value(&Value::Int(255), Base::Bin), "11111111");
        assert_eq!(
            format_value(&Value::Int(-255), Base::Bin),
            "1111111111111111111111111111111111111111111111111111111100000001"
        );
    }

    #[test]
    fn test_char_for() {
        assert_eq!(char_for(&Value::Int(65)), Some('A'));
        assert_eq!(char_for(&Value::Int(0x1F600)), Some('😀'));
        assert_eq!(char_for(&Value::Int(-1)), None);
        assert_eq!(char_for(&Value::Int(0x110000)), None);
        assert_eq!(char_for(&Value::Int(0xD800)), None); // surrogate
        assert_eq!(char_for(&Value::Real(65.0)), None);
    }

    #[test]
    fn test_format_value_styled_discriminative_values() {
        let v_third = Value::Real(1.0 / 3.0);
        let v_12345 = Value::Real(12345.678);
        let v_small = Value::Real(0.000123);
        let v_1e20 = Value::Real(1e20);

        // 1. Norm (rappresentazione più corta, comportamento predefinito invariato)
        let norm = DisplayStyle {
            format: DisplayFormat::Norm,
            decimals: 4,
            max_denominator: 1000,
        };
        assert_eq!(
            format_value_styled(&v_third, Base::Dec, norm),
            "0.3333333333333333"
        );
        assert_eq!(format_value_styled(&v_12345, Base::Dec, norm), "12345.678");
        assert_eq!(format_value_styled(&v_small, Base::Dec, norm), "0.000123");
        assert_eq!(
            format_value_styled(&v_1e20, Base::Dec, norm),
            "100000000000000000000"
        );

        // 2. Fix 2 (esattamente 2 decimali arrotondati, 1e20 ripiega su Norm perché >= 1e12)
        let fix2 = DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 2,
            max_denominator: 1000,
        };
        assert_eq!(format_value_styled(&v_third, Base::Dec, fix2), "0.33");
        assert_eq!(format_value_styled(&v_12345, Base::Dec, fix2), "12345.68");
        assert_eq!(format_value_styled(&v_small, Base::Dec, fix2), "0.00");
        assert_eq!(
            format_value_styled(&v_1e20, Base::Dec, fix2),
            "100000000000000000000"
        );

        // 3. Sci 2 (una cifra prima del punto, 2 dopo, esponente decimale standard)
        let sci2 = DisplayStyle {
            format: DisplayFormat::Sci,
            decimals: 2,
            max_denominator: 1000,
        };
        assert_eq!(format_value_styled(&v_third, Base::Dec, sci2), "3.33e-1");
        assert_eq!(format_value_styled(&v_12345, Base::Dec, sci2), "1.23e4");
        assert_eq!(format_value_styled(&v_small, Base::Dec, sci2), "1.23e-4");
        assert_eq!(format_value_styled(&v_1e20, Base::Dec, sci2), "1.00e20");

        // 4. Eng 2 (esponente multiplo di 3, 2 decimali nella parte significativa)
        let eng2 = DisplayStyle {
            format: DisplayFormat::Eng,
            decimals: 2,
            max_denominator: 1000,
        };
        assert_eq!(format_value_styled(&v_third, Base::Dec, eng2), "333.33e-3");
        assert_eq!(format_value_styled(&v_12345, Base::Dec, eng2), "12.35e3");
        assert_eq!(format_value_styled(&v_small, Base::Dec, eng2), "123.00e-6");
        assert_eq!(format_value_styled(&v_1e20, Base::Dec, eng2), "100.00e18");

        // 5. Frac (approssimazione a frazione)
        let frac1000 = DisplayStyle {
            format: DisplayFormat::Frac,
            decimals: 0,
            max_denominator: 1000,
        };
        assert_eq!(
            format_value_styled(&Value::Real(0.5), Base::Dec, frac1000),
            "1/2"
        );
        assert_eq!(
            format_value_styled(&Value::Real(1.5), Base::Dec, frac1000),
            "1 1/2"
        );
        assert_eq!(
            format_value_styled(&Value::Real(1.0 / 7.0), Base::Dec, frac1000),
            "1/7"
        );
        assert_eq!(
            format_value_styled(&Value::Real(2.5), Base::Dec, frac1000),
            "2 1/2"
        );
        assert_eq!(
            format_value_styled(&Value::Real(-1.25), Base::Dec, frac1000),
            "-1 1/4"
        );
        assert_eq!(
            format_value_styled(&Value::Real(std::f64::consts::PI), Base::Dec, frac1000),
            "3 16/113"
        );
        // Negativi interi: il segno non deve sparire. Misurato sul codice del primo
        // tentativo: `-3` usciva `3` (il ritorno anticipato di `as_fraction` perdeva il segno).
        assert_eq!(
            format_value_styled(&Value::Real(-3.0), Base::Dec, frac1000),
            "-3"
        );
        assert_eq!(
            format_value_styled(&Value::Real(-1.0), Base::Dec, frac1000),
            "-1"
        );
        assert_eq!(
            format_value_styled(&Value::Real(-0.5), Base::Dec, frac1000),
            "-1/2"
        );
        let frac10 = DisplayStyle {
            format: DisplayFormat::Frac,
            decimals: 0,
            max_denominator: 10,
        };
        assert_eq!(
            format_value_styled(&Value::Real(0.123456789), Base::Dec, frac10),
            "1/8"
        );
    }

    #[test]
    fn test_format_value_styled_non_finite_and_integer() {
        let v_nan = Value::Real(f64::NAN);
        let v_inf = Value::Real(f64::INFINITY);
        let v_neginf = Value::Real(f64::NEG_INFINITY);

        for fmt in [
            DisplayFormat::Norm,
            DisplayFormat::Fix,
            DisplayFormat::Sci,
            DisplayFormat::Eng,
        ] {
            let style = DisplayStyle {
                format: fmt,
                decimals: 2,
                max_denominator: 1000,
            };
            assert_eq!(format_value_styled(&v_nan, Base::Dec, style), "NaN");
            assert_eq!(format_value_styled(&v_inf, Base::Dec, style), "inf");
            assert_eq!(format_value_styled(&v_neginf, Base::Dec, style), "-inf");
        }

        // Value::Int continua a mostrarsi come intero, il formato numerico non lo trasforma in decimale
        let v_int = Value::Int(255);
        for fmt in [
            DisplayFormat::Norm,
            DisplayFormat::Fix,
            DisplayFormat::Sci,
            DisplayFormat::Eng,
        ] {
            let style = DisplayStyle {
                format: fmt,
                decimals: 2,
                max_denominator: 1000,
            };
            assert_eq!(format_value_styled(&v_int, Base::Dec, style), "255");
            assert_eq!(format_value_styled(&v_int, Base::Hex, style), "FF");
            assert_eq!(format_value_styled(&v_int, Base::Oct, style), "377");
            assert_eq!(format_value_styled(&v_int, Base::Bin, style), "11111111");
        }
    }

    #[test]
    fn test_format_value_decimals_zero_and_edge_cases() {
        let v_zero = Value::Real(0.0);
        let v_neg_zero = Value::Real(-0.0);
        let v_val = Value::Real(12345.678);

        // Fix 0, Sci 0, Eng 0
        let fix0 = DisplayStyle {
            format: DisplayFormat::Fix,
            decimals: 0,
            max_denominator: 1000,
        };
        let sci0 = DisplayStyle {
            format: DisplayFormat::Sci,
            decimals: 0,
            max_denominator: 1000,
        };
        let eng0 = DisplayStyle {
            format: DisplayFormat::Eng,
            decimals: 0,
            max_denominator: 1000,
        };

        assert_eq!(format_value_styled(&v_zero, Base::Dec, fix0), "0");
        assert_eq!(format_value_styled(&v_neg_zero, Base::Dec, fix0), "0");
        assert_eq!(format_value_styled(&v_zero, Base::Dec, sci0), "0e0");
        assert_eq!(format_value_styled(&v_zero, Base::Dec, eng0), "0e0");

        assert_eq!(format_value_styled(&v_val, Base::Dec, fix0), "12346");
        assert_eq!(format_value_styled(&v_val, Base::Dec, sci0), "1e4");
        assert_eq!(format_value_styled(&v_val, Base::Dec, eng0), "12e3");

        // Riporto di arrotondamento (overflow mantissa a 10 o 1000)
        let v_round_sci = Value::Real(9.996);
        let sci2 = DisplayStyle {
            format: DisplayFormat::Sci,
            decimals: 2,
            max_denominator: 1000,
        };
        assert_eq!(format_value_styled(&v_round_sci, Base::Dec, sci2), "1.00e1");

        let v_round_eng = Value::Real(999.996);
        let eng2 = DisplayStyle {
            format: DisplayFormat::Eng,
            decimals: 2,
            max_denominator: 1000,
        };
        assert_eq!(format_value_styled(&v_round_eng, Base::Dec, eng2), "1.00e3");

        // Negativo
        let v_neg = Value::Real(-12345.678);
        assert_eq!(format_value_styled(&v_neg, Base::Dec, fix0), "-12346");
        assert_eq!(format_value_styled(&v_neg, Base::Dec, sci2), "-1.23e4");
        assert_eq!(format_value_styled(&v_neg, Base::Dec, eng2), "-12.35e3");
    }

    #[test]
    fn test_display_style_indicator_label() {
        assert_eq!(
            DisplayStyle {
                format: DisplayFormat::Norm,
                decimals: 4,
                max_denominator: 1000,
            }
            .indicator_label(),
            None
        );
        assert_eq!(
            DisplayStyle {
                format: DisplayFormat::Fix,
                decimals: 2,
                max_denominator: 1000,
            }
            .indicator_label(),
            Some("FIX 2".to_string())
        );
        assert_eq!(
            DisplayStyle {
                format: DisplayFormat::Sci,
                decimals: 3,
                max_denominator: 1000,
            }
            .indicator_label(),
            Some("SCI 3".to_string())
        );
        assert_eq!(
            DisplayStyle {
                format: DisplayFormat::Eng,
                decimals: 6,
                max_denominator: 1000,
            }
            .indicator_label(),
            Some("ENG 6".to_string())
        );
        assert_eq!(
            DisplayStyle {
                format: DisplayFormat::Frac,
                decimals: 0,
                max_denominator: 1000,
            }
            .indicator_label(),
            Some("FRAC 1000".to_string())
        );
    }
}
