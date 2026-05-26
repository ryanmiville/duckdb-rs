#![cfg(feature = "duckbox")]

use duckdb::{Connection, Result};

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
