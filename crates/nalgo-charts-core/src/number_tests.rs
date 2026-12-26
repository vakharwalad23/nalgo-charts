use super::*;

// A repeatable stream of bits, so a number that fails comes back on every run
fn seeded() -> impl FnMut() -> u64 {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    }
}

#[test]
fn fixed_decimals_match_the_standard_formatter() {
    let mut next = seeded();
    let mut values = vec![
        0.0,
        -0.0,
        0.125,
        0.375,
        2.5,
        -2.5,
        0.005,
        1.005,
        24_512.345,
        1.0e11,
        9.99e11,
        -0.0001,
        123_456_789.123_456,
    ];
    for _ in 0..60_000 {
        let r = next();
        let mantissa = (r >> 11) as f64 / (1u64 << 53) as f64;
        let magnitude = POW10[(r % 7) as usize];
        let sign = if r & 1 == 0 { 1.0 } else { -1.0 };
        let v = sign * mantissa * magnitude * 100.0;
        values.push(v);
        // Prices on a 0.05 tick, the common case on the axis
        values.push((v * 20.0).round() / 20.0);
    }
    for v in values {
        for d in [0, 1, 2, 3, 4, 8, 10] {
            let mut standard = format!("{v:.d$}");
            if !standard.contains(|c| ('1'..='9').contains(&c)) {
                standard = standard.replace('-', "");
            }
            assert_eq!(price(v, d), standard, "{v} with {d} decimals");
        }
    }
}

#[test]
fn halves_go_to_the_even_digit_and_padding_follows_the_last_exact_one() {
    assert_eq!(price(0.125, 2), "0.12");
    assert_eq!(price(0.375, 2), "0.38");
    assert_eq!(price(2.5, 0), "2");
    assert_eq!(price(0.5, 24), "0.500000000000000000000000");
    assert_eq!(price(f64::INFINITY, 2), "-");
    assert_eq!(price(1e39, 0), "-");
    assert_eq!(price(1e-300, 3), "0.000");
    assert_eq!(price(-0.04, 1), "0.0");
    assert_eq!(price(-0.06, 1), "-0.1");
}

#[test]
fn reading_matches_the_standard_parser() {
    let mut next = seeded();
    let mut texts: Vec<String> = [
        "0",
        "-0",
        "1",
        "24500.05",
        "1792122300000",
        "0.1",
        "0.30000000000000004",
        "1e2",
        "1.5E-3",
        "2e+3",
        "9007199254740993",
        "123456789012345678901234567890",
        "1e22",
        "1e23",
        "0.000000000000000000001",
        "8.41e21",
        "5e-324",
        "1e999",
    ]
    .map(str::to_owned)
    .to_vec();
    for _ in 0..200_000 {
        let r = next();
        let digits = next() >> (1 + r % 59);
        texts.push(format!("{digits}e-{}", (r >> 8) % 22));
        texts.push(format!("{digits}e{}", (r >> 8) % 19));
    }
    for text in texts {
        let expected: f64 = text.parse().unwrap();
        let close = expected.abs() < 1e-300;
        let got = parse(&text).unwrap();
        assert!(
            got == expected || (close && got.abs() < 1e-300),
            "{text}: {got}"
        );
    }
}

#[test]
fn text_that_is_no_number_is_refused() {
    for text in [
        "", "-", ".", "abc", "1.2.3", "1e", "1ex", "--1", "0x10", "NaN",
    ] {
        assert_eq!(parse(text), None, "{text}");
    }
}

#[test]
fn the_shortest_text_matches_the_standard_formatter() {
    let mut next = seeded();
    let mut values = vec![
        0.0,
        -0.0,
        1.0,
        0.1,
        0.236,
        1.618,
        24_510.55,
        1_792_122_300_000.0,
        0.1 + 0.2,
        1e20,
        -2.5,
    ];
    for _ in 0..60_000 {
        let r = next();
        values.push((r % 100_000_000) as f64 / 10_f64.powi((r >> 40) as i32 % 9));
        values.push((r >> 11) as f64 / (1_u64 << 53) as f64 * 1e5);
    }
    for v in values {
        assert_eq!(shortest(v), Some(format!("{v}")));
    }
    assert_eq!(shortest(f64::NAN), None);
    assert_eq!(shortest(1e300), None);
}
