#![cfg(feature = "duckbox")]

use duckdb::{Connection, DuckboxLargeNumberRendering, DuckboxOptions, Error, Result};

struct DuckboxOracle {
    name: &'static str,
    sql: &'static str,
    expected: &'static str,
    enabled: bool,
    future_issue: &'static str,
}

const ORACLE_CASES: &[DuckboxOracle] = &[
    DuckboxOracle {
        name: "basic scalar and text",
        sql: "SELECT 42 AS answer, 'quack' AS sound;",
        expected: "┌────────┬─────────┐\n│ answer │  sound  │\n│ int32  │ varchar │\n├────────┼─────────┤\n│     42 │ quack   │\n└────────┴─────────┘\n",
        enabled: true,
        future_issue: "current slice",
    },
    DuckboxOracle {
        name: "large value truncation",
        sql: "SELECT repeat('duck', 40) AS long_text;",
        expected: "",
        enabled: false,
        future_issue: "future duckbox large value rendering slice",
    },
    DuckboxOracle {
        name: "readable large number footer",
        sql: "SELECT 1000000000000 AS big;",
        expected: "",
        enabled: false,
        future_issue: "future duckbox readable number rendering slice",
    },
    DuckboxOracle {
        name: "wide all-types regression shape",
        sql: "SELECT 1::TINYINT AS tiny, NULL AS missing, DATE '1992-09-20' AS day;",
        expected: "",
        enabled: false,
        future_issue: "future duckbox rendering mode regression slice",
    },
];

#[test]
fn duckbox_oracle_cases() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    for case in ORACLE_CASES {
        if !case.enabled {
            eprintln!("skipping {} until {}", case.name, case.future_issue);
            continue;
        }
        assert_eq!(conn.query_duckbox(case.sql)?, case.expected, "{}", case.name);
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
