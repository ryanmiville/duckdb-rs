# Duckbox renderer usage

Duckbox is DuckDB's native box/table renderer. In `duckdb-rs`, it returns a rendered `String` from a `Connection` or prepared `Statement`.

## Enable it

Duckbox is behind the `duckbox` Cargo feature.

```toml
[dependencies]
duckdb = { version = "...", features = ["duckbox"] }
```

For the in-repo example REPL:

```sh
cargo run --example repl --features duckbox -- -c "SELECT 42 AS answer"
```

## Basic query

```rust
use duckdb::{Connection, Result};

fn main() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    let rendered = conn.query_duckbox(
        "SELECT 42 AS answer, 'quack' AS sound;",
        [],
    )?;

    print!("{rendered}");
    Ok(())
}
```

Output is a UTF-8 `String` containing DuckDB box-drawing characters.

## Parameters

`query_duckbox` accepts the same parameter forms as normal duckdb-rs queries.

### Positional parameters

```rust
let rendered = conn.query_duckbox(
    "SELECT ? AS n, ? AS word;",
    (7_i32, "duck"),
)?;
```

### Named parameters

```rust
use duckdb::named_params;

let rendered = conn.query_duckbox(
    "SELECT $n AS n, $word AS word;",
    named_params! { "n": 7_i32, "word": "duck" },
)?;
```

### Prepared statements

```rust
let mut stmt = conn.prepare("SELECT ? AS value;")?;

let first = stmt.query_duckbox(["first"])?;
let second = stmt.query_duckbox(["second"])?;
```

## Options

Use `DuckboxOptions` with `query_duckbox_with_options`.

```rust
use duckdb::{Connection, DuckboxOptions, Result};

let options = DuckboxOptions::default()
    .with_maximum_width(80)
    .with_maximum_rows(40);

let rendered = conn.query_duckbox_with_options(
    "SELECT * FROM range(100) AS t(i);",
    [],
    &options,
)?;
```

Options are builder-style. Methods that validate string/byte input return `Result<Self>`.

## Defaults

`DuckboxOptions::default()` intentionally mirrors DuckDB CLI duckbox behavior where a library context can do so:

| Option | Default |
| --- | --- |
| Maximum width | `DuckboxMaximumWidth::Auto` (`0`: DuckDB terminal/fallback width logic) |
| Maximum rows | `DuckboxRowLimit::Rows(40)` |
| Maximum analyze rows | `DuckboxRowLimit::Auto` |
| NULL display | DuckDB default: `NULL` |
| Render mode | `DuckboxRenderMode::Rows` |
| Decimal separator | `DuckboxSeparator::None` |
| Thousand separator | `DuckboxSeparator::None` |
| Large-number rendering | `DuckboxLargeNumberRendering::Auto` |
| Color | `DuckboxColorMode::Never` |

`DuckboxLargeNumberRendering::Auto` follows DuckDB shell's default policy. Because the Rust renderer has no stdout terminal context, auto resolves to non-console behavior: `None`.

## Width control

### Simple cell width

```rust
let options = DuckboxOptions::default().with_maximum_width(100);
```

### Typed width limit

```rust
use duckdb::{DuckboxMaximumWidth, DuckboxOptions};

let auto = DuckboxOptions::default()
    .with_maximum_width_limit(DuckboxMaximumWidth::Auto);

let fixed = DuckboxOptions::default()
    .with_maximum_width_limit(DuckboxMaximumWidth::Cells(100));

let unlimited = DuckboxOptions::default()
    .with_maximum_width_limit(DuckboxMaximumWidth::Unlimited);
```

`Auto` delegates width selection to DuckDB. `Cells(n)` sets an explicit display-cell budget. `Unlimited` removes the width cap.

## Row limits

### Maximum rendered rows

```rust
let options = DuckboxOptions::default().with_maximum_rows(10);
```

For typed sentinel states:

```rust
use duckdb::{DuckboxOptions, DuckboxRowLimit};

let options = DuckboxOptions::default()
    .with_maximum_row_limit(DuckboxRowLimit::Unlimited);
```

### Maximum analyze rows

Duckbox analyzes rows to decide column widths. Configure that separately:

```rust
use duckdb::{DuckboxOptions, DuckboxRowLimit};

let options = DuckboxOptions::default()
    .with_maximum_analyze_rows(DuckboxRowLimit::Rows(1_000));
```

Available row-limit states:

- `DuckboxRowLimit::Auto`
- `DuckboxRowLimit::Rows(u64)`
- `DuckboxRowLimit::Unlimited`

## NULL display

