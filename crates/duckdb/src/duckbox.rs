use std::{
    ffi::{CStr, CString},
    os::raw::c_char,
    ptr,
};

use crate::{Connection, Error, Params, Result, Statement, ffi};

/// Width budget for Duckbox rendering.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DuckboxMaximumWidth {
    /// Let DuckDB choose terminal/fallback width.
    #[default]
    Auto,
    /// Use this many display cells.
    Cells(u64),
    /// Do not cap rendered width.
    Unlimited,
}

impl DuckboxMaximumWidth {
    fn to_ffi(self) -> (u32, u64) {
        match self {
            Self::Auto => (ffi::DUCKDB_RS_DUCKBOX_LIMIT_AUTO, 0),
            Self::Cells(width) => (ffi::DUCKDB_RS_DUCKBOX_LIMIT_VALUE, width),
            Self::Unlimited => (ffi::DUCKDB_RS_DUCKBOX_LIMIT_UNLIMITED, 0),
        }
    }
}

/// Row/analyze-row budget for Duckbox rendering.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DuckboxRowLimit {
    /// Let DuckDB/shell-equivalent logic choose.
    Auto,
    /// Use this many rows.
    Rows(u64),
    /// Do not cap rows.
    Unlimited,
}

impl DuckboxRowLimit {
    fn to_ffi(self) -> (u32, u64) {
        match self {
            Self::Auto => (ffi::DUCKDB_RS_DUCKBOX_LIMIT_AUTO, 0),
            Self::Rows(rows) => (ffi::DUCKDB_RS_DUCKBOX_LIMIT_VALUE, rows),
            Self::Unlimited => (ffi::DUCKDB_RS_DUCKBOX_LIMIT_UNLIMITED, 0),
        }
    }
}

/// How Duckbox should orient result rendering.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DuckboxRenderMode {
    /// Render normal row-wise tables.
    #[default]
    Rows,
    /// Render each row as a column-wise record.
    Columns,
}

impl DuckboxRenderMode {
    fn to_ffi(self) -> u32 {
        match self {
            Self::Rows => ffi::DUCKDB_RS_DUCKBOX_RENDER_MODE_ROWS,
            Self::Columns => ffi::DUCKDB_RS_DUCKBOX_RENDER_MODE_COLUMNS,
        }
    }
}

/// A single-byte separator used by Duckbox numeric formatting.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DuckboxSeparator {
    /// Disable this separator.
    #[default]
    None,
    /// Use ASCII space.
    Space,
    /// Use a non-NUL byte.
    Byte(u8),
}

impl DuckboxSeparator {
    fn byte(self) -> Result<u8> {
        match self {
            Self::None => Ok(0),
            Self::Space => Ok(b' '),
            Self::Byte(0) => Err(duckbox_invalid_option("Duckbox separator cannot be NUL")),
            Self::Byte(byte) => Ok(byte),
        }
    }
}

impl TryFrom<&str> for DuckboxSeparator {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        match value {
            "none" => Ok(Self::None),
            "space" => Ok(Self::Space),
            _ if value.len() == 1 => {
                let byte = value.as_bytes()[0];
                if byte == 0 {
                    Err(duckbox_invalid_option("Duckbox separator cannot be NUL"))
                } else {
                    Ok(Self::Byte(byte))
                }
            }
            _ => Err(duckbox_invalid_option(
                "Duckbox separator must be 'none', 'space', or exactly one byte",
            )),
        }
    }
}

/// How Duckbox should render large numbers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DuckboxLargeNumberRendering {
    /// Match DuckDB shell default. In this library context, there is no stdout TTY, so this resolves to [`None`].
    #[default]
    Auto,
    /// Render numbers as returned by DuckDB.
    None,
    /// Add readable large-number hints in footer rows when DuckDB can do so.
    Footer,
    /// Replace large numbers with readable forms in the rendered table.
    All,
}

impl DuckboxLargeNumberRendering {
    fn to_ffi(self) -> u32 {
        match self {
            Self::Auto => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_AUTO,
            Self::None => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_NONE,
            Self::Footer => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_FOOTER,
            Self::All => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_ALL,
        }
    }
}

