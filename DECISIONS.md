# moneypy design decisions

Decided 2026-11-28 and 29. Each entry: the rule, an example, and the impact (what it costs). Decisions apply from 0.1 unless marked with a later version; see the Roadmap in the README.

In short: when a value might need rounding, the calling code says how; arithmetic never mixes currencies; invalid input from outside raises an error.

---

## 1. The constructor takes integer minor units only

```python
Money(1050, "USD")             # USD 10.50
Money(1050, "JPY")             # JPY 1050 (JPY has no minor unit)
Money.parse("10.50", "USD")    # Money(1050, "USD"), from a decimal amount
Money("10.50", "USD")          # TypeError: use Money.parse()
```

**Why:** one rule per constructor. The library converts to and from the decimal amount using the currency's decimal places (USD 2, JPY 0, KWD 3). Same model as Stripe and Adyen.

**Impact:** `Money(100, "USD")` is USD 1.00, not USD 100. Easy to get wrong when writing by hand; the docs must say it everywhere. Migration from py-moneyed is not a goal.

## 2. Multiplying or dividing returns an `Amount`

```python
price = Money(19990, "USD")
interest = price * Decimal("0.0137")   # Amount, not Money
interest.to_money(rounding=ROUND_HALF_EVEN)   # Money(274, "USD")
```

**Why:** separates **calculating** (`Amount`, any precision) from **settling** (`Money`, whole minor units). Rounding at every step accumulates error; rounding once at the end does not. Mirrors the euro conversion rules (Regulation 1103/97): no rounding of intermediate rates, round only the amount paid.

**Impact:** a second type to learn. `Amount` keeps its currency, so mixing currencies is still an error.

## 3. `Amount` is an exact fraction, not a `Decimal`

```python
x = Money(10000, "USD") / 3    # Amount(10000/3 cents)
(x * 3).to_money(rounding=ROUND_DOWN)   # Money(10000): exactly USD 100.00
```

**Why:** `Decimal` silently cuts 1/3 at 28 digits, so `(10000 / 3) * 3` becomes `9999.999…` and `ROUND_DOWN` loses a cent. A fraction keeps `1/3` as `1/3`, and ties (exactly half a cent) are detected exactly.

