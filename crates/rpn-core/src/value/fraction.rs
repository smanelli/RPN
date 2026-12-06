//! Conversione da `f64` a frazione approssimata con le frazioni continue.
// Vedi [Stack Overflow](https://stackoverflow.com/a/5124232/9859518).

const MAX_ITERATIONS: u32 = 10;

#[must_use]
pub fn as_fraction(v: f64, max_denominator: u16) -> Option<(i64, u64, u64)> {
    if v.is_nan() || v.is_infinite() {
        return None;
    }
    if v.abs() > 1e12 {
        return None;
    }
    let max_q = i64::from(max_denominator);

    let sign = if v.is_sign_negative() { -1.0 } else { 1.0 };
    let x = v.abs();

    let integer_part = x.trunc() as i64;
    let mut x = x.fract();

    if x < f64::EPSILON {
        // Il segno va applicato anche qui: `integer_part` viene da `x.abs()`, quindi un
        // intero negativo usciva positivo (misurato: -3 -> "3" in formato Frac).
        let signed_integer = if v.is_sign_negative() {
            -integer_part
        } else {
            integer_part
        };
        return Some((signed_integer, 0, 1));
    }

    let mut p0 = 0i64;
    let mut q0 = 1i64;
    let mut p1 = 1i64;
    let mut q1 = 0i64;

    for _ in 0..MAX_ITERATIONS {
        let a = x.trunc() as i64;
        let q2 = q0 + a * q1;

        if q2 > max_q {
            break;
        }

        let p2 = p0 + a * p1;
        p0 = p1;
        q0 = q1;
        p1 = p2;
        q1 = q2;

        if (x - (a as f64)).abs() < f64::EPSILON {
            break;
        }
        x = 1.0 / (x - (a as f64));
    }

    let (p, q) = if (q0 + q1) <= max_q {
        let k = (max_q - q0) / q1;
        let p2 = p0 + k * p1;
        let q2 = q0 + k * q1;

        if (p2 as f64 / q2 as f64 - v.abs().fract()).abs()
            <= (p1 as f64 / q1 as f64 - v.abs().fract()).abs()
        {
            (p2, q2)
        } else {
            (p1, q1)
        }
    } else {
        (p1, q1)
    };

    if q == 0 {
        None
    } else {
        Some((integer_part * sign as i64, p as u64, q as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_as_fraction() {
        // Casi semplici
        assert_eq!(as_fraction(0.5, 1000), Some((0, 1, 2)));
        assert_eq!(as_fraction(1.5, 1000), Some((1, 1, 2)));
        assert_eq!(as_fraction(0.142857142857, 1000), Some((0, 1, 7)));
        assert_eq!(as_fraction(2.5, 1000), Some((2, 1, 2)));
        assert_eq!(as_fraction(-1.25, 1000), Some((-1, 1, 4)));

        // Approssimazioni di pi
        assert_eq!(as_fraction(std::f64::consts::PI, 1000), Some((3, 16, 113)));
        assert_eq!(as_fraction(std::f64::consts::PI, 10), Some((3, 1, 7)));

        // Interi
        assert_eq!(as_fraction(2.0, 1000), Some((2, 0, 1)));

        // Frazione esatta
        assert_eq!(as_fraction(1.0 / 3.0, 10), Some((0, 1, 3)));

        // Caso da calcolare
        assert_eq!(as_fraction(0.123456789, 10), Some((0, 1, 8)));
    }
}
