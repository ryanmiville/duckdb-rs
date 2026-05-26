#![cfg(feature = "duckbox")]

use duckdb::{Connection, DuckboxLargeNumberRendering, DuckboxOptions, Error, Result};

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
            "│ wxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrs… │\n",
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
            conn.query_duckbox_with_options(case.sql, &options)?,
            case.expected,
            "{}",
            case.name
        );
    }

    Ok(())
}

#[test]
fn duckbox_custom_null_display() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_null_display("∅")?;

    assert_eq!(
        conn.query_duckbox_with_options("SELECT NULL AS missing;", &options)?,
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
        .query_duckbox("SELECT 'bad\0sql';")
        .expect_err("embedded NUL must fail before FFI");

    assert!(matches!(err, Error::NulError(_)));
    Ok(())
}

#[test]
fn duckbox_invalid_sql_returns_duckdb_failure_message() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let err = conn
        .query_duckbox("SELECT definitely_missing_column;")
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

    let first = conn.query_duckbox("SELECT 'first' AS value;")?;
    let second = conn.query_duckbox("SELECT 'second' AS value;")?;
    let third = conn.query_duckbox("SELECT 'first' AS value;")?;

    assert!(first.contains("first"));
    assert!(second.contains("second"));
    assert!(!second.contains("first"));
    assert_eq!(first, third);

    Ok(())
}

#[test]
fn duckbox_maximum_rows() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_maximum_rows(2);

    assert_eq!(
        conn.query_duckbox_with_options("SELECT * FROM range(6) AS t(i);", &options)?,
        "┌───────────┐\n│     i     │\n│   int64   │\n├───────────┤\n│         0 │\n│         · │\n│         · │\n│         · │\n│         5 │\n└───────────┘\n",
    );

    Ok(())
}

#[test]
fn duckbox_maximum_width_truncates() -> Result<()> {
    let conn = Connection::open_in_memory()?;
    let options = DuckboxOptions::default().with_maximum_width(80);

    assert_eq!(
        conn.query_duckbox_with_options("SELECT repeat('duck', 40) AS long_text;", &options)?,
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
        conn.query_duckbox_with_options("SELECT 123456789 AS big;", &none)?,
        "┌───────────┐\n│    big    │\n│   int32   │\n├───────────┤\n│ 123456789 │\n└───────────┘\n",
    );
    assert_eq!(
        conn.query_duckbox_with_options("SELECT 123456789 AS big;", &footer)?,
        "┌──────────────────┐\n│       big        │\n│      int32       │\n├──────────────────┤\n│    123456789     │\n│ (123.46 million) │\n└──────────────────┘\n",
    );
    assert_eq!(
        conn.query_duckbox_with_options("SELECT 123456789 AS big;", &all)?,
        "┌────────────────┐\n│      big       │\n│     int32      │\n├────────────────┤\n│ 123.46 million │\n└────────────────┘\n",
    );

    Ok(())
}
