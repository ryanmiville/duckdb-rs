use std::{ffi::CString, os::raw::c_char, ptr};

use crate::{Connection, Error, Result, ffi};

impl Connection {
    /// Execute `sql` and render the result with DuckDB's native Duckbox renderer.
    ///
    /// Requires the `duckbox` feature, which builds against bundled DuckDB sources.
    pub fn query_duckbox(&self, sql: &str) -> Result<String> {
        let sql = CString::new(sql)?;
        let mut out: *mut c_char = ptr::null_mut();
        let mut error: *mut c_char = ptr::null_mut();
        let rc = unsafe {
            let conn = self.db.borrow().con;
            ffi::duckdb_rs_duckbox_render(conn, sql.as_ptr(), &mut out, &mut error)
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
