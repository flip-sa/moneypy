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
}
