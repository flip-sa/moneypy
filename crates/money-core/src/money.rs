use crate::currency::Currency;
use crate::error::MoneyError;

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
}