**Impact:** fractions are slower (Python's `Fraction` ≈ 14× slower than `Decimal` per operation) and denominators grow in long chains (365 daily compounding steps → a 2,395-digit denominator). Mitigation: Rust core with an `i128` fast path and big-integer fallback; docs recommend settling (`to_money`) at the points the business defines, which daily interest does anyway. For long calculations that must stay in `Amount`, `amount.round(places=12, rounding=ROUND_HALF_EVEN)` caps the precision explicitly without turning it into `Money`. There is **no default precision cap**: a default cap would be hidden rounding, and a size limit that raises would depend on the values (passing tests, failing in production). In the worst case the calculation gets slower, and the result is still exact.

## 4. Rounding mode is always required when converting to `Money`

```python
amount.to_money(rounding=ROUND_HALF_UP)   # always works
amount.to_money()                          # TypeError: rounding is required
```

**Why:** values are dynamic. If `rounding` were only required for inexact values, code would pass tests with USD 100.00 and fail in production with USD 99.99.

**Impact:** slightly more typing, even when the value happens to be exact.

Rounding modes follow Python's `decimal` (`ROUND_HALF_UP` sends ties away from zero: −2.745 → −2.75). JavaScript's `Math.round` sends ties toward +∞ (−274.5 → −274); the docs call this out.

## 5. `Money.parse` rejects extra decimals by default

```python
Money.parse("10.005", "USD")                           # ValueError: USD has 2 decimal places
Money.parse("10.005", "USD", rounding=ROUND_HALF_UP)   # Money(1001, "USD")
Money.parse(10.5, "USD")                               # TypeError: no float, ever
```

**Why:** `parse` reads data from outside (CSV, API, forms). Rejecting `USD 10.005` is input validation, so here the error is the desired default and `rounding` is optional.

**Impact:** the only place where "error by default" is the rule instead of "always pass the mode". Documented as the exception.

## 6. Two parts: compute one, subtract for the rest

```python
total = Money(10000, "USD")
fee = (total / 3).to_money(rounding=ROUND_DOWN)   # USD 33.33
net = total - fee                                  # USD 66.67
assert fee + net == total
```

**Why:** the rounding mode of the fee *is* the rule for who keeps the extra cent (`ROUND_DOWN` favors the customer, `ROUND_UP` the company). No special method needed.

## 7. Three or more parts: `allocate` / `split`, remainder strategy always required

```python
seller, platform, affiliate = Money(9999, "USD").allocate(
    [70, 20, 10], remainder=LARGEST_REMAINDER)    # 6999, 2000, 1000
Money(10000, "USD").split(3, remainder=FIRST)     # 3334, 3333, 3333
Money(9999, "USD").allocate([70, 20, 10])         # TypeError: remainder is required
```

Strategies are constants, like rounding modes: `LARGEST_REMAINDER` (to whoever was furthest from the exact share; the fairest), `FIRST`, `LAST`.

**Why:** distributing leftover cents is a rounding decision. Same reason as decision 4: always required, so the code doesn't depend on the amount.

**Impact:** the parts always sum to the original; who gets the extra cents is visible in the code.

## 8. Arithmetic and ordering never mix currencies; `==` follows Python

```python
Money(1000, "USD") + Money(1000, "EUR")    # CurrencyMismatchError
Money(1000, "USD") < Money(1000, "EUR")    # CurrencyMismatchError
Money(1000, "USD") == Money(1000, "EUR")   # False
{Money(1000, "USD"), Money(1000, "EUR")}   # sets and dicts work
```

`CurrencyMismatchError` subclasses `TypeError`. The hash includes the currency.

**Why:** adding or ordering amounts in different currencies has no meaning, so it raises. Equality is different: Python code everywhere (lists, dataclasses, Pydantic, ORMs, mocks, pandas) assumes `==` doesn't raise, and comparing a dollar amount with a euro amount returns `False`. The one deliberate exception is comparing `Money` with a plain number (decision 9).

**Revised (2026-11-28):** an earlier version made `==` raise too. Writing the Limitations section showed the cost: `wallet.remove()` on a multi-currency list and change detection in ORMs (`new != old`) broke, and it needed an extra `same_as()` method to work around. It is the same kind of friction as NumPy's "truth value of an array is ambiguous" error.

**Comparing amounts that must share a currency** (reconciliation, for example): opt in to strictness with `strict_eq()`, which returns a `bool` like `==` but raises on a currency mismatch:

```python
if bank_amount.strict_eq(ledger_amount):   # CurrencyMismatchError if currencies differ
    reconcile()
```

Subtraction works too: `(bank_amount - ledger_amount).is_zero()`.

## 9. `Money` never mixes with plain numbers

```python
Money(0, "USD") == 0        # TypeError: use .is_zero()
Money(0, "USD").is_zero()   # True
Money(1000, "USD") + 0      # TypeError
Money(1000, "USD") == None  # False (standard Python; prefer "is None")
```

**Why:** `if total == 0` would always be `False` and silently skip code.

**Impact:** `sum(items)` fails because it starts from `0`. Use `sum(items, start=Money(0, "USD"))` or `moneypy.total(items)`; for an empty list, `total([], currency="USD")`.

## 10. Division details

```python
Money(10000, "USD") / Money(300, "USD")   # Fraction(100, 3): a ratio, no currency
Money(10000, "USD") / Money(300, "EUR")   # CurrencyMismatchError
Money(10000, "USD") // 3                  # TypeError: use split(3, remainder=...)
Money(10000, "USD") % 3                   # TypeError: use split(3, remainder=...)
```

**Why:** dividing money by money is a dimensionless ratio, so it returns an exact `Fraction`. `//` and `%` look like a split but hide the real question (where the leftover cent goes), which `split()` makes explicit.

## 11. Other rules

- `float` is rejected everywhere (`TypeError`). py-moneyed converts floats through `str()`, which hides the problem for typed literals (`1.005`) but not for computed ones (`0.1 + 0.2` → `0.30000000000000004`). The error message teaches the fix: use `str`/`Decimal`; for JSON, `json.loads(..., parse_float=Decimal)`. The Pydantic integration converts JSON numbers safely.
- Values are immutable, so they are safe as dict keys and in sets.
- ISO 4217 data is generated from the official list and updated by a scheduled CI job (py-moneyed lacks ZWG 2024 and XCG).
- The core is in Rust, the API in Python. Prebuilt wheels for the main platforms; most users don't need Rust.

## 12. Provider minor units: a mechanism now, tables later (0.2)

```python
stripe = MinorUnits({"ISK": 2, "UGX": 2})   # exceptions declared by the user
stripe.minor(Money(5, "ISK"))     # 500: Stripe expects ISK with 2 decimals
stripe.money(500, "ISK")          # Money(5, "ISK")
stripe.money(550, "ISK")          # ValueError: not a whole number of ISK
```

**Why:** "minor units" is not universal. ISO 4217 says ISK has 0 decimals; Stripe wants it as if it had 2 (also UGX); Adyen's table differs from ISO for CLP, CVE, IDR and ISK. `Money` follows ISO; `MinorUnits` converts to what a provider expects and rejects values it can't represent.

**Why only the mechanism for now:** a provider table that falls out of date gives wrong amounts silently, which is worse than no table. Users declare the exceptions from their provider's docs.

**Later (v2):** maintained tables for the main providers (Stripe, Adyen), with a scheduled job that compares them against the providers' published docs and opens a PR when something changes (Adyen publishes JSON).

## 13. Integrations: Pydantic (0.2) and Polars (0.3)

- **Pydantic / FastAPI** (0.2): JSON `{"amount": "199.90", "currency": "USD"}`; parsing goes through `Money.parse()`, so extra decimals are a validation error.
- **Polars** (`moneypy[polars]`): expression namespace `pl.col(...).money` for rates, rounding and allocation over whole columns, run by the Rust core.
- **SQLAlchemy:** planned after the first release (`<name>_minor BIGINT` + `<name>_currency CHAR(3)`).

**Why:** FastAPI, one of the most used Python web frameworks, is built on Pydantic, so that is where JSON enters and leaves. Polars is where the Rust core pays off: column operations without a Python object per row. A money type without integrations gets wrapped in glue code, and then an in-house class is just as easy.

**Impact:** more surface to maintain. The JSON uses a decimal string (PayPal-style, human-readable); integer minor units in JSON would be ambiguous, since providers disagree with ISO on some currencies' decimals.

## 14. Stability and testing are part of the design

- 0.x may change between minor versions, with a changelog; 1.0 follows semantic versioning.
- Property-based tests (Hypothesis) for the invariants: splits sum to the original, `(a + b) - b == a`, serialization round-trips for every currency.
- The ISO 4217 table checked in CI against the official list.

**Why:** a library on the money path is adopted only if people trust it not to change under them and to have been tested beyond the happy path.

## 15. Withdrawn currencies stay available

```python
Currency("HRK").historical    # True: replaced by EUR on 2023-01-01
Money(1000, "HRK")            # works: old ledger rows still load
```

**Why:** ISO 4217 removes currencies from the active list when they are replaced, but financial records keep them for years. A library that only knows the active list breaks the moment it reads data from before the change. ISO publishes withdrawn codes separately; moneypy includes them, marked as historical. No warning on use: reading old records is normal.

## 16. Overflow raises

```python
Money(9_223_372_036_854_775_807, "IDR") + Money(1, "IDR")   # OverflowError
```

**Why:** `Money` stores minor units in a signed 64-bit integer, the same range as a database `BIGINT`, so whatever fits in `Money` fits in the database. Arithmetic is checked: an overflow raises instead of wrapping around. Wrapping around is exactly the bug found in pgx ([jackc/pgx#2723](https://github.com/jackc/pgx/pull/2723)), where an interval too large for `time.Duration` came back with the opposite sign. `Amount` uses arbitrary-precision integers, so it has no fixed limit; converting an `Amount` too large for `Money` raises.

## 17. Negative amounts are symmetric

```python
Money(-10000, "USD").split(3, remainder=FIRST)   # [-3334, -3333, -3333]
```

**Why:** refunds and credits are everyday operations. A split of a negative amount mirrors the split of the positive one, so refunding the parts of a charge gives back exactly what was charged.

## 18. Currency conversion applies a rate you provide

```python
usd = Money(19990, "USD")
sek = usd.convert(Decimal("10.4372"), to="SEK")   # Amount, exact
sek.to_money(rounding=ROUND_HALF_EVEN)            # Money(208640, "SEK")
```

**Why:** with `Amount`, conversion fits the existing rules: the result is exact, and turning it into `Money` needs a rounding mode. The rate is never rounded, as the euro conversion rules require (Regulation 1103/97). moneypy doesn't fetch, store or pick rates; that is a different product.

## 19. Storing an `Amount`: three formats, always chosen explicitly (0.4)

Payable values are stored as `Money`. Some values must be stored before they are payable, such as interest that accrues daily and is charged monthly: rounding and saving every day accumulates error. For those, an `Amount` can be stored in one of two formats, and there is no default:

```python
class Accrual(BaseModel):
    exact: Annotated[Amount, StoreExact()]
    # {"numerator": "273863", "denominator": "100000", "currency": "USD"}: USD 2.73863, in major units like "amount"

    approx: Annotated[Amount, StoreDecimal(places=12, rounding=ROUND_HALF_EVEN)]
    # {"amount": "2.738630000000", "currency": "USD"}
```

| Format | Stored as | Trade-off |
|---|---|---|
| `Money` (settle first) | integer minor units | simplest; the right choice for anything payable |
| `StoreExact()` | numerator and denominator | exact, but not readable or summable in SQL; aggregate with moneypy (the Polars extension for many rows) |
| `StoreDecimal(places, rounding)` | decimal string / `NUMERIC(38, places)` | readable and summable in SQL; rounds at the chosen place, explicitly |

**Why:** each format is a valid trade-off between exactness and convenience, and the right one depends on the use case. Making the choice explicit at the field keeps the rule of the library: nothing is rounded unless the code says how.

**Impact:** exact fractions can grow large over long accruals, so `StoreExact()` columns can get big, and summing them needs moneypy rather than SQL. Reading either format back gives an `Amount`, never `Money`.

## 20. Accessors, `str` and `repr`

```python
price = Money(19990, "USD")
price.minor       # 19990
price.decimal     # Decimal("199.90")
price.currency    # Currency("USD")
str(price)        # "USD 199.90"
repr(price)       # Money(19990, "USD")
```

**Why:** `str` uses the ISO code before the amount, the neutral form of bank statements and payment systems; symbols such as `$` are ambiguous (USD, CAD, AUD, MXN) and belong to locale-aware formatting, which comes later. `repr` is the constructor call, so it can be pasted back. The decimal accessor is called `decimal`, not `amount`, so it can't be confused with the `Amount` type.

---

## Still open

- Polars column API: integer minor units plus a currency column is the direction; operations and return types to be designed.
- Formatting / display (`USD 199.90`, `199,90 US$`), probably via Babel.
- Maintained provider tables with automated checks (see decision 12).
- Cash rounding (Sweden rounds cash to whole kronor; cards pay exact öre): `m.cash_rounded(...)`?
