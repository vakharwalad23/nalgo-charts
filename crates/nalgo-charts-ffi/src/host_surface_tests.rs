use super::super::BAR_FIELDS;
use nalgo_charts::sessions::SessionsChart;

use super::*;

const OPEN: f64 = 1_792_122_300_000.0;
const MIN: f64 = 60_000.0;

fn host() -> ChartHost {
    let mut host = ChartHost::new();
    host.resize(800.0, 500.0);
    let input = host.numbers(100 * BAR_FIELDS);
    for (i, bar) in input.as_chunks_mut::<BAR_FIELDS>().0.iter_mut().enumerate() {
        let mid = 24_600.0 + (i as f64 * 0.4).sin() * 20.0;
        bar.copy_from_slice(&[
            OPEN + i as f64 * MIN,
            mid,
            mid + 5.0,
            mid - 5.0,
            mid + 1.0,
            1.0,
        ]);
    }
    host.load(100, true);
    host
}

fn text(host: &mut ChartHost, value: &str) -> usize {
    host.text_input(value.len())
        .copy_from_slice(value.as_bytes());
    value.len()
}

#[test]
fn sessions_bands_and_the_session_open_reach_the_chart() {
    let mut host = host();
    let pairs = host.numbers(6);
    pairs.copy_from_slice(&[OPEN, OPEN + 375.0 * MIN, 5.0, 1.0, f64::NAN, 1.0]);
    host.set_sessions(3);
    host.set_session_open(OPEN);
    host.set_session_open(-1.0);
    let bands = format!(
        "{}\t{}\tPre-open\n{}\t{}\tClosing auction\n",
        OPEN as i64,
        OPEN as i64 + 600_000,
        OPEN as i64 + 3_000_000,
        OPEN as i64 + 3_600_000
    );
    let n = text(&mut host, &bands);
    assert!(host.set_bands(n));
    assert_eq!(host.chart.placed_bands().len(), 2);
    for bad in ["1\t2", "x\t2\tl", "5\t1\tbackwards"] {
        let n = text(&mut host, bad);
        assert!(!host.set_bands(n), "{bad}");
    }
    assert_eq!(host.chart.placed_bands().len(), 2);
    host.set_bands_visible(false);
    assert!(!host.chart.bands_visible());
    host.set_volume(false);
    assert!(!host.chart.settings.volume);
}

#[test]
fn terms_read_decimals_and_refuse_a_bad_tick() {
    let mut host = host();
    let n = text(&mut host, "0.10\t25000\t24000");
    assert!(host.set_terms(n));
    assert_eq!(host.chart.terms().tick_size.to_string(), "0.10");
    assert_eq!(
        host.chart.terms().upper_limit.map(|d| d.to_string()),
        Some("25000".into())
    );
    let n = text(&mut host, "0.05\t\t");
    assert!(host.set_terms(n));
    assert_eq!(host.chart.terms().lower_limit, None);
    for bad in ["0\t\t", "x\t\t", "0.05\t\t\t", "0.05"] {
        let n = text(&mut host, bad);
        assert!(!host.set_terms(n), "{bad}");
    }
}

#[test]
fn zones_come_as_pairs_of_numbers_or_are_refused_whole() {
    let mut host = ChartHost::new();
    let set = |host: &mut ChartHost, numbers: &[f64], shown, exchange| {
        host.numbers(numbers.len()).copy_from_slice(numbers);
        host.set_zones(shown, exchange)
    };
    assert!(set(&mut host, &[0.0, 19_800.0], 1, 0));
    let changes = [0.0, -14_400.0, 1.793_512_8e12, -18_000.0, 0.0, 3_600.0];
    assert!(set(&mut host, &changes, 2, 1));
    // A change of timeframe keeps them
    let kept = host.chart.zones().1.clone();
    assert_eq!(kept.offset_at(0), 3_600);
    let len = text(&mut host, "5m");
    assert!(host.configure(300_000.0, len));
    assert_eq!(host.chart.zones().1, &kept);
    assert!(!set(&mut host, &[5.0, 0.0, 5.0, 60.0, 0.0, 0.0], 2, 0));
    assert!(!set(&mut host, &[0.0, 1e9], 1, 0));
    assert!(!host.set_zones(9_000, 9_000));
}

#[cfg(feature = "zones")]
#[test]
fn zones_are_known_by_name() {
    let mut host = host();
    let time = |host: &ChartHost, ms: i64| {
        (
            host.chart.zones().0.offset_at(ms),
            host.chart.zones().1.offset_at(ms),
        )
    };
    let (winter, summer) = (1_768_478_400_000, 1_784_116_800_000);
    let n = text(&mut host, "America/New_York\tAsia/Kolkata");
    assert!(host.set_zone_names(n));
    assert_eq!(time(&host, winter), (-5 * 3_600, 19_800));
    assert_eq!(time(&host, summer), (-4 * 3_600, 19_800));
    let n = text(&mut host, "Europe/Berlin\t");
    assert!(host.set_zone_names(n));
    assert_eq!(time(&host, summer), (7_200, 7_200));
    for unknown in ["Mars/Olympus\t", "UTC\tnowhere", ""] {
        let n = text(&mut host, unknown);
        assert!(!host.set_zone_names(n), "{unknown}");
    }
    assert_eq!(time(&host, summer), (7_200, 7_200));
}