/// Whether Duckbox output should include ANSI color escapes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DuckboxColorMode {
    /// Render plain text without ANSI escapes.
    #[default]
    Never,
    /// Always render ANSI escapes matching DuckDB CLI default result highlighting.
    Always,
}

impl DuckboxColorMode {
    fn to_ffi(self) -> u32 {
        match self {
            Self::Never => ffi::DUCKDB_RS_DUCKBOX_COLOR_NEVER,
            Self::Always => ffi::DUCKDB_RS_DUCKBOX_COLOR_ALWAYS,
        }
    }
}

/// Options for DuckDB's native Duckbox renderer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DuckboxOptions {
    maximum_width: DuckboxMaximumWidth,
    maximum_rows: DuckboxRowLimit,
    maximum_analyze_rows: DuckboxRowLimit,
    null_display: Option<CString>,
    render_mode: DuckboxRenderMode,
    decimal_separator: DuckboxSeparator,
    thousand_separator: DuckboxSeparator,
    large_number_rendering: DuckboxLargeNumberRendering,
    color_mode: DuckboxColorMode,
}

impl Default for DuckboxOptions {
    fn default() -> Self {
        Self {
            maximum_width: DuckboxMaximumWidth::Auto,
            maximum_rows: DuckboxRowLimit::Rows(40),
            maximum_analyze_rows: DuckboxRowLimit::Auto,
            null_display: None,
            render_mode: DuckboxRenderMode::Rows,
            decimal_separator: DuckboxSeparator::None,
            thousand_separator: DuckboxSeparator::None,
            large_number_rendering: DuckboxLargeNumberRendering::Auto,
            color_mode: DuckboxColorMode::Never,
        }
    }
}

impl DuckboxOptions {
    /// Set the maximum rendered width in display cells.
    pub fn with_maximum_width(mut self, width: u64) -> Self {
        self.maximum_width = DuckboxMaximumWidth::Cells(width);
        self
    }

    /// Set typed maximum rendered width.
    pub fn with_maximum_width_limit(mut self, width: DuckboxMaximumWidth) -> Self {
        self.maximum_width = width;
        self
    }

    /// Set the maximum rendered rows before DuckDB summarizes hidden rows.
    pub fn with_maximum_rows(mut self, rows: u64) -> Self {
        self.maximum_rows = DuckboxRowLimit::Rows(rows);
        self
    }

    /// Set typed maximum rendered rows.
    pub fn with_maximum_row_limit(mut self, rows: DuckboxRowLimit) -> Self {
        self.maximum_rows = rows;
        self
    }

    /// Set maximum rows analyzed to size columns. [`DuckboxRowLimit::Auto`] mirrors shell auto behavior for non-console output.
    pub fn with_maximum_analyze_rows(mut self, rows: DuckboxRowLimit) -> Self {
        self.maximum_analyze_rows = rows;
        self
    }

    /// Set the string Duckbox uses for SQL NULL values.
    ///
    /// Embedded NUL bytes are rejected before crossing the FFI boundary.
    pub fn with_null_display<T: Into<Vec<u8>>>(mut self, display: T) -> Result<Self> {
        self.null_display = Some(CString::new(display)?);
        Ok(self)
    }

    /// Set row-wise vs column-wise render mode.
    pub fn with_render_mode(mut self, mode: DuckboxRenderMode) -> Self {
        self.render_mode = mode;
        self
    }

    /// Set decimal separator.
    pub fn with_decimal_separator(mut self, separator: DuckboxSeparator) -> Result<Self> {
        separator.byte()?;
        self.decimal_separator = separator;
        Ok(self)
    }

    /// Set thousand separator.
    pub fn with_thousand_separator(mut self, separator: DuckboxSeparator) -> Result<Self> {
        separator.byte()?;
        self.thousand_separator = separator;
        Ok(self)
    }

    /// Set large-number rendering mode.
    pub fn with_large_number_rendering(mut self, mode: DuckboxLargeNumberRendering) -> Self {
        self.large_number_rendering = mode;
        self
    }

    /// Set ANSI color rendering mode.
    pub fn with_color_mode(mut self, mode: DuckboxColorMode) -> Self {
        self.color_mode = mode;
        self
    }

