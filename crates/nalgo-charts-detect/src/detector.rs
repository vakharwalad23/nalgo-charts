//! One series at one pivot scale: takes closed bars, confirms pivots, finds patterns when a
//! pivot confirms and moves live patterns through their stages.

use std::collections::VecDeque;

use crate::bars::{Atr, Bar, Recent};
use crate::kind::{Family, KindSet, Stage};
use crate::pattern::Pattern;
use crate::pivots::{Pivot, Zigzag};
use crate::quality::Parts;
use crate::rules::{self, Candidate, Ctx};
use crate::settings::{MAX_LIVE, Options, PIVOTS_KEPT};

/// Ids remembered so a pattern reports each stage once.
const SEEN_KEPT: usize = 64;

/// A stage a pattern reached on a bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// The pattern as it stood at that bar.
    pub pattern: Pattern,
}

/// Chart pattern detector for one series and scale.
#[derive(Clone, Debug)]
pub struct Detector {
    options: Options,
    kinds: KindSet,
    next: u64,
    atr: Atr,
    last_atr: Option<f64>,
    bars: Recent,
    zigzag: Zigzag,
    pivots: VecDeque<Pivot>,
    live: Vec<Pattern>,
    seen: VecDeque<u64>,
    done_until: Vec<(Family, u64)>,
}

impl Detector {
    /// A detector finding `kinds`.
    pub fn new(options: Options, kinds: KindSet) -> Self {
        Self {
            options,
            kinds,
            next: 0,
            atr: Atr::default(),
            last_atr: None,
            bars: Recent::default(),
            zigzag: Zigzag::new(options.scale.depth(), options.scale.min_bars()),
            pivots: VecDeque::with_capacity(PIVOTS_KEPT),
            live: Vec::new(),
            seen: VecDeque::with_capacity(SEEN_KEPT),
            done_until: Vec::new(),
        }
    }

    /// The swing still forming, drawn dashed; it never fires.
    pub fn tentative(&self) -> Option<Pivot> {
        self.zigzag.tentative()
    }

    /// Patterns forming or broken out.
    pub fn live(&self) -> &[Pattern] {
        &self.live
    }

    /// Takes a closed bar and writes the stages patterns reached on it.
    pub fn push(&mut self, bar: &Bar, events: &mut Vec<Event>) {
        let index = self.next;
        self.next += 1;
        self.bars.push(index, *bar);
        let atr = self.atr.update(bar);
        if let Some(atr) = atr.or(self.last_atr) {
            self.step(index, bar, atr, events);
        }
        self.last_atr = atr.or(self.last_atr);
        let Some(pivot) = self.zigzag.update(index, bar, atr) else {
            return;
        };
        if self.pivots.len() == PIVOTS_KEPT {
            self.pivots.pop_front();
        }
        self.pivots.push_back(pivot);
        let Some(atr) = atr else { return };
        let pivots: Vec<Pivot> = self.pivots.iter().copied().collect();
        let ctx = Ctx {
            pivots: &pivots,
            bars: &self.bars,
            atr,
            options: &self.options,
            kinds: self.kinds,
        };
        let mut found = rules::find(&ctx);
        found.retain(|c| {
            let ends = c.pivots.first().zip(c.pivots.last());
            ends.is_none_or(|(first, last)| self.bars.dense(first.index, last.index))
        });
        for c in found {
            self.admit(c, index, bar, atr, events);
        }
    }

    fn step(&mut self, index: u64, bar: &Bar, atr: f64, events: &mut Vec<Event>) {
        let mut ended = Vec::new();
        for (i, p) in self.live.iter_mut().enumerate() {
            let mut dropped = false;
            if p.step(index, bar, atr, &self.options, &self.bars, &mut dropped) {
                events.push(Event { pattern: p.clone() });
            }
            if dropped || p.stage.is_final() {
                ended.push(i);
            }
        }
        for i in ended.into_iter().rev() {
            let p = self.live.remove(i);
            self.close_family(p.kind.family(), p.last_index());
        }
    }

    fn close_family(&mut self, family: Family, until: u64) {
        match self.done_until.iter_mut().find(|(f, _)| *f == family) {
            Some((_, u)) => *u = (*u).max(until),
            None => self.done_until.push((family, until)),
        }
    }

    fn admit(&mut self, c: Candidate, index: u64, bar: &Bar, atr: f64, events: &mut Vec<Event>) {
        let parts = Parts::of(&c.pivots, c.fit, c.extra, &self.bars, atr);
        let fresh = Pattern::new(c.clone(), self.options.scale, index, bar, parts);
        if let Some(same) = self.live.iter_mut().find(|p| p.id == fresh.id) {
            if same.stage == Stage::Forming {
                same.refit(c, parts, index);
            }
            return;
        }
        if self.seen.contains(&fresh.id) {
            return;
        }
        let family = fresh.kind.family();
        let first = fresh.first_index();
        if self
            .done_until
            .iter()
            .any(|(f, u)| *f == family && first < *u)
        {
            return;
        }
        let overlaps = |p: &Pattern| {
            p.kind.family() == family
                && p.first_index() <= fresh.last_index()
                && first <= p.last_index()
        };
        if self
            .live
            .iter()
            .any(|p| overlaps(p) && (p.stage != Stage::Forming || p.quality >= fresh.quality))
        {
            return;
        }
        self.live.retain(|p| !overlaps(p));
        if self.live.len() >= MAX_LIVE {
            let weakest = self
                .live
                .iter()
                .enumerate()
                .filter(|(_, p)| p.stage == Stage::Forming)
                .min_by_key(|(_, p)| p.quality)
                .map(|(i, p)| (i, p.quality));
            match weakest {
                Some((i, q)) if q < fresh.quality => {
                    self.live.remove(i);
                }
                _ => return,
            }
        }
        if self.seen.len() == SEEN_KEPT {
            self.seen.pop_front();
        }
        self.seen.push_back(fresh.id);
        events.push(Event {
            pattern: fresh.clone(),
        });
        self.live.push(fresh);
    }
}
