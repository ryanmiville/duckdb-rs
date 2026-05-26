use std::{ffi::CString, os::raw::c_char, ptr};

use crate::{Connection, Error, Result, ffi};

/// How Duckbox should render large numbers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DuckboxLargeNumberRendering {
    /// Render numbers as returned by DuckDB.
    None,
    /// Add readable large-number hints in footer rows when DuckDB can do so.
    Footer,
    /// Replace large numbers with readable forms in the rendered table.
    All,
}

impl Default for DuckboxLargeNumberRendering {
    fn default() -> Self {
        Self::None
    }
}

impl DuckboxLargeNumberRendering {
    fn to_ffi(self) -> u32 {
        match self {
            Self::None => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_NONE,
            Self::Footer => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_FOOTER,
            Self::All => ffi::DUCKDB_RS_DUCKBOX_LARGE_NUMBER_ALL,
        }
    }
}

/// Options for DuckDB's native Duckbox renderer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DuckboxOptions {
    maximum_width: Option<u64>,
    maximum_rows: Option<u64>,
    null_display: Option<CString>,
    large_number_rendering: DuckboxLargeNumberRendering,
}

impl DuckboxOptions {
    /// Set the maximum rendered width in display cells.
    pub fn with_maximum_width(mut self, width: u64) -> Self {
        self.maximum_width = Some(width);
        self
    }

    /// Set the maximum rendered rows before DuckDB summarizes hidden rows.
    pub fn with_maximum_rows(mut self, rows: u64) -> Self {
        self.maximum_rows = Some(rows);
        self
    }

    /// Set the string Duckbox uses for SQL NULL values.
    ///
    /// Embedded NUL bytes are rejected before crossing the FFI boundary.
    pub fn with_null_display<T: Into<Vec<u8>>>(mut self, display: T) -> Result<Self> {
        self.null_display = Some(CString::new(display)?);
        Ok(self)
    }

    /// Set large-number rendering mode.
    pub fn with_large_number_rendering(mut self, mode: DuckboxLargeNumberRendering) -> Self {
        self.large_number_rendering = mode;
        self
    }

    fn to_ffi(&self) -> ffi::duckdb_rs_duckbox_options {
        ffi::duckdb_rs_duckbox_options {
            has_max_width: u8::from(self.maximum_width.is_some()),
            max_width: self.maximum_width.unwrap_or(0),
            has_max_rows: u8::from(self.maximum_rows.is_some()),
            max_rows: self.maximum_rows.unwrap_or(0),
            null_value: self
                .null_display
                .as_ref()
                .map_or(ptr::null(), |display| display.as_ptr()),
            large_number_rendering: self.large_number_rendering.to_ffi(),
        }
    }
}

impl Connection {
    /// Execute `sql` and render the result with DuckDB's native Duckbox renderer.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox(&self, sql: &str) -> Result<String> {
        self.query_duckbox_with_options(sql, &DuckboxOptions::default())
    }

    /// Execute `sql` and render the result with DuckDB's native Duckbox renderer and options.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox_with_options(&self, sql: &str, options: &DuckboxOptions) -> Result<String> {
        let sql = CString::new(sql)?;
        let options = options.to_ffi();
        let mut out: *mut c_char = ptr::null_mut();
        let mut error: *mut c_char = ptr::null_mut();
        let rc = unsafe {
            let conn = self.db.borrow().con;
            ffi::duckdb_rs_duckbox_render(conn, sql.as_ptr(), &options, &mut out, &mut error)
        };

        let message =
            unsafe { ffi::DuckDbString::from_nullable_ptr(error) }.map(|error| error.to_string_lossy().into_owned());
        if rc != ffi::DuckDBSuccess {
            return Err(Error::DuckDBFailure(ffi::Error::new(rc), message));
        }

        let out = unsafe { ffi::DuckDbString::from_nullable_ptr(out) }.ok_or_else(|| {
            Error::DuckDBFailure(
                ffi::Error::new(ffi::DuckDBError),
                Some("Duckbox renderer returned success without output".to_owned()),
            )
        })?;
        Ok(out.to_string_lossy().into_owned())
    }
}