    fn to_ffi(&self) -> Result<ffi::duckdb_rs_duckbox_options> {
        let (max_width_kind, max_width) = self.maximum_width.to_ffi();
        let (max_rows_kind, max_rows) = self.maximum_rows.to_ffi();
        let (max_analyze_rows_kind, max_analyze_rows) = self.maximum_analyze_rows.to_ffi();
        Ok(ffi::duckdb_rs_duckbox_options {
            max_width_kind,
            max_width,
            max_rows_kind,
            max_rows,
            max_analyze_rows_kind,
            max_analyze_rows,
            null_value: self
                .null_display
                .as_ref()
                .map_or(ptr::null(), |display| display.as_ptr()),
            render_mode: self.render_mode.to_ffi(),
            decimal_separator: self.decimal_separator.byte()?,
            thousand_separator: self.thousand_separator.byte()?,
            large_number_rendering: self.large_number_rendering.to_ffi(),
            color_mode: self.color_mode.to_ffi(),
        })
    }
}

fn duckbox_invalid_option(message: &'static str) -> Error {
    Error::DuckDBFailure(ffi::Error::new(ffi::DuckDBError), Some(message.to_owned()))
}

impl Connection {
    /// Execute `sql` and render the result with DuckDB's native Duckbox renderer.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox<P: Params>(&self, sql: &str, params: P) -> Result<String> {
        self.query_duckbox_with_options(sql, params, &DuckboxOptions::default())
    }

    /// Execute `sql` and render the result with DuckDB's native Duckbox renderer and options.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox_with_options<P: Params>(
        &self,
        sql: &str,
        params: P,
        options: &DuckboxOptions,
    ) -> Result<String> {
        self.prepare(sql)?.query_duckbox_with_options(params, options)
    }
}

impl Statement<'_> {
    /// Execute this prepared statement and render the result with DuckDB's native Duckbox renderer.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox<P: Params>(&mut self, params: P) -> Result<String> {
        self.query_duckbox_with_options(params, &DuckboxOptions::default())
    }

    /// Execute this prepared statement and render the result with DuckDB's native Duckbox renderer and options.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox_with_options<P: Params>(&mut self, params: P, options: &DuckboxOptions) -> Result<String> {
        self.stmt.reset_result();
        params.__bind_in(self)?;

        let mut result: ffi::duckdb_result = unsafe { std::mem::zeroed() };
        let rc = unsafe { ffi::duckdb_execute_prepared(self.stmt.ptr(), &mut result) };
        if rc != ffi::DuckDBSuccess {
            let message = duckdb_result_error_message(&mut result);
            unsafe { ffi::duckdb_destroy_result(&mut result) };
            return Err(Error::DuckDBFailure(ffi::Error::new(rc), message));
        }

        let rendered = render_result(self.conn, &mut result, options);
        unsafe { ffi::duckdb_destroy_result(&mut result) };
        rendered
    }
}

fn render_result(conn: &Connection, result: *mut ffi::duckdb_result, options: &DuckboxOptions) -> Result<String> {
    let options = options.to_ffi()?;
    let mut out: *mut c_char = ptr::null_mut();
    let mut error: *mut c_char = ptr::null_mut();
    let rc = unsafe {
        let conn = conn.db.borrow().con;
        ffi::duckdb_rs_duckbox_render_result(conn, result, &options, &mut out, &mut error)
    };

    duckbox_output_from_ffi(rc, out, error)
}

fn duckbox_output_from_ffi(rc: ffi::duckdb_state, out: *mut c_char, error: *mut c_char) -> Result<String> {
    let output =
        unsafe { ffi::DuckDbString::from_nullable_ptr(out) }.map(|output| output.to_string_lossy().into_owned());
    let message =
        unsafe { ffi::DuckDbString::from_nullable_ptr(error) }.map(|error| error.to_string_lossy().into_owned());
    if rc != ffi::DuckDBSuccess {
        return Err(Error::DuckDBFailure(ffi::Error::new(rc), message));
    }

    output.ok_or_else(|| {
        Error::DuckDBFailure(
            ffi::Error::new(ffi::DuckDBError),
            Some("Duckbox renderer returned success without output".to_owned()),
        )
    })
}

fn duckdb_result_error_message(result: *mut ffi::duckdb_result) -> Option<String> {
    let c_err = unsafe { ffi::duckdb_result_error(result) };
    if c_err.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(c_err) }.to_string_lossy().into_owned())
    }
}
