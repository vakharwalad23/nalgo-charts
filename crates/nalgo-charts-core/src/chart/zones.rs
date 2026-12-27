//! The trading sessions and the clocks: the one labels show and the exchange's own.

use std::sync::Arc;

use nalgo_charts_time::Zone;

use super::Chart;
use crate::calendar::Calendar;
use crate::plugin::Change;

impl Chart {
    /// Sets the trading sessions from open and close times in ms. They date bars and trades, end
    /// the countdown, and indicators read them (session VWAP, daily levels).
    pub fn set_sessions(&mut self, sessions: &[(i64, i64)]) {
        let zone = self.calendar.zone.clone();
        self.set_calendar(Calendar::new(zone, sessions));
    }

    /// Sets the clock that labels under a day show and the exchange's own, which dates longer
    /// bars and sessions; a bar of a day or longer is stamped with a moment inside its trading
    /// day there. Both are UTC until set.
    pub fn set_zones(&mut self, shown: Zone, exchange: Zone) {
        if self.zone != shown {
            self.touch_view();
            self.zone = shown;
        }
        if self.calendar.zone != exchange {
            let calendar = Calendar::new(exchange, self.calendar.sessions());
            self.set_calendar(calendar);
        }
    }

    /// The trading sessions as open and close times in ms.
    pub fn sessions(&self) -> &[(i64, i64)] {
        self.calendar.sessions()
    }

    /// The clock the labels show and the exchange's own.
    pub fn zones(&self) -> (&Zone, &Zone) {
        (&self.zone, &self.calendar.zone)
    }

    fn set_calendar(&mut self, calendar: Calendar) {
        // Every page of history sends the sessions again, mostly unchanged
        if *self.calendar == calendar {
            return;
        }
        self.touch_view();
        self.calendar = Arc::new(calendar);
        self.bars.set_calendar(&self.timeframe, &self.calendar);
        let (timeframe, calendar) = (self.timeframe.clone(), Arc::clone(&self.calendar));
        self.each_held(&mut |bars| bars.set_calendar(&timeframe, &calendar));
        self.bars_changed(Change::Calendar);
    }
}
