#![cfg(feature = "duckbox")]

use duckdb::{
    Connection, DuckboxColorMode, DuckboxLargeNumberRendering, DuckboxOptions, DuckboxRenderMode, DuckboxRowLimit,
    DuckboxSeparator, Error, Result, named_params,
};

#[derive(Clone, Copy, Debug, Default)]
struct OracleOptions {
    maximum_width: Option<u64>,
}

impl OracleOptions {
    fn duckbox_options(self) -> DuckboxOptions {
        let mut options = DuckboxOptions::default();
        if let Some(width) = self.maximum_width {
            options = options.with_maximum_width(width);
        }
        options
    }
}

struct DuckboxOracle {
    name: &'static str,
    sql: &'static str,
    options: OracleOptions,
    expected: &'static str,
}

const ORACLE_CASES: &[DuckboxOracle] = &[
    DuckboxOracle {
        name: "basic scalar and text",
        sql: "SELECT 42 AS answer, 'quack' AS sound;",
        options: OracleOptions { maximum_width: None },
        expected: "┌────────┬─────────┐\n│ answer │  sound  │\n│ int32  │ varchar │\n├────────┼─────────┤\n│     42 │ quack   │\n└────────┴─────────┘\n",
    },
    DuckboxOracle {
        name: "default NULL rendering",
        sql: "SELECT NULL AS missing;",
        options: OracleOptions { maximum_width: None },
        expected: "┌─────────┐\n│ missing │\n│  int32  │\n├─────────┤\n│    NULL │\n└─────────┘\n",
    },
    DuckboxOracle {
        name: "empty result rendering",
        sql: "SELECT 42 AS answer, 'quack' AS sound WHERE false;",
        options: OracleOptions { maximum_width: None },
        expected: "┌────────┬─────────┐\n│ answer │  sound  │\n│ int32  │ varchar │\n└────────┴─────────┘\n       0 rows     \n",
    },
    DuckboxOracle {
        name: "newline escaping",
        sql: "SELECT 'hello\nworld' AS text;",
        options: OracleOptions { maximum_width: None },
        expected: "┌──────────────┐\n│     text     │\n│   varchar    │\n├──────────────┤\n│ hello\\nworld │\n└──────────────┘\n",
    },
    DuckboxOracle {
        name: "numeric right alignment and string left alignment",
        sql: "SELECT 1 AS n, 'duck' AS s UNION ALL SELECT 12345, 'goose';",
        options: OracleOptions { maximum_width: None },
        expected: "┌───────┬─────────┐\n│   n   │    s    │\n│ int32 │ varchar │\n├───────┼─────────┤\n│     1 │ duck    │\n│ 12345 │ goose   │\n└───────┴─────────┘\n",
    },
    DuckboxOracle {
        name: "long value truncation",
        sql: "SELECT repeat('abcdefghijklmnopqrstuvwxyz', 10000) AS long_text;",
        options: OracleOptions {
            maximum_width: Some(80),
        },
        expected: concat!(
            "┌──────────────────────────────────────────────────────────────────────────────┐\n",
            "│                                  long_text                                   │\n",
            "│                                   varchar                                    │\n",
            "├──────────────────────────────────────────────────────────────────────────────┤\n",
            "│ abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwx │\n",
            "│ yzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuv │\n",
            "│ wxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrst │\n",
            "│ uvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqr │\n",
            "│ stuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnop │\n",
            "│ qrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmn │\n",
            "│ opqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijkl │\n",
            "│ mnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghij │\n",
            "│ klmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefgh │\n",
            "│ ijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdef │\n",
            "│ ghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcd │\n",
            "│ efghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzab │\n",
            "│ cdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz │\n",
            "│ abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwx │\n",
            "│ yzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuv │\n",
            "│ wxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrst │\n",
            "│ uvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqr │\n",
            "│ stuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnop │\n",
            "│ qrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmn │\n",
            "│ opqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijkl │\n",
            "│ mnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghij │\n",
            "│ klmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefgh │\n",
            "│ ijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdef │\n",
            "│ ghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcd │\n",
            "│ efghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzab │\n",
            "│ cdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz │\n",
            "│ abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwx │\n",
            "│ yzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuv │\n",
            "│ wxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrst │\n",
            "│ uvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqr │\n",
            "│ stuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnop │\n",
            "│ qrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmn │\n",
            "│ opqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijkl │\n",
            "│ mnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghij │\n",
            "│ klmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefgh │\n",
            "│ ijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcde… │\n",
            "└──────────────────────────────────────────────────────────────────────────────┘\n",
        ),
    },
    DuckboxOracle {
        name: "unicode grapheme smoke",
        sql: "SELECT '🇺🇸 flag' AS emoji, 'é' AS accent;",
        options: OracleOptions {
            maximum_width: Some(80),
        },
        expected: "┌─────────┬─────────┐\n│  emoji  │ accent  │\n│ varchar │ varchar │\n├─────────┼─────────┤\n│ 🇺🇸 flag  │ é       │\n└─────────┴─────────┘\n",
    },
];

