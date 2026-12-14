use crate::currency::Currency;
use crate::error::MoneyError;
use crate::money::Money;
use crate::rounding::Rounding;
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

    /// Settles the amount as `Money`, rounding with the mode you choose.
    ///
    /// The mode is always required, even when the value is already whole, so
    /// the same code works for every amount.
    pub fn to_money(&self, rounding: Rounding) -> Result<Money, MoneyError> {
        let toward_zero = self.value.trunc().to_integer();
        let remainder = &self.value - BigRational::from_integer(toward_zero.clone());
        let negative = self.value < BigRational::from_integer(BigInt::from(0));
        let away_from_zero = if negative {
            &toward_zero - 1
        } else {
            &toward_zero + 1
        };

        let minor = if remainder == BigRational::from_integer(BigInt::from(0)) {
            toward_zero
        } else {
            let half = BigRational::new(BigInt::from(1), BigInt::from(2));
            let distance = if negative { -remainder } else { remainder };
            match rounding {
                Rounding::Down => toward_zero,
                Rounding::Up => away_from_zero,
                Rounding::Floor if negative => away_from_zero,
                Rounding::Floor => toward_zero,
                Rounding::Ceiling if negative => toward_zero,
                Rounding::Ceiling => away_from_zero,
                _ if distance < half => toward_zero,
                _ if distance > half => away_from_zero,
                Rounding::HalfUp => away_from_zero,
                Rounding::HalfDown => toward_zero,
                Rounding::HalfEven => {
                    if &toward_zero % 2 == BigInt::from(0) {
                        toward_zero
                    } else {
                        away_from_zero
                    }
                }
            }
        };

        let minor = i64::try_from(minor).map_err(|_| MoneyError::Overflow)?;
        Money::new(minor, self.currency.code)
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

    // to_money: each mode on 2.5, 2.7, -2.5 and -2.7 cents

    fn round(numerator: i64, denominator: i64, rounding: Rounding) -> i64 {
        usd(numerator)
            .to_amount()
            .div(denominator)
            .unwrap()
            .to_money(rounding)
            .unwrap()
            .minor()
    }

    #[test]
    fn rounding_modes_match_python_decimal() {
        use Rounding::*;
        // (mode, 2.5, 2.7, -2.5, -2.7)
        let cases = [
            (Down, 2, 2, -2, -2),
            (Up, 3, 3, -3, -3),
            (Floor, 2, 2, -3, -3),
            (Ceiling, 3, 3, -2, -2),
            (HalfUp, 3, 3, -3, -3),
            (HalfDown, 2, 3, -2, -3),
            (HalfEven, 2, 3, -2, -3),
        ];
        for (mode, a, b, c, d) in cases {
            assert_eq!(round(25, 10, mode), a, "{mode:?} 2.5");
            assert_eq!(round(27, 10, mode), b, "{mode:?} 2.7");
            assert_eq!(round(-25, 10, mode), c, "{mode:?} -2.5");
            assert_eq!(round(-27, 10, mode), d, "{mode:?} -2.7");
        }
    }

    #[test]
    fn half_even_rounds_ties_to_even() {
        assert_eq!(round(35, 10, Rounding::HalfEven), 4);
        assert_eq!(round(45, 10, Rounding::HalfEven), 4);
    }

    #[test]
    fn whole_amount_is_unchanged_by_every_mode() {
        use Rounding::*;
        for mode in [Down, Up, Floor, Ceiling, HalfUp, HalfDown, HalfEven] {
            assert_eq!(round(1050, 1, mode), 1050, "{mode:?}");
        }
    }

    #[test]
    fn third_of_a_hundred_dollars() {
        assert_eq!(round(10000, 3, Rounding::HalfEven), 3333);
        assert_eq!(round(10000, 3, Rounding::Up), 3334);
    }

    #[test]
    fn to_money_overflow_is_error() {
        let huge = usd(i64::MAX).to_amount().mul(2);
        assert_eq!(huge.to_money(Rounding::Down), Err(MoneyError::Overflow));
    }

    #[test]
    fn to_money_keeps_the_currency() {
        let jpy = Money::new(1000, "JPY").unwrap().to_amount().div(3).unwrap();
        let money = jpy.to_money(Rounding::HalfEven).unwrap();
        assert_eq!(money.currency().code, "JPY");
        assert_eq!(money.minor(), 333);
    }
}
