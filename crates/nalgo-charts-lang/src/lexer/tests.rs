//! Unit tests for the lexer.

use super::*;

fn toks(text: &str) -> Vec<Tok> {
    let mut d = Diagnostics::default();
    let lexed = lex(text, &mut d);
    assert!(!d.has_errors(), "{:?}", d.0);
    lexed.tokens.into_iter().map(|t| t.tok).collect()
}

#[test]
fn reads_literals() {
    assert_eq!(
        toks("12 0.5 1_000 2% 5m 1mo 09:20 15:15:30 2026-10-27 \"a\\\"b\""),
        vec![
            Tok::Number(12.0),
            Tok::Number(0.5),
            Tok::Number(1000.0),
            Tok::Percent(2.0),
            Tok::Duration(5, DurationUnit::Minutes),
            Tok::Duration(1, DurationUnit::Months),
            Tok::Time(9 * 3600 + 20 * 60),
            Tok::Time(15 * 3600 + 15 * 60 + 30),
            Tok::Date("2026-10-27".into()),
            Tok::Str("a\"b".into()),
            Tok::End,
        ]
    );
}

#[test]
fn reads_symbols_longest_first() {
    assert_eq!(
        toks("a<=b ?? c != d.e"),
        vec![
            Tok::Word("a".into()),
            Tok::Sym("<="),
            Tok::Word("b".into()),
            Tok::Sym("??"),
            Tok::Word("c".into()),
            Tok::Sym("!="),
            Tok::Word("d".into()),
            Tok::Sym("."),
            Tok::Word("e".into()),
            Tok::End,
        ]
    );
}

#[test]
fn keeps_comments_and_positions() {
    let mut d = Diagnostics::default();
    let lexed = lex("# head\nlet x = 1 # tail\n  y", &mut d);
    assert_eq!(lexed.comments.len(), 2);
    assert_eq!(lexed.comments[0].text, "head");
    assert_eq!(lexed.comments[1].span.line, 2);
    let y = &lexed.tokens[4];
    assert_eq!((y.span.line, y.span.column), (3, 3));
}

#[test]
fn reports_bad_input() {
    let mut d = Diagnostics::default();
    lex("x = 5mx $ \"open", &mut d);
    let codes: Vec<_> = d.0.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(
        codes,
        vec!["invalid_number", "unexpected_character", "unclosed_string"]
    );
    let mut d = Diagnostics::default();
    lex("25:00 1.5m", &mut d);
    let codes: Vec<_> = d.0.iter().map(|d| d.code.as_str()).collect();
    assert_eq!(codes, vec!["invalid_time", "invalid_duration"]);
}

#[test]
fn columns_count_characters_not_bytes() {
    let mut d = Diagnostics::default();
    let lexed = lex("\"\u{e9}\" x", &mut d);
    assert_eq!(lexed.tokens[1].span.column, 5);
}

#[test]
fn reads_colors_only_where_a_value_follows() {
    assert_eq!(
        toks("color #3B82c4 x = #2fa58f"),
        vec![
            Tok::Word("color".into()),
            Tok::Color("#3b82c4".into()),
            Tok::Word("x".into()),
            Tok::Sym("="),
            Tok::Color("#2fa58f".into()),
            Tok::End,
        ]
    );
    let mut d = Diagnostics::default();
    let lexed = lex(
        "let a = 1 #abcdef\n#facade\ncolor\n#123456\ncolor #12345g",
        &mut d,
    );
    assert_eq!(lexed.comments.len(), 4);
    assert!(lexed.tokens.iter().all(|t| !matches!(t.tok, Tok::Color(_))));
}