#[test]
fn duckbox_oracle_cases() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    for case in ORACLE_CASES {
        let options = case.options.duckbox_options();
        assert_eq!(
            conn.query_duckbox_with_options(case.sql, [], &options)?,
            case.expected,
            "{}",
            case.name
        );
    }

    Ok(())
}

fn strip_ansi(input: &str) -> String {
    let mut stripped = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for code in chars.by_ref() {
                if code == 'm' {
                    break;
                }
            }
        } else {
            stripped.push(ch);
        }
    }
    stripped
}

#[test]
fn duckbox_default_color_mode_is_plain() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let rendered = conn.query_duckbox("SELECT NULL AS missing;", [])?;

    assert!(!rendered.contains("\x1b["), "{rendered:?}");
    Ok(())
}

#[test]
fn duckbox_color_mode_always_emits_cli_default_ansi() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_color_mode(DuckboxColorMode::Always);

    let colored =
        conn.query_duckbox_with_options("SELECT 42 AS answer, NULL AS missing, 'duck' AS word;", [], &options)?;
    let plain = conn.query_duckbox("SELECT 42 AS answer, NULL AS missing, 'duck' AS word;", [])?;

    assert!(colored.contains("\x1b[90m┌"), "{colored:?}");
    assert!(colored.contains("\x1b[90mint32\x1b[00m"), "{colored:?}");
    assert!(colored.contains("\x1b[90mNULL\x1b[00m"), "{colored:?}");
    assert!(colored.contains("answer"), "{colored:?}");
    assert!(!colored.contains("\x1b[90manswer"), "{colored:?}");
    assert!(colored.contains("duck"), "{colored:?}");
    assert_eq!(strip_ansi(&colored), plain);
    Ok(())
}

#[test]
fn duckbox_custom_null_display() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_null_display("∅")?;

    assert_eq!(
        conn.query_duckbox_with_options("SELECT NULL AS missing;", [], &options)?,
        "┌─────────┐\n│ missing │\n│  int32  │\n├─────────┤\n│       ∅ │\n└─────────┘\n",
    );

    Ok(())
}

#[test]
fn duckbox_null_display_rejects_embedded_nul() {
    let err = DuckboxOptions::default()
        .with_null_display("bad\0null")
        .expect_err("embedded NUL must fail before FFI");

    assert!(matches!(err, Error::NulError(_)));
}

#[test]
fn duckbox_sql_rejects_embedded_nul() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let err = conn
        .query_duckbox("SELECT 'bad\0sql';", [])
        .expect_err("embedded NUL must fail before FFI");

    assert!(matches!(err, Error::NulError(_)));
    Ok(())
}

