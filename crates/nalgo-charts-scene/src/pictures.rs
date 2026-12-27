//! Words the chart's own face has no letters for. The host draws each one whole with its text
//! engine, which knows how letters join, stack and run, and hands over its coverage.

use crate::atlas::Slot;

/// Most words waited for at once.
const MAX_WANTED: usize = 256;

/// A word the host is asked to draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// One or more words, as they are written.
    pub text: String,
    /// Four times the font size in device pixels.
    pub(crate) key: u32,
}

impl Wanted {
    /// Font size to draw it at, in device pixels.
    pub fn px(&self) -> f64 {
        f64::from(self.key) / 4.0
    }
}

/// A drawn word: `width * height` bytes of coverage, row by row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture<'a> {
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// From the start of the text to the first column, in device pixels.
    pub left: i32,
    /// From the baseline down to the first row, in device pixels; negative above it.
    pub top: i32,
    /// How far the text moves the pen, in device pixels.
    pub advance: f64,
    /// Coverage, 0 to 255.
    pub alpha: &'a [u8],
}

/// Words drawn so far and words still wanted.
#[derive(Default)]
pub(crate) struct Pictures {
    // A chart shows a few dozen words, so a search in order beats hashing
    drawn: Vec<(Wanted, Option<Slot>, f64)>,
    wanted: Vec<Wanted>,
}

impl Pictures {
    pub(crate) fn clear(&mut self) {
        self.drawn.clear();
        self.wanted.clear();
    }

    pub(crate) fn wanted(&self) -> &[Wanted] {
        &self.wanted
    }

    /// Where a word is and how far it moves the pen; a word not drawn yet is asked for.
    pub(crate) fn find(&mut self, text: &str, key: u32) -> Option<(Option<Slot>, f64)> {
        let same = |w: &Wanted| w.key == key && w.text == text;
        if let Some((_, slot, advance)) = self.drawn.iter().find(|(w, _, _)| same(w)) {
            return Some((*slot, *advance));
        }
        if self.wanted.len() < MAX_WANTED && !self.wanted.iter().any(same) {
            self.wanted.push(Wanted {
                text: text.to_owned(),
                key,
            });
        }
        None
    }

    /// Keeps the picture of the first wanted word.
    pub(crate) fn keep(&mut self, slot: Option<Slot>, advance: f64) {
        if !self.wanted.is_empty() {
            let word = self.wanted.remove(0);
            self.drawn.push((word, slot, advance));
        }
    }
}

/// A character as the face knows it: the spaces, apostrophe and minus that number formats use.
pub(crate) const fn plain(c: char) -> char {
    match c {
        '\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
        '\u{2019}' => '\'',
        '\u{2212}' => '-',
        c => c,
    }
}

/// The first stretch of words with a letter `known` refuses, as byte offsets. Such words side by
/// side stay together, so a right to left phrase keeps its order.
pub(crate) fn unknown_words(text: &str, known: impl Fn(char) -> bool) -> Option<(usize, usize)> {
    let at = text.find(|c| !known(c))?;
    let start = text.get(..at)?.rfind(' ').map_or(0, |space| space + 1);
    let mut end = at;
    loop {
        let rest = text.get(end..)?;
        end += rest.find(' ').unwrap_or(rest.len());
        let next = text.get(end + 1..).unwrap_or_default();
        let word = next.split(' ').next().unwrap_or_default();
        if word.chars().all(&known) {
            return Some((start, end));
        }
        end += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_words_are_cut_at_spaces_and_kept_together() {
        let cut = |text: &'static str| {
            unknown_words(text, |c| c.is_ascii()).map(|(a, b)| text.get(a..b).unwrap())
        };
        assert_eq!(cut("Target 24,510.00"), None);
        assert_eq!(cut("M\u{e4}rz 2026"), Some("M\u{e4}rz"));
        assert_eq!(cut("16 M\u{e4}rz"), Some("M\u{e4}rz"));
        assert_eq!(
            cut("ab \u{76ee}\u{6a19} \u{4fa1}\u{683c} 5 \u{65e5}"),
            Some("\u{76ee}\u{6a19} \u{4fa1}\u{683c}")
        );
    }
}
