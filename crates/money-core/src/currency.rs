#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Currency {
    pub code: &'static str,
    pub name: &'static str,
    pub decimals: u8,
    pub historical: bool,
}

const CURRENCIES: [Currency; 5] = [
    Currency {
        code: "USD",
        name: "US Dollar",
        decimals: 2,
        historical: false,
    },
    Currency {
        code: "EUR",
        name: "Euro",
        decimals: 2,
        historical: false,
    },
    Currency {
        code: "JPY",
        name: "Yen",
        decimals: 0,
        historical: false,
    },
    Currency {
        code: "KWD",
        name: "Kuwaiti Dinar",
        decimals: 3,
        historical: false,
    },
    Currency {
        code: "HRK",
        name: "Kuna",
        decimals: 2,
        historical: true,
    },
];

impl Currency {
    pub fn from_code(code: &str) -> Option<Currency> {
        for currency in CURRENCIES.iter() {
            if currency.code == code {
                return Some(*currency);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usd_has_two_decimals() {
        let usd = Currency::from_code("USD").unwrap();
        assert_eq!(usd.decimals, 2);
    }

    #[test]
    fn kwd_has_three_decimals() {
        let kwd = Currency::from_code("KWD").unwrap();
        assert_eq!(kwd.decimals, 3);
    }

    #[test]
    fn yen_currency_name() {
        let yen = Currency::from_code("JPY").unwrap();
        assert_eq!(yen.name, "Yen");
    }

    #[test]
    fn historical_currency_is_historical() {
        let hrk = Currency::from_code("HRK").unwrap();
        assert!(hrk.historical);
    }

    #[test]
    fn lowercase_code_is_none() {
        assert_eq!(Currency::from_code("usd"), None);
    }

    #[test]
    fn unknown_code_is_none() {
        assert_eq!(Currency::from_code("XYZ"), None);
    }
}
