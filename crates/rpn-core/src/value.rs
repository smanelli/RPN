//! Rappresentazione dei valori sullo stack e nei registri.
//!
//! Vedi Fase 8a: `Value { Real(f64), Int(i64) }`.

use std::fmt;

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
}
