"""Writes the bars the scripts run on and what TA-Lib computes over them.

    pip install TA-Lib numpy && python make.py

The bars come from a seeded random walk, so they are nobody's market data. TA-Lib (BSD) is a second
check of `formulas.rs`: both are written from the published formulas, apart from each other.
"""

import datetime
import pathlib
import random

import numpy as np
import talib

HERE = pathlib.Path(__file__).parent
DAYS, PER_DAY, KEPT = 20, 78, 60


def walk(seed):
    """Weekdays of 78 five minute bars from 14:30 UTC, prices in steps of 0.05."""
    rng = random.Random(seed)
    day, close, bars = datetime.datetime(2026, 1, 5, 14, 30, tzinfo=datetime.UTC), 250.0, []
    while len(bars) < DAYS * PER_DAY:
        if day.weekday() < 5:
            close += rng.gauss(0, 1.5)
            for i in range(PER_DAY):
                o = close
                c = o + rng.gauss((250.0 - o) * 0.004, 0.6)
                h = max(o, c) + rng.expovariate(4)
                l = min(o, c) - rng.expovariate(4)
                start = int(day.timestamp()) + i * 300
                step = lambda v: round(round(v * 20) / 20, 2)
                bars.append([start, step(o), step(h), step(l), step(c), rng.randint(100, 9999)])
                close = step(c)
        day += datetime.timedelta(days=1)
    return bars


bars = walk(7)
(HERE / "bars.csv").write_text(
    "time,open,high,low,close,volume\n"
    + "".join(f"{t},{o:.2f},{h:.2f},{l:.2f},{c:.2f},{v}\n" for t, o, h, l, c, v in bars)
)
_, o, h, l, c, v = np.array(bars, dtype=float).T
line, signal, gap = talib.MACD(c, 12, 26, 9)
upper, _, lower = talib.BBANDS(c, 20, 2.0, 2.0)
down, up = talib.AROON(h, l, 25)
typical = np.round(h + l + c, 2)
mfi = talib.MFI(h, l, c, v, 14)
# TA-Lib counts an unchanged typical price as a rise, where the published formula leaves it out
mfi[[i for i in range(14, len(c)) if (np.diff(typical[i - 14 : i + 1]) == 0).any()]] = np.nan
columns = {
    "sma": talib.SMA(c, 20),
    "ema": talib.EMA(c, 20),
    "wma": talib.WMA(c, 20),
    "rsi": talib.RSI(c, 14),
    "atr": talib.ATR(h, l, c, 14),
    "tr": talib.TRANGE(h, l, c),
    "macd": line,
    "macd_signal": signal,
    "bb_upper": upper,
    "bb_lower": lower,
    "aroon_up": up,
    "aroon_down": down,
    "stoch": talib.STOCHF(h, l, c, 14, 1)[0],
    "cci": talib.CCI(h, l, c, 20),
    "willr": talib.WILLR(h, l, c, 14),
    "mfi": mfi,
    "obv": talib.OBV(c, v),
    "ad": talib.AD(h, l, c, v),
    "plus_di": talib.PLUS_DI(h, l, c, 14),
    "minus_di": talib.MINUS_DI(h, l, c, 14),
    "adx": talib.ADX(h, l, c, 14),
    "sar": talib.SAR(h, l, acceleration=0.02, maximum=0.2),
    "variance": talib.VAR(c, 12),
    "linreg": talib.LINEARREG(c, 50),
    "correlation": talib.CORREL(c, v, 12),
    "roc": talib.ROC(c, 10),
    "momentum": talib.MOM(c, 10),
}
# The end of the run, where a recursion no longer depends on how each side starts it
rows = [",".join(columns)] + [",".join(f"{x[i]:.10g}" for x in columns.values()) for i in range(len(c) - KEPT, len(c))]
(HERE / "ta-lib.csv").write_text("\n".join(rows) + "\n")
