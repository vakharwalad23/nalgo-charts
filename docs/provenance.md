# Provenance

Where the parts of nalgo-charts come from, so that anyone can check they may use them.
[THIRD_PARTY.md](../THIRD_PARTY.md) lists the work of others that ships with the project and its
licenses.

## The engine, the plugins and the language

Written by Dhruv Vakharwala. Other open source chart libraries were read to learn how they draw fast.
None of their code was copied.

Indicators, functions and chart patterns follow formulas in general use, written down in the
indicator language or in Rust for this project. The definitions of the adaptive candle shapes follow
TA-Lib, as THIRD_PARTY.md says.

## The importer

- It is a lexer, a parser and a mapper written for this project from the public documentation of the
  Pine Script language. It holds no code of another implementation and never runs a script.
- Tests take no expected value from another implementation of Pine Script, and none is a dependency
  or a tool of this project.
- Where the documentation leaves a case open, such as two equal highs, the importer has a rule of its
  own, which [importer.md](importer.md) states.

## Test data

- Bars come from seeded generators in this repository: `make.py` beside the fixtures, or the test
  itself. None of them is market data.
- The scripts in `crates/nalgo-charts-import/tests/scripts/` were written for this project from the
  formulas below. None is a copy of a published script.
- Their expected values come from `tests/formulas/` of the same crate, which works each formula out
  from its definition over whole columns and shares no code with the language. Every plot and marker
  is compared bar by bar.
- TA-Lib (BSD) is a second check of those formulas over the last 60 bars, once a value no longer
  depends on how a recursion starts. It has one rule of its own: its money flow index counts an
  unchanged typical price as a rise, so bars near one are left out.

| Formula | Published by |
|---|---|
| Relative strength index, average true range, directional movement, parabolic SAR | J. Welles Wilder, New Concepts in Technical Trading Systems, 1978 |
| MACD | Gerald Appel |
| Bollinger bands | John Bollinger |
| Keltner channels, with an exponential average and the true range | Chester Keltner, and later Linda Raschke |
| Donchian channels | Richard Donchian |
| Commodity channel index | Donald Lambert, Commodities, 1980 |
| Stochastic | George Lane |
| Williams %R | Larry Williams |
| Money flow index | Gene Quong and Avrum Soudack |
| On-balance volume | Joseph Granville |
| Accumulation and distribution | Marc Chaikin |
| Aroon | Tushar Chande |
| Hull moving average | Alan Hull |
| Chandelier exit | Charles Le Beau |
| Squeeze, Bollinger bands inside Keltner channels | John Carter |
| Supertrend | Olivier Seban |
| Trailing stop of the average true range | Sylvain Vervoort |
| Central pivot range | Traders' floor pivots; no single author |
| Least squares line, correlation, variance | Textbook statistics |

The half trend is a rule in general use with no paper behind it. The script states its own version of
the rule in its first lines, and the expected values follow that text.
