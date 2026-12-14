use crate::currency::Currency;
use crate::error::MoneyError;
use crate::money::Money;
use num_bigint::BigInt;
use num_rational::BigRational;

/// An exact amount in the middle of a calculation, in minor units of its currency.
///
/// Unlike `Money`, an `Amount` can hold fractions of a minor unit (a third of a
/// cent, for example). It is never rounded on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amount {
    value: BigRational,
    currency: Currency,
}

impl Amount {
    pub fn currency(&self) -> Currency {
        self.currency
    }

    /// Multiplies by a whole number. Exact, so it cannot lose a fraction.
    pub fn mul(&self, factor: i64) -> Amount {
        Amount {
            value: &self.value * BigRational::from_integer(BigInt::from(factor)),
            currency: self.currency,
        }
    }

    /// Divides by a whole number. Exact: `USD 100.00 / 3` keeps the 1/3.
    pub fn div(&self, divisor: i64) -> Result<Amount, MoneyError> {
        if divisor == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        Ok(Amount {
            value: &self.value / BigRational::from_integer(BigInt::from(divisor)),
            currency: self.currency,
        })
    }

    /// True when the amount is a whole number of minor units.
    pub fn is_whole(&self) -> bool {
        self.value.is_integer()
    }
}

impl Money {
    /// The same value as an exact `Amount`, ready for calculations.
    pub fn to_amount(&self) -> Amount {
        Amount {
            value: BigRational::from_integer(BigInt::from(self.minor())),
            currency: self.currency(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usd(minor: i64) -> Money {
        Money::new(minor, "USD").unwrap()
    }

    #[test]
    fn money_to_amount_is_whole() {
        let amount = usd(1050).to_amount();
        assert!(amount.is_whole());
        assert_eq!(amount.currency().code, "USD");
    }

    #[test]
    fn divide_keeps_the_fraction() {
        let third = usd(10000).to_amount().div(3).unwrap();
        assert!(!third.is_whole());
    }

    #[test]
    fn divide_then_multiply_is_exact() {
        let back = usd(10000).to_amount().div(3).unwrap().mul(3);
        assert_eq!(back, usd(10000).to_amount());
    }

    #[test]
    fn divide_by_zero_is_error() {
        assert_eq!(
            usd(10000).to_amount().div(0),
            Err(MoneyError::DivisionByZero)
        );
    }

    #[test]
    fn many_divisions_stay_exact() {
        let mut amount = usd(10000).to_amount();
        for _ in 0..365 {
            amount = amount.div(365).unwrap();
        }
        for _ in 0..365 {
            amount = amount.mul(365);
        }
        assert_eq!(amount, usd(10000).to_amount());
    }
}
