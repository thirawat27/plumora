//! Works out sums such as `2 * (3 + 4)`.

use crate::number;

/// So deep may brackets be in each other.
const DEEPEST: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sign {
    Number(f64),
    Plus,
    Minus,
    Times,
    Over,
    Power,
    Percent,
    Root,
    Open,
    Close,
}

/// What a sum comes to, and whether there was anything to work out: a number alone is none.
pub(crate) fn work_out(text: &str) -> Option<(f64, bool)> {
    let signs = signs(text)?;
    let is_sum = signs.iter().any(|sign| !matches!(sign, Sign::Number(_) | Sign::Open | Sign::Close));
    let is_sum = is_sum || signs.iter().filter(|sign| matches!(sign, Sign::Number(_))).count() > 1;
    let mut reader = Reader { signs: &signs, place: 0, deep: 0 };
    let number = reader.sum()?;
    (reader.place == signs.len() && number.is_finite()).then_some((number, is_sum))
}

fn signs(text: &str) -> Option<Vec<Sign>> {
    let mut all = Vec::new();
    let mut rest = text.trim_start();
    while let Some(first) = rest.chars().next() {
        let (sign, long) = if let Some((number, long)) = number::read(rest) {
            (Sign::Number(number), long)
        } else if rest.starts_with("**") {
            (Sign::Power, 2)
        } else if rest.starts_with("sqrt") {
            (Sign::Root, 4)
        } else if rest.starts_with("pi") {
            (Sign::Number(std::f64::consts::PI), 2)
        } else {
            let sign = match first {
                '+' => Sign::Plus,
                '-' | '−' | '–' => Sign::Minus,
                '*' | '×' | '·' | 'x' | 'X' => Sign::Times,
                '/' | '÷' | ':' => Sign::Over,
                '^' => Sign::Power,
                '%' | '٪' => Sign::Percent,
                '√' => Sign::Root,
                'π' => Sign::Number(std::f64::consts::PI),
                '(' => Sign::Open,
                ')' => Sign::Close,
                _ => return None,
            };
            (sign, first.len_utf8())
        };
        // `1 2` is not twelve, and nothing else either.
        let is_digits = matches!(sign, Sign::Number(_)) && !matches!(first, 'p' | 'π');
        if is_digits && matches!(all.last(), Some(Sign::Number(_))) {
            return None;
        }
        all.push(sign);
        rest = rest[long..].trim_start();
    }
    Some(all)
}

struct Reader<'a> {
    signs: &'a [Sign],
    place: usize,
    deep: usize,
}

impl Reader<'_> {
    fn next(&self) -> Option<Sign> {
        self.signs.get(self.place).copied()
    }

    fn take(&mut self, sign: Sign) -> bool {
        let is_there = self.next() == Some(sign);
        self.place += usize::from(is_there);
        is_there
    }

    fn sum(&mut self) -> Option<f64> {
        let mut sum = self.product()?.0;
        loop {
            let sign = if self.take(Sign::Plus) {
                1.0
            } else if self.take(Sign::Minus) {
                -1.0
            } else {
                return Some(sum);
            };
            let (more, is_percent) = self.product()?;
            // 200 + 10% is a tenth more, as on every calculator.
            sum += sign * if is_percent { sum * more } else { more };
        }
    }

    /// Says whether it is only a number of percent.
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut product, mut is_percent) = self.negative()?;
        loop {
            if self.take(Sign::Times) {
                product *= self.negative()?.0;
            } else if self.take(Sign::Over) {
                product /= self.negative()?.0;
            } else if matches!(self.next(), Some(Sign::Open | Sign::Root | Sign::Number(_))) {
                product *= self.power()?.0;
            } else {
                return Some((product, is_percent));
            }
            is_percent = false;
        }
    }

    fn negative(&mut self) -> Option<(f64, bool)> {
        let mut is_negative = false;
        while matches!(self.next(), Some(Sign::Minus | Sign::Plus)) {
            is_negative ^= self.next() == Some(Sign::Minus);
            self.place += 1;
        }
        let (number, is_percent) = self.power()?;
        Some((if is_negative { -number } else { number }, is_percent))
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        let (number, is_percent) = self.one()?;
        if !self.take(Sign::Power) {
            return Some((number, is_percent));
        }
        // 2^3^2 begins at its end.
        let power = self.deeper(Self::negative)?.0;
        Some((number.powf(power), false))
    }

    fn one(&mut self) -> Option<(f64, bool)> {
        let mut number = match self.next()? {
            Sign::Number(number) => {
                self.place += 1;
                number
            }
            Sign::Open => {
                self.place += 1;
                let inside = self.deeper(Self::sum)?;
                // The last ones are often not typed yet.
                (self.take(Sign::Close) || self.next().is_none()).then_some(inside)?
            }
            Sign::Root => {
                self.place += 1;
                self.deeper(Self::one)?.0.sqrt()
            }
            _ => return None,
        };
        let mut is_percent = false;
        while self.take(Sign::Percent) {
            (number, is_percent) = (number / 100.0, true);
        }
        Some((number, is_percent))
    }

    fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        self.deep += 1;
        let inside = if self.deep > DEEPEST { None } else { read(self) };
        self.deep -= 1;
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::work_out;

    fn sum(text: &str) -> Option<String> {
        work_out(text).filter(|(_, is_sum)| *is_sum).map(|(number, _)| crate::number::write(number))
    }

    #[test]
    fn sums_are_worked_out_in_the_right_order() {
        for (text, result) in [
            ("12*3", "36"),
            ("1 + 2 * 3", "7"),
            ("(1 + 2) × 3", "9"),
            ("2(3+4)", "14"),
            ("(1+2)(3+4)", "21"),
            ("10 / 4", "2.5"),
            ("7-3-2", "2"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("2**-1", "0.5"),
            ("3x4", "12"),
            ("0.1+0.2", "0.3"),
            ("--5", "5"),
            ("sqrt(16)+√9", "7"),
            ("2pi", "6.28318530718"),
            ("1,000.5 + 1", "1001.5"),
            ("๑๒ × ๓", "36"),
            ("١٢ ÷ ٣", "4"),
            ("(1+2", "3"),
        ] {
            assert_eq!(sum(text).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn percent_is_what_a_calculator_makes_of_it() {
        for (text, result) in [("200+10%", "220"), ("200 - 10%", "180"), ("200*10%", "20"), ("50%", "0.5")] {
            assert_eq!(sum(text).as_deref(), Some(result), "{text}");
        }
    }

    #[test]
    fn what_is_no_sum_has_no_result() {
        for text in [
            "", " ", "12", "(12)", "1/0", "0/0", "√-1", "sqrt", "5+", "*5", "1 2", "()", "1+2)", "a+b", "2^99999", "x",
            "pi", "1.2.3+1", "+", "-", "🙂+1", "%",
        ] {
            assert_eq!(sum(text), None, "{text}");
        }
        assert_eq!(sum(&("(".repeat(100_000) + "1+1")), None);
        assert_eq!(sum(&("2^".repeat(100_000) + "1")), None);
        assert_eq!(sum(&("√".repeat(100_000) + "1")), None);
        assert_eq!(sum(&("-".repeat(100_001) + "1")).as_deref(), Some("-1"));
    }
}
