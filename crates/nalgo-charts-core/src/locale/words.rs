//! Every text the chart writes by itself, under the key a host gives its own by.

use crate::json::Json;

/// Longest text a host gives, in characters.
const MAX_WORD: usize = 64;

/// A text the chart draws: its key and its English. Names in braces stand for what the chart
/// puts there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    /// The key a host sets it by.
    pub key: &'static str,
    /// What it says when the host sets nothing.
    pub english: &'static str,
}

macro_rules! words {
    ($($name:ident $key:literal $english:literal $about:literal)*) => {
        $(#[doc = $about] pub const $name: Word = Word { key: $key, english: $english };)*

        /// Every word but the names of chart patterns, whose keys are the names their events carry.
        pub const ALL: &[Word] = &[$($name),*];
    };
}

words! {
    JAN "jan" "Jan" "January."
    FEB "feb" "Feb" "February."
    MAR "mar" "Mar" "March."
    APR "apr" "Apr" "April."
    MAY "may" "May" "May."
    JUN "jun" "Jun" "June."
    JUL "jul" "Jul" "July."
    AUG "aug" "Aug" "August."
    SEP "sep" "Sep" "September."
    OCT "oct" "Oct" "October."
    NOV "nov" "Nov" "November."
    DEC "dec" "Dec" "December."
    MON "mon" "Mon" "Monday."
    TUE "tue" "Tue" "Tuesday."
    WED "wed" "Wed" "Wednesday."
    THU "thu" "Thu" "Thursday."
    FRI "fri" "Fri" "Friday."
    SAT "sat" "Sat" "Saturday."
    SUN "sun" "Sun" "Sunday."
    AM "am" "AM" "Before noon, for a clock with `{half}`."
    PM "pm" "PM" "After noon, for a clock with `{half}`."
    DAY_MONTH "day_month" "{day} {month}" "A new day on the time axis."
    MONTH_YEAR "month_year" "{month} {year}" "A new year on the time axis."
    DATE "date" "{weekday} {day} {month} {year}" "The crosshair's date on bars of a day or longer."
    DATE_TIME "date_time" "{weekday} {day} {month} {time}" "The crosshair's time on shorter bars."
    CLOCK "clock" "{hour}:{minute}" "A time of day; `{hour12}` and `{half}` make a 12 hour clock."
    CLOCK_SECONDS "clock_seconds" "{hour}:{minute}:{second}" "A time of day on bars of seconds."
    CLOCK_MS "clock_ms" "{hour}:{minute}:{second}.{ms}" "A time of day on bars of milliseconds."
    DAYS "days" "{n}d" "A number of days."
    HOURS "hours" "{n}h" "A number of hours."
    MINUTES "minutes" "{n}m" "A number of minutes."
    SECONDS "seconds" "{n}s" "A number of seconds."
    MILLISECONDS "milliseconds" "{n}ms" "A number of milliseconds."
    BAR "bar" "{n} bar" "One bar."
    BARS "bars" "{n} bars" "A number of bars."
    PERCENT "percent" "{n}%" "A percent."
    THOUSAND "thousand" "K" "After a volume in thousands."
    MILLION "million" "M" "After a volume in millions."
    BILLION "billion" "B" "After a volume in billions."
    LAKH "lakh" "L" "After a volume in hundred thousands, with the Indian short form."
    CRORE "crore" "Cr" "After a volume in ten millions, with the Indian short form."
    OPEN "open" "O" "The open in the legend."
    HIGH "high" "H" "The high in the legend."
    LOW "low" "L" "The low in the legend."
    CLOSE "close" "C" "The close in the legend."
    VOLUME "volume" "V" "The volume in the legend."
    AUTO "auto" "AUTO" "The button that fits the price scale again."
    NOTE "note" "Note" "A new text drawing until the user writes theirs."
    REPLAY "replay" "Replay {shown} / {total}" "The bars shown while the chart replays."
    POSITION_TARGET "position_target" "Target {price} ({change})" "The target of a position drawing."
    POSITION_STOP "position_stop" "Stop {price} ({change})" "The stop of a position drawing."
    POSITION_RATIO "position_ratio" "R:R {n}" "Reward to risk of a position drawing."
    CANCEL_BUTTON "cancel_button" "X" "Cancels an order from its line."
    EXIT_BUTTON "exit_button" "Exit" "Exits a position from its line."
    REVERSE_BUTTON "reverse_button" "Rev" "Reverses a position from its line."
    ADD_EXITS_BUTTON "add_exits_button" "+SL/T" "Adds a stop loss and a target to a position."
    SEND_BUTTON "send_button" "Send" "Sends a drafted order."
    DISCARD_BUTTON "discard_button" "X" "Drops a drafted order."
    STAGE_FORMING "stage_forming" "forming" "A pattern that has not broken out yet."
    STAGE_BREAKOUT "stage_breakout" "breakout" "A pattern that broke out."
    STAGE_FAILED "stage_failed" "failed" "A pattern that came back after its breakout."
    STAGE_TARGET "stage_target" "target reached" "A pattern that reached its target."
    STAGE_INVALIDATED "stage_invalidated" "ruled out" "A pattern a close ended before a breakout."
    STAGE_EXPIRED "stage_expired" "expired" "A pattern that ran out of time."
    PATTERN_BREAKOUT "pattern_breakout" "Breakout {price}" "The price a pattern breaks out at."
    PATTERN_TARGET "pattern_target" "Target {price}" "The price a pattern aims for."
    PATTERN_RULED_OUT "pattern_ruled_out" "Ruled out {price}" "The price that ends a pattern."
}

/// The months, January first.
pub const MONTHS: [Word; 12] = [JAN, FEB, MAR, APR, MAY, JUN, JUL, AUG, SEP, OCT, NOV, DEC];
/// The days of the week, Monday first.
pub const WEEKDAYS: [Word; 7] = [MON, TUE, WED, THU, FRI, SAT, SUN];

/// The host's own texts, by key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    // Sorted by key; a chart in English holds none
    own: Vec<(String, String)>,
}