```rust
let options = DuckboxOptions::default()
    .with_null_display("∅")?;
```

Embedded NUL bytes are rejected before FFI:

```rust
assert!(DuckboxOptions::default()
    .with_null_display("bad\0null")
    .is_err());
```

## Render mode

Duckbox can render normal row-wise tables or column-wise records.

```rust
use duckdb::{DuckboxOptions, DuckboxRenderMode};

let rows = DuckboxOptions::default()
    .with_render_mode(DuckboxRenderMode::Rows);

let columns = DuckboxOptions::default()
    .with_render_mode(DuckboxRenderMode::Columns);
```

`Rows` matches normal CLI output. `Columns` is useful for very wide single-row results.

## Numeric separators

DuckDB CLI accepts `none`, `space`, or exactly one byte for decimal/thousand separators. The Rust API models that with `DuckboxSeparator`.

```rust
use duckdb::{DuckboxOptions, DuckboxSeparator};

let options = DuckboxOptions::default()
    .with_decimal_separator(DuckboxSeparator::Byte(b','))?
    .with_thousand_separator(DuckboxSeparator::Byte(b'_'))?;
```

Conveniences:

```rust
let none = DuckboxSeparator::None;
let space = DuckboxSeparator::Space;
let comma = DuckboxSeparator::try_from(",")?;
let also_none = DuckboxSeparator::try_from("none")?;
let also_space = DuckboxSeparator::try_from("space")?;
```

Invalid separators are rejected before FFI:

```rust
assert!(DuckboxSeparator::try_from("xx").is_err()); // more than one byte
assert!(DuckboxSeparator::try_from("∅").is_err());  // multi-byte UTF-8
assert!(DuckboxOptions::default()
    .with_decimal_separator(DuckboxSeparator::Byte(0))
    .is_err()); // NUL
```

## Large-number rendering

```rust
use duckdb::{DuckboxLargeNumberRendering, DuckboxOptions};

let plain = DuckboxOptions::default()
    .with_large_number_rendering(DuckboxLargeNumberRendering::None);

let footer = DuckboxOptions::default()
    .with_large_number_rendering(DuckboxLargeNumberRendering::Footer);

let all = DuckboxOptions::default()
    .with_large_number_rendering(DuckboxLargeNumberRendering::All);
```

Modes:

- `Auto`: shell default; resolves to `None` in the Rust library context.
- `None`: render raw numeric values.
- `Footer`: add human-readable hints for eligible single-row large numbers.
- `All`: replace eligible large numbers with human-readable forms in table cells.

## ANSI color

Duckbox output is plain text by default. Enable ANSI color escapes explicitly:

```rust
use duckdb::{DuckboxColorMode, DuckboxOptions};

let options = DuckboxOptions::default()
    .with_color_mode(DuckboxColorMode::Always);
```

Modes:

- `Never`: no ANSI escapes.
- `Always`: render ANSI escapes matching DuckDB CLI result highlighting.

## Complete example

```rust
use duckdb::{
    Connection, DuckboxColorMode, DuckboxLargeNumberRendering, DuckboxOptions,
    DuckboxRenderMode, DuckboxRowLimit, DuckboxSeparator, Result,
};

fn main() -> Result<()> {
    let conn = Connection::open_in_memory()?;

    let options = DuckboxOptions::default()
        .with_maximum_width(100)
        .with_maximum_row_limit(DuckboxRowLimit::Rows(40))
        .with_maximum_analyze_rows(DuckboxRowLimit::Auto)
        .with_null_display("∅")?
        .with_render_mode(DuckboxRenderMode::Rows)
        .with_decimal_separator(DuckboxSeparator::Byte(b'.'))?
        .with_thousand_separator(DuckboxSeparator::Byte(b','))?
        .with_large_number_rendering(DuckboxLargeNumberRendering::Footer)
        .with_color_mode(DuckboxColorMode::Never);

    let rendered = conn.query_duckbox_with_options(
        "SELECT 123456789 AS big, NULL AS missing;",
        [],
        &options,
    )?;

    print!("{rendered}");
    Ok(())
}
```

## Error behavior

- SQL strings with embedded NUL bytes fail before crossing the FFI boundary.
- NULL display strings with embedded NUL bytes fail before crossing the FFI boundary.
- Invalid separators fail before crossing the FFI boundary.
- DuckDB execution/rendering errors return `Error::DuckDBFailure` with DuckDB's message when available.

## Current scope

The Rust Duckbox renderer covers DuckDB's duckbox-specific rendering controls. It does not implement full DuckDB shell meta-command behavior such as pagers, `.last`, or non-duckbox output modes like CSV/JSON/table.