#[test]
fn duckbox_invalid_sql_returns_duckdb_failure_message() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let err = conn
        .query_duckbox("SELECT definitely_missing_column;", [])
        .expect_err("invalid SQL must return DuckDB failure");

    match err {
        Error::DuckDBFailure(_, Some(message)) => {
            assert!(message.contains("definitely_missing_column"), "{message}");
        }
        other => panic!("expected DuckDBFailure with message, got {other:?}"),
    }

    Ok(())
}

#[test]
fn duckbox_repeated_calls_return_independent_strings() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    let first = conn.query_duckbox("SELECT 'first' AS value;", [])?;
    let second = conn.query_duckbox("SELECT 'second' AS value;", [])?;
    let third = conn.query_duckbox("SELECT 'first' AS value;", [])?;

    assert!(first.contains("first"));
    assert!(second.contains("second"));
    assert!(!second.contains("first"));
    assert_eq!(first, third);

    Ok(())
}

#[test]
fn duckbox_connection_positional_params() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    let rendered = conn.query_duckbox("SELECT ? AS n, ? AS word;", (7i32, "duck"))?;

    assert!(rendered.contains("│     7 │ duck"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_statement_positional_params() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let mut stmt = conn.prepare("SELECT ? AS n, ? AS word;")?;

    let rendered = stmt.query_duckbox((7i32, "duck"))?;

    assert!(rendered.contains("│     7 │ duck"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_named_params() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    let rendered = conn.query_duckbox(
        "SELECT $n AS n, $word AS word;",
        named_params! { "n": 7i32, "word": "duck" },
    )?;

    assert!(rendered.contains("│     7 │ duck"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_named_params_reject_missing_param() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let err = conn
        .query_duckbox("SELECT $n, $word;", named_params! { "n": 7i32 })
        .unwrap_err();

    assert_eq!(err, Error::InvalidParameterName("word".to_owned()));
    Ok(())
}

#[test]
fn duckbox_named_params_reject_extra_param() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let err = conn
        .query_duckbox("SELECT $n;", named_params! { "n": 7i32, "extra": 8i32 })
        .unwrap_err();

    assert_eq!(err, Error::InvalidParameterName("extra".to_owned()));
    Ok(())
}

#[test]
fn duckbox_options_apply_with_params() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_null_display("∅")?;

    assert_eq!(
        conn.query_duckbox_with_options("SELECT ? AS missing;", [Option::<i32>::None], &options)?,
        "┌─────────┐\n│ missing │\n│  int32  │\n├─────────┤\n│       ∅ │\n└─────────┘\n",
    );

    Ok(())
}

#[test]
fn duckbox_repeated_prepared_calls_return_independent_strings() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let mut stmt = conn.prepare("SELECT ? AS value;")?;

    let first = stmt.query_duckbox(["first"])?;
    let second = stmt.query_duckbox(["second"])?;
    let third = stmt.query_duckbox(["first"])?;

    assert!(first.contains("first"));
    assert!(second.contains("second"));
    assert!(!second.contains("first"));
    assert_eq!(first, third);

    Ok(())
}

#[test]
fn duckbox_default_width_hides_columns() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let columns = (0..30).map(|i| format!("{i} AS c{i}")).collect::<Vec<_>>().join(", ");
    let rendered = conn.query_duckbox(&format!("SELECT {columns};"), [])?;

    assert!(rendered.contains("│ … │"), "{rendered}");
    assert!(rendered.contains("30 columns"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_default_maximum_rows_matches_cli() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let rendered = conn.query_duckbox("SELECT * FROM range(44) AS t(i);", [])?;

    assert!(rendered.contains("│          0 │"), "{rendered}");
    assert!(rendered.contains("│         43 │"), "{rendered}");
    assert!(rendered.contains("(40 shown)"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_maximum_rows() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_maximum_rows(2);

    assert_eq!(
        conn.query_duckbox_with_options("SELECT * FROM range(6) AS t(i);", [], &options)?,
        "┌───────────┐\n│     i     │\n│   int64   │\n├───────────┤\n│         0 │\n│         · │\n│         · │\n│         · │\n│         5 │\n└───────────┘\n",
    );

    Ok(())
}

#[test]
fn duckbox_render_mode_columns() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let rows = DuckboxOptions::default().with_render_mode(DuckboxRenderMode::Rows);
    let columns = DuckboxOptions::default().with_render_mode(DuckboxRenderMode::Columns);

    let row_rendered = conn.query_duckbox_with_options("SELECT 1 AS id, 'duck' AS bird;", [], &rows)?;
    let column_rendered = conn.query_duckbox_with_options("SELECT 1 AS id, 'duck' AS bird;", [], &columns)?;

    assert_ne!(row_rendered, column_rendered);
    assert!(column_rendered.contains("id"), "{column_rendered}");
    assert!(column_rendered.contains("bird"), "{column_rendered}");
    assert!(column_rendered.contains("duck"), "{column_rendered}");
    Ok(())
}

#[test]
fn duckbox_maximum_analyze_rows_option_is_accepted() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_maximum_analyze_rows(DuckboxRowLimit::Rows(1));

    let rendered = conn.query_duckbox_with_options("SELECT 'duck' AS v;", [], &options)?;

    assert!(rendered.contains("duck"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_decimal_separator() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_decimal_separator(DuckboxSeparator::Byte(b','))?;

    let rendered = conn.query_duckbox_with_options("SELECT 1234.5::DECIMAL(8, 2) AS n;", [], &options)?;

    assert!(rendered.contains("1234,50"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_thousand_separator() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_thousand_separator(DuckboxSeparator::Byte(b','))?;

    let rendered = conn.query_duckbox_with_options("SELECT 1234567 AS n;", [], &options)?;

    assert!(rendered.contains("1,234,567"), "{rendered}");
    Ok(())
}

#[test]
fn duckbox_separator_rejects_invalid_inputs() {
    assert!(DuckboxSeparator::try_from("xx").is_err());
    assert!(DuckboxSeparator::try_from("∅").is_err());
    assert!(
        DuckboxOptions::default()
            .with_decimal_separator(DuckboxSeparator::Byte(0))
            .is_err()
    );
}

#[test]
fn duckbox_maximum_width_truncates() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_maximum_width(80);

    assert_eq!(
        conn.query_duckbox_with_options("SELECT repeat('duck', 40) AS long_text;", [], &options)?,
        "┌──────────────────────────────────────────────────────────────────────────────┐\n│                                  long_text                                   │\n│                                   varchar                                    │\n├──────────────────────────────────────────────────────────────────────────────┤\n│ duckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduck │\n│ duckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduckduck │\n│ duckduck                                                                     │\n└──────────────────────────────────────────────────────────────────────────────┘\n",
    );

    Ok(())
}

#[test]
fn duckbox_large_number_rendering_modes() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    let none = DuckboxOptions::default().with_large_number_rendering(DuckboxLargeNumberRendering::None);
    let footer = DuckboxOptions::default().with_large_number_rendering(DuckboxLargeNumberRendering::Footer);
    let all = DuckboxOptions::default().with_large_number_rendering(DuckboxLargeNumberRendering::All);

    assert_eq!(
        conn.query_duckbox_with_options("SELECT 123456789 AS big;", [], &none)?,
        "┌───────────┐\n│    big    │\n│   int32   │\n├───────────┤\n│ 123456789 │\n└───────────┘\n",
    );
    assert_eq!(
        conn.query_duckbox_with_options("SELECT 123456789 AS big;", [], &footer)?,
        "┌──────────────────┐\n│       big        │\n│      int32       │\n├──────────────────┤\n│    123456789     │\n│ (123.46 million) │\n└──────────────────┘\n",
    );
    assert_eq!(
        conn.query_duckbox_with_options("SELECT 123456789 AS big;", [], &all)?,
        "┌────────────────┐\n│      big       │\n│     int32      │\n├────────────────┤\n│ 123.46 million │\n└────────────────┘\n",
    );

    Ok(())
}
