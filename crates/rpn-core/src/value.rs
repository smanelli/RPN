//! Rappresentazione dei valori sullo stack e nei registri.
//!
//! Vedi Fase 8a: `Value { Real(f64), Int(i64) }` e Fase 8c.

use std::fmt;

use crate::engine::Base;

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

/// Formatta un valore in base alla base numerica specificata.
///
/// - `Value::Real(v)`: restituisce la stessa stringa di `{}` su `f64` (le UI formattano con
///   `to_string()` e non devono accorgersi di niente).
/// - `Value::Int(i)` con `Base::Dec`: `i.to_string()` (decimale con segno).
/// - `Value::Int(i)` con `Base::Hex`: rappresentazione della parola a 64 bit in complemento a due,
///   senza segno, in maiuscolo (`format!("{:X}", i as u64)`), quindi `255` → `"FF"` e `-255` → `"FFFFFFFFFFFFFF01"`.
/// - `Value::Int(i)` con `Base::Oct`: parola a 64 bit in complemento a due, senza segno (`format!("{:o}", i as u64)`).
/// - `Value::Int(i)` con `Base::Bin`: parola a 64 bit in complemento a due, senza segno (`format!("{:b}", i as u64)`).
#[must_use]
pub fn format_value(value: &Value, base: Base) -> String {
    match *value {
        Value::Real(v) => format!("{v}"),
        Value::Int(i) => match base {
            Base::Dec => format!("{i}"),
            Base::Hex => format!("{:X}", i as u64),
            Base::Oct => format!("{:o}", i as u64),
            Base::Bin => format!("{:b}", i as u64),
        },
    }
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
}
