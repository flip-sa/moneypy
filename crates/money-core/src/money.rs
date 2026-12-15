use crate::currency::Currency;
use crate::error::MoneyError;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money {
    minor: i64,
    currency: Currency,
}

impl Money {
    /// Creates a `Money` from an amount in minor units (cents for USD).
    ///
    /// ```
    /// use money_core::money::Money;
    ///
    /// let price = Money::new(1050, "USD").unwrap(); // USD 10.50
    /// assert_eq!(price.minor(), 1050);
    /// ```
    ///
    /// Decimal numbers are rejected by the compiler, so this does not build:
    ///
    /// ```compile_fail
    /// use money_core::money::Money;
    ///
    /// Money::new(10.50, "USD");
    /// ```
    pub fn new(minor: i64, code: &str) -> Result<Money, MoneyError> {
        match Currency::from_code(code) {
            Some(currency) => Ok(Money { minor, currency }),
            None => Err(MoneyError::UnknownCurrency),
        }
    }

    /// Creates a `Money` from a decimal amount written as text.
    ///
    /// Accepts an optional leading `-`, digits, and an optional `.` followed
    /// by digits. Fewer decimals than the currency has are fine (`"10.5"` in
    /// USD is 1050); more are an error, never a silent rounding.
    ///
    /// ```
    /// use money_core::money::Money;
    ///
    /// assert_eq!(Money::parse("199.90", "USD").unwrap().minor(), 19990);
    /// assert!(Money::parse("10.005", "USD").is_err());
    /// ```
    pub fn parse(text: &str, code: &str) -> Result<Money, MoneyError> {
        let currency = Currency::from_code(code).ok_or(MoneyError::UnknownCurrency)?;
        let decimals = currency.decimals as usize;

        let (negative, number) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };

        let (whole, fraction) = match number.split_once('.') {
            Some((whole, fraction)) => {
                if fraction.is_empty() {
                    return Err(MoneyError::InvalidFormat);
                }
                (whole, fraction)
            }
            None => (number, ""),
        };

        if whole.is_empty() || !all_digits(whole) || !all_digits(fraction) {
            return Err(MoneyError::InvalidFormat);
        }
        if fraction.len() > decimals {
            return Err(MoneyError::TooManyDecimals);
        }

        let mut minor: i64 = 0;
        let padding = "0".repeat(decimals - fraction.len());
        for c in whole.chars().chain(fraction.chars()).chain(padding.chars()) {
            let digit = c.to_digit(10).unwrap() as i64;
            let signed = if negative { -digit } else { digit };
            minor = minor
                .checked_mul(10)
                .and_then(|value| value.checked_add(signed))
                .ok_or(MoneyError::Overflow)?;
        }

        Ok(Money { minor, currency })
    }

    pub fn minor(&self) -> i64 {
        self.minor
    }

    pub fn currency(&self) -> Currency {
        self.currency
    }

    pub fn checked_add(self, other: Money) -> Result<Money, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::CurrencyMismatch);
        }
        match self.minor.checked_add(other.minor) {
            Some(minor) => Ok(Money {
                minor,
                currency: self.currency,
            }),
            None => Err(MoneyError::Overflow),
        }
    }

    pub fn checked_sub(self, other: Money) -> Result<Money, MoneyError> {
        if self.currency != other.currency {
            return Err(MoneyError::CurrencyMismatch);
        }
        match self.minor.checked_sub(other.minor) {
            Some(minor) => Ok(Money {
                minor,
                currency: self.currency,
            }),
            None => Err(MoneyError::Overflow),
        }
    }
}

