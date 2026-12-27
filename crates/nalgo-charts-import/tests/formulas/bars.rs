//! The generated bars as columns.

use nalgo_charts_lang::chart::{ChartBar, Sessions};
use nalgo_charts_time::{Timestamp, Zone};

/// When the session opens and how long it lasts, in seconds of a UTC day.
pub const OPEN: i64 = 52_200;
pub const LENGTH: i64 = 23_400;

pub struct Bars {
    /// Open times in seconds.
    pub time: Vec<i64>,
    pub open: Vec<f64>,
    pub high: Vec<f64>,
    pub low: Vec<f64>,
    pub close: Vec<f64>,
    pub volume: Vec<f64>,
}

impl Bars {
    pub fn load() -> Self {
        let rows: Vec<Vec<f64>> = include_str!("../fixtures/bars.csv")
            .lines()
            .skip(1)
            .map(|line| line.split(',').map(|v| v.parse().unwrap()).collect())
            .collect();
        let column = |i: usize| rows.iter().map(|r| r[i]).collect::<Vec<f64>>();
        Self {
            time: column(0).iter().map(|t| *t as i64).collect(),
            open: column(1),
            high: column(2),
            low: column(3),
            close: column(4),
            volume: column(5),
        }
    }

    pub fn typical(&self) -> Vec<f64> {
        (0..self.close.len())
            .map(|i| (self.high[i] + self.low[i] + self.close[i]) / 3.0)
            .collect()
    }

    /// The UTC day of a bar, as a count.
    pub fn day(&self, i: usize) -> i64 {
        self.time[i] / 86_400
    }

    /// The session table a chart gives its indicators.
    pub fn sessions(&self) -> Sessions {
        let mut days: Vec<i64> = (0..self.time.len()).map(|i| self.day(i)).collect();
        days.dedup();
        let open = |d: &i64| (d * 86_400 + OPEN) * 1000;
        let times: Vec<_> = days
            .iter()
            .map(|d| (open(d), open(d) + LENGTH * 1000))
            .collect();
        Sessions::new(Zone::UTC, &times)
    }

    pub fn for_the_runner(&self) -> Vec<ChartBar> {
        (0..self.time.len())
            .map(|i| ChartBar {
                time: Timestamp::from_ms(self.time[i] * 1000).unwrap(),
                open: self.open[i],
                high: self.high[i],
                low: self.low[i],
                close: self.close[i],
                volume: self.volume[i],
            })
            .collect()
    }
}