impl Words {
    /// Words from a flat JSON object of texts by key. A key no feature of this build has is kept
    /// and never read, so one catalog serves every build. `None` for a value that is not a text.
    pub fn from_json(raw: &Json) -> Option<Self> {
        let Json::Object(fields) = raw else {
            return None;
        };
        let mut words = Self::default();
        for (key, value) in fields {
            let text = value.text()?.chars().take(MAX_WORD).collect();
            // Put in place one by one: a sort of its own is 8 KB of WebAssembly
            match words.find(key) {
                Ok(at) => words.own[at].1 = text,
                Err(at) => words.own.insert(at, (key.clone(), text)),
            }
        }
        Some(words)
    }

    fn find(&self, key: &str) -> Result<usize, usize> {
        self.own.binary_search_by(|(k, _)| k.as_str().cmp(key))
    }

    /// What a word says.
    pub fn text(&self, word: Word) -> &str {
        if self.own.is_empty() {
            return word.english;
        }
        self.find(word.key)
            .ok()
            .and_then(|at| self.own.get(at))
            .map_or(word.english, |(_, text)| text)
    }

    /// What a word says with the names in its braces filled in; a name nothing fills stays as
    /// it is written.
    pub fn fill(&self, word: Word, values: &[(&str, &str)]) -> String {
        let mut out = String::with_capacity(32);
        self.push_filled(&mut out, word, &mut |out, name| {
            let value = values.iter().find(|(n, _)| *n == name);
            value.is_some_and(|(_, text)| {
                out.push_str(text);
                true
            })
        });
        out
    }

    /// Appends what a word says; `write` appends the value of a name, or answers false for one it
    /// does not know. Only the names the text uses are asked for.
    pub fn push_filled(
        &self,
        out: &mut String,
        word: Word,
        write: &mut dyn FnMut(&mut String, &str) -> bool,
    ) {
        let mut rest = self.text(word);
        while let Some(open) = rest.find('{') {
            let (before, from) = rest.split_at(open);
            out.push_str(before);
            let name = from.find('}').and_then(|end| from.get(1..end));
            let used = match name {
                Some(name) if write(out, name) => name.len() + 2,
                _ => {
                    out.push('{');
                    1
                }
            };
            rest = from.get(used..).unwrap_or_default();
        }
        out.push_str(rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(doc: &str) -> Words {
        Words::from_json(&Json::parse(doc).unwrap()).unwrap()
    }

    #[test]
    fn a_host_replaces_the_words_it_names() {
        let w = words(r#"{"open":"A","close":"S","from_another_build":"x"}"#);
        assert_eq!(w.text(OPEN), "A");
        assert_eq!(w.text(CLOSE), "S");
        assert_eq!(w.text(HIGH), "H");
        assert_eq!(Words::default().text(OPEN), "O");
    }

    #[test]
    fn templates_fill_in_any_order() {
        let w = words(r#"{"replay":"{total} / {shown} {odd} {"}"#);
        let values = [("shown", "3"), ("total", "9")];
        assert_eq!(w.fill(REPLAY, &values), "9 / 3 {odd} {");
        assert_eq!(Words::default().fill(REPLAY, &values), "Replay 3 / 9");
    }

    #[test]
    fn every_key_is_there_once() {
        let mut keys: Vec<&str> = ALL.iter().map(|w| w.key).collect();
        keys.sort_unstable();
        let count = keys.len();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }
}
