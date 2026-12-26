use super::*;
use crate::paint::{Op, Recorder, Rect, Rgba};

macro_rules! painter {
    ($name:ident, $rank:expr) => {
        #[derive(Debug)]
        struct $name(u8);

        impl Plugin for $name {
            fn id(&self) -> &'static str {
                stringify!($name)
            }

            fn hooks(&self) -> Hooks {
                Hooks::paint(Place::UnderBars)
            }

            fn rank(&self) -> u8 {
                $rank
            }

            fn paint(&self, _: &Chart, _: &Frame, _: Place, p: &mut dyn Painter) {
                p.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), Rgba::rgb(self.0, 0, 0));
            }
        }
    };
}
painter!(Low, 10);
painter!(High, 20);
painter!(Outside, rank::LAST);

// A plugin that would panic if it were called where its hooks do not say
#[derive(Debug)]
struct Quiet;

impl Plugin for Quiet {
    fn id(&self) -> &'static str {
        "quiet"
    }

    fn hooks(&self) -> Hooks {
        Hooks::default()
    }

    fn paint(&self, _: &Chart, _: &Frame, _: Place, _: &mut dyn Painter) {
        panic!("not asked for");
    }
}

fn painted(chart: &Chart) -> Vec<u8> {
    let mut rec = Recorder::default();
    chart.paint_plugins(&chart.frame(), Place::UnderBars, &mut rec);
    let color = |op: &Op| match op {
        Op::Rect(_, c) => Some(c.r),
        _ => None,
    };
    rec.ops.iter().filter_map(color).collect()
}

#[test]
fn plugins_paint_by_rank_whatever_order_they_were_added_in() {
    let chart = Chart::new("1m", 60_000)
        .with(Outside(3))
        .with(High(2))
        .with(Low(1));
    assert_eq!(painted(&chart), [1, 2, 3]);
}

#[test]
fn a_plugin_added_again_takes_the_place_of_the_first() {
    let chart = Chart::new("1m", 60_000)
        .with(Low(1))
        .with(High(2))
        .with(Low(7));
    assert_eq!(painted(&chart), [7, 2]);
}

#[test]
fn only_the_hooks_a_plugin_names_are_called() {
    assert!(painted(&Chart::new("1m", 60_000).with(Quiet)).is_empty());
}

#[test]
fn a_plugin_is_reached_by_its_type() {
    let mut chart = Chart::new("1m", 60_000).with(Low(1));
    let gone = chart.with_plugin(|low: &mut Low, chart| {
        low.0 = 9;
        chart.plugin::<Low>().is_none()
    });
    assert_eq!(gone, Some(true));
    assert_eq!(chart.plugin::<Low>().map(|p| p.0), Some(9));
    assert_eq!(chart.with_plugin(|_: &mut High, _| ()), None);
}
