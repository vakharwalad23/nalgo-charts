"""Writes the bar fixtures and what TA-Lib finds in them.

    pip install TA-Lib numpy && python make.py

The bars come from a seeded random walk, so they are nobody's market data. The expected values come
from TA-Lib (BSD), an implementation independent of this crate.
"""

import pathlib
import random

import numpy as np
import talib

HERE = pathlib.Path(__file__).parent
PATTERNS = [
    "CDLDOJI", "CDLDRAGONFLYDOJI", "CDLGRAVESTONEDOJI", "CDLSPINNINGTOP",
    "CDLHAMMER", "CDLINVERTEDHAMMER", "CDLMARUBOZU", "CDLSHOOTINGSTAR",
    "CDLHANGINGMAN", "CDLENGULFING", "CDLHARAMI", "CDLPIERCING",
    "CDLDARKCLOUDCOVER", "CDLKICKING", "CDLMORNINGSTAR", "CDLEVENINGSTAR",
    "CDL3INSIDE", "CDL3OUTSIDE", "CDL3WHITESOLDIERS", "CDL3BLACKCROWS",
]


def walk(seed, count, gap, plain):
    """Bars whose opens jump by `gap` and of which a share of `plain` has no shadows."""
    rng = random.Random(seed)
    close, bars = 1000.0, []
    for _ in range(count):
        o = close + (rng.gauss(0, gap) if rng.random() < 0.5 else 0.0)
        body = rng.gauss(0, 6) if rng.random() < 0.8 else rng.gauss(0, 0.4)
        c = o + body
        shadow = 0.05 if rng.random() < plain else 3.0
        h = max(o, c) + rng.expovariate(1 / shadow)
        l = min(o, c) - rng.expovariate(1 / shadow)
        # Pulls back to the start so a long walk stays near one price
        close = c + (1000.0 - c) * 0.01
        bars.append([round(v, 2) for v in (o, h, l, c)])
    return np.array(bars)


def write(name, bars):
    rows = [",".join(f"{v:.2f}" for v in bar) for bar in bars]
    (HERE / f"{name}.csv").write_text("open,high,low,close\n" + "\n".join(rows) + "\n")
    o, h, l, c = bars.T
    lines = []
    for pattern in PATTERNS:
        found = getattr(talib, pattern)(o, h, l, c)
        hits = [str(int(np.sign(v)) * i) for i, v in enumerate(found) if v]
        lines.append(" ".join([pattern, *hits]))
    (HERE / f"{name}.expected").write_text("\n".join(lines) + "\n")


calm = walk(1, 1500, 1.0, 0.1)
write("candles-calm", calm)
write("candles-gaps", walk(2, 1500, 6.0, 0.4))
sar = talib.SAR(calm[:, 1], calm[:, 2], acceleration=0.02, maximum=0.2)
(HERE / "sar.expected").write_text("\n".join("na" if np.isnan(v) else repr(float(v)) for v in sar) + "\n")
