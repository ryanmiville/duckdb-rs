#include "duckdb.h"
#include "duckdb.hpp"
#include "duckdb/common/box_renderer.hpp"

#include <cstring>
#include <exception>
#include <string>

namespace {

char *duckbox_dup(const std::string &input) {
	auto result = reinterpret_cast<char *>(duckdb_malloc(input.size() + 1));
	if (!result) {
		return nullptr;
	}
	std::memcpy(result, input.data(), input.size());
	result[input.size()] = '\0';
	return result;
}

duckdb_state set_error(char **error_out, const std::string &message) {
	if (error_out) {
		*error_out = duckbox_dup(message);
	}
	return DuckDBError;
}

} // namespace

extern "C" duckdb_state duckdb_rs_duckbox_render(duckdb_connection connection, const char *query, char **out,
                                                 char **error_out) {
	if (out) {
		*out = nullptr;
	}
	if (error_out) {
		*error_out = nullptr;
	}
	if (!connection) {
		return set_error(error_out, "duckdb_rs_duckbox_render requires a non-null connection");
	}
	if (!query) {
		return set_error(error_out, "duckdb_rs_duckbox_render requires a non-null query");
	}
	if (!out) {
		return set_error(error_out, "duckdb_rs_duckbox_render requires a non-null output pointer");
	}

	try {
		auto conn = reinterpret_cast<duckdb::Connection *>(connection);
		auto result = conn->Query(query);
		if (!result) {
			return set_error(error_out, "DuckDB returned no query result");
		}
		if (result->HasError()) {
			return set_error(error_out, result->GetError());
		}

		duckdb::BoxRendererConfig config;
		config.max_width = static_cast<duckdb::idx_t>(-1);
		config.max_rows = static_cast<duckdb::idx_t>(-1);
		config.limit = 0;
		config.large_number_rendering = duckdb::LargeNumberRendering::NONE;

		auto rendered = result->ToBox(*conn->context, config);
		*out = duckbox_dup(rendered);
		if (!*out) {
			return set_error(error_out, "failed to allocate Duckbox output");
		}
		return DuckDBSuccess;
	} catch (const std::exception &ex) {
		return set_error(error_out, ex.what());
	} catch (...) {
		return set_error(error_out, "unknown Duckbox rendering error");
	}
}
