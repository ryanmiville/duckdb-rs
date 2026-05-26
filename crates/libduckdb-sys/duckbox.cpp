#include "duckdb.h"
#include "duckdb.hpp"
#include "duckdb/common/box_renderer.hpp"

#include <cstdint>
#include <cstring>
#include <exception>
#include <limits>
#include <string>

namespace {

constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_NONE = 0;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_FOOTER = 1;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_ALL = 2;

struct duckdb_rs_duckbox_options {
	uint8_t has_max_width;
	uint64_t max_width;
	uint8_t has_max_rows;
	uint64_t max_rows;
	const char *null_value;
	uint32_t large_number_rendering;
};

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

bool checked_idx_t(uint64_t input, duckdb::idx_t &output) {
	if (input > std::numeric_limits<duckdb::idx_t>::max()) {
		return false;
	}
	output = static_cast<duckdb::idx_t>(input);
	return true;
}

duckdb_state apply_options(const duckdb_rs_duckbox_options *options, duckdb::BoxRendererConfig &config,
                           char **error_out) {
	config.max_width = static_cast<duckdb::idx_t>(-1);
	// Keep DuckDB's default row budget so oversized cells truncate like native Duckbox.
	config.limit = 0;
	config.large_number_rendering = duckdb::LargeNumberRendering::NONE;

	if (!options) {
		return DuckDBSuccess;
	}
	if (options->has_max_width != 0 && !checked_idx_t(options->max_width, config.max_width)) {
		return set_error(error_out, "Duckbox maximum width is too large");
	}
	if (options->has_max_rows != 0 && !checked_idx_t(options->max_rows, config.max_rows)) {
		return set_error(error_out, "Duckbox maximum rows is too large");
	}
	if (options->null_value) {
		config.null_value = options->null_value;
	}
	switch (options->large_number_rendering) {
	case DUCKDB_RS_DUCKBOX_LARGE_NUMBER_NONE:
		config.large_number_rendering = duckdb::LargeNumberRendering::NONE;
		break;
	case DUCKDB_RS_DUCKBOX_LARGE_NUMBER_FOOTER:
		config.large_number_rendering = duckdb::LargeNumberRendering::FOOTER;
		break;
	case DUCKDB_RS_DUCKBOX_LARGE_NUMBER_ALL:
		config.large_number_rendering = duckdb::LargeNumberRendering::ALL;
		break;
	default:
		return set_error(error_out, "invalid Duckbox large-number rendering mode");
	}
	return DuckDBSuccess;
}

} // namespace

extern "C" duckdb_state duckdb_rs_duckbox_render(duckdb_connection connection, const char *query,
                                                 const duckdb_rs_duckbox_options *options, char **out,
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
		auto option_state = apply_options(options, config, error_out);
		if (option_state != DuckDBSuccess) {
			return option_state;
		}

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