pub(crate) fn all_digits(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit())
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let code = self.currency.code;
        let decimals = self.currency.decimals as u32;

        if decimals == 0 {
            return write!(f, "{} {}", code, self.minor);
        }

        let sign = if self.minor < 0 { "-" } else { "" };
        let abs = self.minor.unsigned_abs();
        let divisor = 10_u64.pow(decimals);
        let whole = abs / divisor;
        let fraction = abs % divisor;

        write!(
            f,
            "{} {}{}.{:0width$}",
            code,
            sign,
            whole,
            fraction,
            width = decimals as usize
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_with_known_currency() {
        let money = Money::new(100, "USD").unwrap();
        assert_eq!(money.minor(), 100);
        assert_eq!(money.currency().code, "USD");
    }

    #[test]
    fn new_with_unknown_currency() {
        let result = Money::new(100, "XYZ");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), MoneyError::UnknownCurrency);
    }

    #[test]
    fn new_accepts_negative_amounts() {
        let refund = Money::new(-500, "USD").unwrap();
        assert_eq!(refund.minor(), -500);
    }

    #[test]
    fn zero_minor() {
        let result = Money::new(0, "USD");
        assert!(result.is_ok());
    }

    #[test]
    fn new_with_zero_decimal_currency() {
        let money = Money::new(1050, "JPY").unwrap();
        assert_eq!(money.minor(), 1050);
        assert_eq!(money.currency().decimals, 0);
    }

    #[test]
    fn add_same_currency() {
        let a = Money::new(1050, "USD").unwrap();
        let b = Money::new(200, "USD").unwrap();
        let sum = a.checked_add(b).unwrap();
        assert_eq!(sum.minor(), 1250);
    }

    #[test]
    fn add_different_currencies_is_error() {
        let usd = Money::new(1050, "USD").unwrap();
        let jpy = Money::new(200, "JPY").unwrap();
        assert_eq!(usd.checked_add(jpy), Err(MoneyError::CurrencyMismatch));
    }

    #[test]
    fn add_overflow_is_error() {
        let max = Money::new(i64::MAX, "USD").unwrap();
        let one = Money::new(1, "USD").unwrap();
        assert_eq!(max.checked_add(one), Err(MoneyError::Overflow));
    }

    #[test]
    fn sub_same_currency() {
        let a = Money::new(1050, "USD").unwrap();
        let b = Money::new(200, "USD").unwrap();
        let difference = a.checked_sub(b).unwrap();
        assert_eq!(difference.minor(), 850);
    }

    #[test]
    fn sub_can_go_negative() {
        let a = Money::new(300, "USD").unwrap();
        let b = Money::new(500, "USD").unwrap();
        let difference = a.checked_sub(b).unwrap();
        assert_eq!(difference.minor(), -200);
    }

    #[test]
    fn sub_different_currencies_is_error() {
        let usd = Money::new(1050, "USD").unwrap();
        let jpy = Money::new(200, "JPY").unwrap();
        assert_eq!(usd.checked_sub(jpy), Err(MoneyError::CurrencyMismatch));
    }

    #[test]
    fn sub_overflow_is_error() {
        let min = Money::new(i64::MIN, "USD").unwrap();
        let one = Money::new(1, "USD").unwrap();
        assert_eq!(min.checked_sub(one), Err(MoneyError::Overflow));
    }

    #[test]
    fn display_shows_code_and_amount() {
        let money = Money::new(1050, "JPY").unwrap();
        assert_eq!(format!("{}", money), "JPY 1050");
    }

    #[test]
    fn display_usd() {
        let money = Money::new(19990, "USD").unwrap();
        assert_eq!(money.to_string(), "USD 199.90");
    }

    #[test]
    fn display_kwd_three_decimals() {
        let money = Money::new(1234, "KWD").unwrap();
        assert_eq!(money.to_string(), "KWD 1.234");
    }

    #[test]
    fn display_pads_fraction_with_zeros() {
        let money = Money::new(5, "USD").unwrap();
        assert_eq!(money.to_string(), "USD 0.05");
    }

    #[test]
    fn display_negative() {
        let money = Money::new(-500, "USD").unwrap();
        assert_eq!(money.to_string(), "USD -5.00");
    }

    #[test]
    fn display_negative_below_one() {
        let money = Money::new(-50, "USD").unwrap();
        assert_eq!(money.to_string(), "USD -0.50");
    }

    #[test]
    fn display_minimum_value() {
        let money = Money::new(i64::MIN, "USD").unwrap();
        assert_eq!(money.to_string(), "USD -92233720368547758.08");
    }

    // parse: valid input

    #[test]
    fn parse_usd() {
        assert_eq!(Money::parse("199.90", "USD").unwrap().minor(), 19990);
    }

    #[test]
    fn parse_fewer_decimals_than_currency() {
        assert_eq!(Money::parse("10.5", "USD").unwrap().minor(), 1050);
    }

    #[test]
    fn parse_without_decimal_point() {
        assert_eq!(Money::parse("10", "USD").unwrap().minor(), 1000);
    }

    #[test]
    fn parse_negative() {
        assert_eq!(Money::parse("-5.00", "USD").unwrap().minor(), -500);
    }

    #[test]
    fn parse_jpy() {
        assert_eq!(Money::parse("1050", "JPY").unwrap().minor(), 1050);
    }

    #[test]
    fn parse_kwd() {
        assert_eq!(Money::parse("1.234", "KWD").unwrap().minor(), 1234);
    }

    #[test]
    fn parse_minimum_value() {
        let money = Money::parse("-92233720368547758.08", "USD").unwrap();
        assert_eq!(money.minor(), i64::MIN);
    }

    #[test]
    fn parse_then_display_round_trips() {
        let money = Money::parse("199.90", "USD").unwrap();
        assert_eq!(money.to_string(), "USD 199.90");
    }

    // parse: invalid input

    #[test]
    fn parse_too_many_decimals_is_error() {
        assert_eq!(
            Money::parse("10.005", "USD"),
            Err(MoneyError::TooManyDecimals)
        );
    }

    #[test]
    fn parse_decimals_in_jpy_is_error() {
        assert_eq!(
            Money::parse("10.5", "JPY"),
            Err(MoneyError::TooManyDecimals)
        );
    }

    #[test]
    fn parse_invalid_formats_are_errors() {
        for text in [
            "", "abc", "10.", ".5", "1,50", "--5", "-", "1.2.3", "+5", " 10", "١٢",
        ] {
            assert_eq!(
                Money::parse(text, "USD"),
                Err(MoneyError::InvalidFormat),
                "input: {text:?}"
            );
        }
    }

    #[test]
    fn parse_unknown_currency_is_error() {
        assert_eq!(
            Money::parse("199.90", "XYZ"),
            Err(MoneyError::UnknownCurrency)
        );
    }

    #[test]
    fn parse_overflow_is_error() {
        assert_eq!(
            Money::parse("92233720368547758.08", "USD"),
            Err(MoneyError::Overflow)
        );
    }
}
