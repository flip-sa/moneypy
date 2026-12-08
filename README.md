<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <img alt="moneypy" src="docs/assets/logo-light.svg" width="420">
  </picture>
</p>

[![License: MIT](https://img.shields.io/github/license/flip-sa/moneypy)](LICENSE)
[![Status: pre-alpha](https://img.shields.io/badge/status-pre--alpha-orange)](#status)

**A money type for Python that stores integer minor units and never rounds unless your code says how.**

If you work with money, you probably store integer cents already. The bugs tend to come from the rules around them, which end up re-implemented all over a codebase: how many decimal places a currency has, and which number each payment provider expects (ISO 4217 says 0 for ISK, Stripe expects 2); how and when to round; how much precision to keep in the middle of an interest or FX calculation; and who gets the leftover cent in a split. When two parts of the code answer these differently, an invoice shows one amount and the payment provider charges another.

*moneypy* puts those rules in one place and makes them part of the types. It separates two things that plain numbers mix up: **money you can pay**, always whole cents in a known currency, and **a calculation in progress**, which keeps full precision (a 2.9% fee on USD 19.99 is USD 0.57971). A calculation becomes payable money only when your code says how to round it, so if your code passes an unrounded value where payable money is expected, your type checker flags it before it reaches a payment provider or a database.

<div align="center">

[Design decisions](DECISIONS.md) ·
[Integrations](#integrations) ·
[Why not py-moneyed?](#why-not-py-moneyed) ·
[Limitations](#limitations) ·
[Issues](https://github.com/flip-sa/moneypy/issues)

</div>

## At a glance

```python
price = Money(19990, "USD")                       # whole minor units: USD 199.90
fee = price * Decimal("0.029")                    # Amount: exact, not payable yet
fee.to_money(rounding=ROUND_HALF_UP)              # Money(580, "USD"): you chose how to round
price + Money(1000, "EUR")                        # CurrencyMismatchError
Money(10000, "USD").split(3, remainder=FIRST)     # [USD 33.34, USD 33.33, USD 33.33]
```

## Status

Under development and not published yet. Everything in this README is the design target and may change. Features are released gradually; each one is marked with the version it is planned for (see the [Roadmap](#roadmap)). Feedback on the design is very welcome (see [Contributing](#contributing)).

## A longer tour

```python
from decimal import Decimal
from moneypy import Money, MinorUnits, ROUND_HALF_EVEN, ROUND_HALF_UP, FIRST, LARGEST_REMAINDER

# Money is always whole minor units
price = Money(19990, "USD")                 # 19990 cents = USD 199.90
price.minor                                 # 19990
price.decimal                               # Decimal("199.90")
str(price)                                  # "USD 199.90"
Money(1050, "JPY")                          # JPY 1050 (JPY has no minor unit)
Money.parse("199.90", "USD")                # from a decimal amount: Money(19990, "USD")

# Bad input fails loudly
Money("199.90", "USD")                      # TypeError: use Money.parse() for decimal amounts
Money.parse(0.1, "USD")                     # TypeError: use str or Decimal, never float
Money.parse("10.005", "USD")                # ValueError: USD has 2 decimal places
Money.parse("10.005", "USD", rounding=ROUND_HALF_UP)   # Money(1001, "USD")

# Currencies don't mix in arithmetic or ordering
price + Money(1000, "USD")                  # Money(20990, "USD")
price + Money(1000, "EUR")                  # CurrencyMismatchError
price < Money(19990, "EUR")                 # CurrencyMismatchError
price == Money(19990, "EUR")                # False: a dollar is not a euro
price.strict_eq(Money(19990, "EUR"))        # CurrencyMismatchError: opt-in strictness

# Calculate exactly, settle explicitly
interest = price * Decimal("0.0137")        # Amount: exact intermediate value, not Money
interest.to_money(rounding=ROUND_HALF_EVEN) # Money(274, "USD")
interest.to_money()                         # TypeError: rounding is required

# Convert with a rate you provide (moneypy doesn't fetch rates)
sek = price.convert(Decimal("10.4372"), to="SEK")   # Amount: exact, the rate is never rounded
sek.to_money(rounding=ROUND_HALF_EVEN)              # Money(208640, "SEK")

# A fee and the rest: no cent lost
total = Money(10000, "USD")
fee = (total / 3).to_money(rounding=ROUND_HALF_EVEN)   # USD 33.33
net = total - fee                                      # USD 66.67

# Split between several parties: you choose who gets the leftover cents
total.split(3, remainder=FIRST)             # [USD 33.34, USD 33.33, USD 33.33]
seller, platform, affiliate = Money(9999, "USD").allocate(
    [70, 20, 10], remainder=LARGEST_REMAINDER)          # USD 69.99, USD 20.00, USD 10.00
Money(-10000, "USD").split(3, remainder=FIRST)          # [USD -33.34, USD -33.33, USD -33.33]: refunds mirror charges

# Talk to payment providers in their own units (0.2)
stripe = MinorUnits({"ISK": 2, "UGX": 2})   # the exceptions your provider documents
stripe.minor(Money(5, "ISK"))               # 500: Stripe expects ISK with 2 decimals; ISO says 0
```

## Calculate with `Amount`, settle with `Money`

`Money` is an amount you can pay: whole minor units, nothing more. `Amount` is a calculation in progress: exact, with as much precision as it needs, and it can't be paid until you say how to round it.

```python
def charge(customer: Customer, amount: Money) -> None: ...

fee = order_total * Decimal("0.029")                     # Amount, e.g. USD 0.57971
charge(customer, fee)                                    # type error: Amount is not Money
charge(customer, fee.to_money(rounding=ROUND_HALF_UP))   # USD 0.58, and the rounding rule is in the code
```

With plain `int` or `Decimal`, `charge(customer, fee)` type-checks, and the unrounded value reaches your payment provider or your database, which round it their own way.

## Payment providers (0.2)

Payment APIs take amounts in minor units, but they don't always agree with ISO 4217 on how many decimal places a currency has. Stripe expects ISK and UGX as if they had 2 decimals; Adyen publishes its own table, which differs from ISO for CLP, CVE, IDR and ISK. Code that multiplies by `10 ** iso_exponent` works until the first customer in one of those currencies.

`MinorUnits` puts that conversion in one place. You declare the exceptions your provider documents; moneypy converts in both directions and rejects values the provider can't represent:

```python
stripe = MinorUnits({"ISK": 2, "UGX": 2})   # from Stripe's currency docs

stripe.minor(Money(5, "ISK"))       # 500
stripe.money(500, "ISK")            # Money(5, "ISK")
stripe.money(550, "ISK")            # ValueError: 550 is not a whole number of ISK
stripe.minor(Money(1050, "USD"))    # 1050: no exception declared, ISO applies
```

moneypy doesn't ship provider tables yet: an outdated table would produce wrong amounts, which is worse than no table. Maintained tables for the main providers, with automated checks against their documentation, are planned for a later version.

## Integrations

Amounts leave your code through JSON, dataframes and databases, and that is usually where `float` and implicit rounding get in. moneypy will ship two extensions:

- **Pydantic** (and so **FastAPI**), in 0.2: `Money` fields serialize as `{"amount": "199.90", "currency": "USD"}`, a decimal string like PayPal's API uses, and parse back through `Money.parse()`, so `"10.005"` in a request is rejected as a validation error.

  ```python
  class Invoice(BaseModel):
      id: int
      total: Money

  Invoice.model_validate_json('{"id": 1, "total": {"amount": "199.90", "currency": "USD"}}')
  # Invoice(id=1, total=Money(19990, "USD"))
  ```

- **Polars** (`pip install moneypy[polars]`), in 0.3: the same rules applied to whole columns, computed in the Rust core without a Python object per row. Useful for reconciliation, backtests and batch billing over millions of rows.

  ```python
  df.with_columns(
      fee=pl.col("amount").money.mul(Decimal("0.029"), currency=pl.col("currency"), rounding=ROUND_HALF_UP),
  )
  ```

  `amount` holds integer minor units and `currency` the ISO code of each row, so every row rounds with its own currency's decimal places. The exact API is still being designed.

From 0.4, values that aren't payable yet, such as interest accruing daily and charged monthly, can be stored as an `Amount` too, in a format you pick per field: exact (numerator and denominator) or a decimal rounded at a precision you choose. There is no default; see [decision 19](DECISIONS.md#19-storing-an-amount-three-formats-always-chosen-explicitly-04).

Database mapping (SQLAlchemy) is planned after the first release.

## Design principles

- The constructor takes an `int` of minor units (cents, öre, yen). The library converts to and from decimal amounts using each currency's decimal places (USD 2, JPY 0, KWD 3).
- `float` is rejected everywhere.
- Multiplying or dividing returns an `Amount`, an exact fraction, so `USD 100 / 3 * 3` is exactly USD 100.00. It becomes `Money` only through `to_money(rounding=...)`.
- `to_money()` always needs a rounding mode, and `split()`/`allocate()` always need a remainder strategy, even when the result happens to be exact. Otherwise the same code could work for USD 100.00 and fail for USD 99.99.
- `Money.parse()` rejects amounts with more decimals than the currency allows, unless you pass a rounding mode.
- Arithmetic and ordering across currencies raise `CurrencyMismatchError` (a `TypeError`); `==` follows Python and returns `False`. When amounts must share a currency, use `a.strict_eq(b)`, which raises on a mismatch.
- `MinorUnits` converts to and from each payment provider's minor units, with the provider's exceptions declared in one place.
- Values are immutable, like `int` and `Decimal`.
- Currency data is generated from the official ISO 4217 list and, from 0.2, kept up to date by a scheduled CI job. Withdrawn currencies, such as HRK (replaced by EUR in 2023), stay available and are marked as historical, so records from before the change still load.
- `Money` keeps minor units in a 64-bit integer, the same range as a database `BIGINT`. Arithmetic that would overflow raises `OverflowError` instead of wrapping around. `Amount` has no fixed limit.
- The core is written in Rust and exposed to Python with [PyO3](https://github.com/PyO3/pyo3). The same core will power the Polars extension, so column operations run without a Python object per row. Prebuilt wheels for the main platforms mean most users don't need a Rust toolchain.

Every decision, with examples and its trade-offs: [DECISIONS.md](DECISIONS.md).

## Why not plain `int`, `Decimal` or `str`?

They don't have `float`'s binary rounding errors, but they leave the money rules to you.

**`int` cents** don't know their currency or how to apply a rate:

```python
fee = amount * 29 // 1000                # 2.9% of 1999 → 57; the exact value is 57.971
round(1150 * 7 / 100)                    # 80, but round(1250 * 7 / 100) is 88: banker's rounding
f"{amount / 100:.2f}"                    # 1050 JPY shown as "10.50": JPY has no minor unit
```

**`Decimal`** doesn't know the currency's decimal places, and its defaults round for you:

```python
Decimal("0.125").quantize(Decimal("0.01"))   # 0.12: the default context uses banker's rounding
fee = Decimal("19.99") * Decimal("0.029")    # 0.57971, then int(fee * 100) sends 57 cents
Decimal(19.99)                               # 19.989999999999998436805981327779591083526611328125
Decimal(100) / 3 * 3                         # 99.99999999999999999999999999
```

**`str`** is a fine wire format (PayPal's API uses it), but it isn't a number:

```python
"10.5" == "10.50"                        # False
max("9.99", "10.00")                     # "9.99"
sorted(["100.00", "20.00", "3.00"])      # ["100.00", "20.00", "3.00"]
```

Each of these is a rule (decimal places, rounding mode, precision, comparison) that codebases end up writing themselves, often slightly differently in different places. moneypy implements each one in a single place.

## If you already have a `Money` class

Many fintech codebases have one, and a good one covers the basics. What moneypy adds is mostly the part that needs ongoing maintenance:

- currency data that keeps changing: new codes (ZWG in 2024), currencies that are replaced (Croatia's HRK by EUR in 2023);
- an allocation algorithm whose parts always add back up, tested against arbitrary weights;
- exact intermediate math, and a type-level split between calculated and payable amounts;
- Pydantic and Polars integrations that keep `float` out at the edges.

All of this can be built in-house; moneypy is for teams that would rather not maintain it.

## Why not py-moneyed?

[py-moneyed](https://github.com/py-moneyed/py-moneyed) is one of the most downloaded money libraries on PyPI, with about 1.3 million downloads a month in November 2026, much of it through django-money. Its last release was in 2022. The other one in that range, py-money, hasn't had a release since 2020. The most used options are no longer updated.

| | py-moneyed 3.0 | moneypy |
|---|---|---|
| Mixing currencies | `+` and `<` raise `TypeError`; `==` returns `False` | same behavior, with a specific `CurrencyMismatchError` (a `TypeError`) |
| `float` input | accepted; float error leaks in (`0.1 + 0.2` → `0.30000000000000004`) | `TypeError`, with a hint to use `str`/`Decimal` |
| More decimals than the currency (`USD 10.005`) | stored as `10.005`, displayed as `$ 10.00`, converted to cents by truncation (`1000`) | `ValueError`, or a single value if you pass `rounding` |
| `USD 100 / 3` | `Money('33.33333333333333333333333333')`, a `Money` that can't be paid | `Amount(10000/3)`, exact; becomes `Money` only via `to_money(rounding=...)` |
| `USD 100 / 3 * 3` | `99.99999999999999999999999999` (9999 cents) | exactly USD 100.00 |
| Rounding | implicit and inconsistent | only where you ask, with the mode in your code |
| Mutability | mutable: changing `amount` changes every reference to the same object (and breaks sets and dicts that contain it) | immutable, like `int` and `Decimal`; operations return a new `Money` |
| ISO 4217 data | frozen at the 2022 release; missing ZWG (2024) and XCG | generated from the official ISO list; a scheduled CI job opens a PR when it changes |

> **Example:** in py-moneyed, `Money("10.015", USD)` displays as `$ 10.02` (banker's rounding) but converts to `1001` cents, USD 10.01 (truncation). An invoice shows one amount and the payment provider charges another. In moneypy, display, storage and payment all use the same integer.

Tested with py-moneyed 3.0 on 2026-11-28. Script: [`comparison/py_moneyed.py`](comparison/py_moneyed.py).

py-moneyed gets important things right, such as refusing to mix currencies in arithmetic and rejecting unknown currency codes. Some of the differences above are design choices: py-moneyed keeps arbitrary `Decimal` precision, which is a reasonable trade-off, and moneypy chooses differently.

## Stability and testing

- While on 0.x, the API may change between minor versions, and every change is listed in the changelog. From 1.0, moneypy follows semantic versioning.
- Property-based tests with [Hypothesis](https://hypothesis.readthedocs.io/) check the invariants on arbitrary inputs: parts of a split always sum to the original, `(a + b) - b == a`, and serialization round-trips for every currency.
- From 0.2, CI compares the ISO 4217 table against the official list.

## Roadmap

Each version is small enough to ship and be used on its own.

| Version | Scope |
|---|---|
| **0.1** | `Money` (64-bit minor units, overflow raises), ISO 4217 data including withdrawn currencies, `Money.parse`, arithmetic and currency checks (`strict_eq`, `is_zero`, `total`), `Amount` as an exact fraction, `to_money` and `round(places=...)`, `split` and `allocate`, `convert`, `str`/`repr`, Hypothesis tests, wheels on PyPI |
| **0.2** | Pydantic / FastAPI, `MinorUnits` for payment providers, scheduled ISO 4217 update job |
| **0.3** | Polars extension |
| **0.4** | Storing `Amount` (`StoreExact`, `StoreDecimal`) |
| **Later** | SQLAlchemy mapping, maintained provider tables, locale-aware formatting, cash rounding |

## Limitations

The strict rules have costs:

- The constructor takes minor units, like the Stripe and Adyen APIs: `Money(100, "USD")` is USD 1.00. Use `Money.parse("100", "USD")` when you have a decimal amount.
- `==` across currencies is not strict by default: `Money(1000, "USD") == Money(1000, "EUR")` is `False`, following Python's convention, so a currency mix-up in an equality check doesn't raise on its own. Use `a.strict_eq(b)` where the currencies must match.
- `Money == 0` raises `TypeError`, which departs from Python's convention that `==` doesn't raise. It catches the silent `if total == 0:` bug (always `False`) that type checkers don't report; use `total.is_zero()`.
- `sum()` needs a start value: `sum(items, start=Money(0, "USD"))`, or `moneypy.total(items)`.
- Exact fractions grow in long calculations (compounding interest over many periods, for example), which makes them slower. Settle with `to_money()` where your business rules say to, or cap the precision explicitly with `amount.round(places=12, rounding=...)`. There is no default cap, because that would be hidden rounding.
- Not included yet: locale-aware formatting, fetching or storing exchange rates (`convert()` applies a rate you provide), cash rounding.

## Installation

Not published yet. Once it is:

```sh
pip install moneypy
```

## Contributing

The project is at the design stage, so the most useful contribution right now is feedback on [DECISIONS.md](DECISIONS.md): open an [issue](https://github.com/flip-sa/moneypy/issues) if a rule doesn't fit a real use case you have. Code contributions will be welcome once the first version is out.

## Acknowledgements

- Martin Fowler and Matt Foemmel's Money pattern and `allocate()`, from *Patterns of Enterprise Application Architecture*.
- Kent Beck's multi-currency money example in *Test-Driven Development by Example*.
- [Dinero.js](https://github.com/dinerojs/dinero.js) and the Java Money API ([JSR 354](https://github.com/JavaMoney/jsr354-ri)), for showing other answers to the same questions.
- [py-moneyed](https://github.com/py-moneyed/py-moneyed), the library most Python projects have used for years.
- [whenever](https://github.com/ariebovenberg/whenever), whose README structure this one borrows.

## License

[MIT](LICENSE)
