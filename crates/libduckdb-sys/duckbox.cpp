#include "duckdb.h"
#include "duckdb.hpp"
#include "duckdb/common/box_renderer.hpp"
#include "duckdb/main/capi/capi_internal.hpp"
#include "duckdb/main/materialized_query_result.hpp"

#include <cstdint>
#include <cstring>
#include <exception>
#include <limits>
#include <string>

namespace {

constexpr uint32_t DUCKDB_RS_DUCKBOX_LIMIT_AUTO = 0;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LIMIT_VALUE = 1;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LIMIT_UNLIMITED = 2;
constexpr uint32_t DUCKDB_RS_DUCKBOX_RENDER_MODE_ROWS = 0;
constexpr uint32_t DUCKDB_RS_DUCKBOX_RENDER_MODE_COLUMNS = 1;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_AUTO = 0;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_NONE = 1;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_FOOTER = 2;
constexpr uint32_t DUCKDB_RS_DUCKBOX_LARGE_NUMBER_ALL = 3;
constexpr uint32_t DUCKDB_RS_DUCKBOX_COLOR_NEVER = 0;
constexpr uint32_t DUCKDB_RS_DUCKBOX_COLOR_ALWAYS = 1;

struct duckdb_rs_duckbox_options {
	uint32_t max_width_kind;
	uint64_t max_width;
	uint32_t max_rows_kind;
	uint64_t max_rows;
	uint32_t max_analyze_rows_kind;
	uint64_t max_analyze_rows;
	const char *null_value;
	uint32_t render_mode;
	uint8_t decimal_separator;
	uint8_t thousand_separator;
	uint32_t large_number_rendering;
	uint32_t color_mode;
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

duckdb_state apply_limit(uint32_t kind, uint64_t value, duckdb::idx_t &output, const char *name, char **error_out) {
	switch (kind) {
	case DUCKDB_RS_DUCKBOX_LIMIT_AUTO:
		return DuckDBSuccess;
	case DUCKDB_RS_DUCKBOX_LIMIT_VALUE:
		if (!checked_idx_t(value, output)) {
			return set_error(error_out, std::string("Duckbox ") + name + " is too large");
		}
		return DuckDBSuccess;
	case DUCKDB_RS_DUCKBOX_LIMIT_UNLIMITED:
		output = std::numeric_limits<duckdb::idx_t>::max();
		return DuckDBSuccess;
	default:
		return set_error(error_out, std::string("invalid Duckbox ") + name + " mode");
	}
}

class AnsiDuckBoxRenderer : public duckdb::BaseResultRenderer {
public:
	void RenderLayout(const duckdb::string &text) override {
		RenderGray(text);
	}
	void RenderColumnName(const duckdb::string &text) override {
		result += text;
	}
	void RenderType(const duckdb::string &text) override {
		RenderGray(text);
	}
	void RenderValue(const duckdb::string &text, const duckdb::LogicalType &type) override {
		result += text;
	}
	void RenderNull(const duckdb::string &text, const duckdb::LogicalType &type) override {
		RenderGray(text);
	}
	void RenderStringLiteral(const duckdb::string &text, const duckdb::LogicalType &type) override {
		result += "\033[33m";
		result += text;
		result += "\033[00m";
	}
	void RenderFooter(const duckdb::string &text) override {
		RenderGray(text);
	}

	const duckdb::string &str() const {
		return result;
	}

private:
	void RenderGray(const duckdb::string &text) {
		result += "\033[90m";
		result += text;
		result += "\033[00m";
	}

	duckdb::string result;
};

duckdb_state apply_options(const duckdb_rs_duckbox_options *options, duckdb::BoxRendererConfig &config,
                           char **error_out) {
	// Match DuckDB CLI behavior: 0 means terminal width, or 120 when stdout is not a terminal.
	config.max_width = 0;
	// DuckDB shell duckbox default.
	config.max_rows = 40;
	// Keep DuckDB's default row budget so oversized cells truncate like native Duckbox.
	config.limit = 0;
	// Shell DEFAULT resolves to NONE when rendering to non-console/library output.
	config.large_number_rendering = duckdb::LargeNumberRendering::NONE;

	if (!options) {
		return DuckDBSuccess;
	}
	auto option_state = apply_limit(options->max_width_kind, options->max_width, config.max_width, "maximum width", error_out);
	if (option_state != DuckDBSuccess) {
		return option_state;
	}
	option_state = apply_limit(options->max_rows_kind, options->max_rows, config.max_rows, "maximum rows", error_out);
	if (option_state != DuckDBSuccess) {
		return option_state;
	}
	option_state = apply_limit(options->max_analyze_rows_kind, options->max_analyze_rows, config.max_analyze_rows,
	                           "maximum analyze rows", error_out);
	if (option_state != DuckDBSuccess) {
		return option_state;
	}
	if (options->null_value) {
		config.null_value = options->null_value;
	}
	switch (options->render_mode) {
	case DUCKDB_RS_DUCKBOX_RENDER_MODE_ROWS:
		config.render_mode = duckdb::RenderMode::ROWS;
		break;
	case DUCKDB_RS_DUCKBOX_RENDER_MODE_COLUMNS:
		config.render_mode = duckdb::RenderMode::COLUMNS;
		break;
	default:
		return set_error(error_out, "invalid Duckbox render mode");
	}
	config.decimal_separator = static_cast<char>(options->decimal_separator);
	config.thousand_separator = static_cast<char>(options->thousand_separator);
	switch (options->large_number_rendering) {
	case DUCKDB_RS_DUCKBOX_LARGE_NUMBER_AUTO:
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
	switch (options->color_mode) {
	case DUCKDB_RS_DUCKBOX_COLOR_NEVER:
	case DUCKDB_RS_DUCKBOX_COLOR_ALWAYS:
		break;
	default:
		return set_error(error_out, "invalid Duckbox color mode");
	}
	return DuckDBSuccess;
}

duckdb_state render_query_result(duckdb::Connection &conn, duckdb::QueryResult &result,
                                 const duckdb_rs_duckbox_options *options, char **out, char **error_out) {
	if (result.HasError()) {
		return set_error(error_out, result.GetError());
	}

	duckdb::BoxRendererConfig config;
	auto option_state = apply_options(options, config, error_out);
	if (option_state != DuckDBSuccess) {
		return option_state;
	}

	duckdb::string rendered;
	if (options && options->color_mode == DUCKDB_RS_DUCKBOX_COLOR_ALWAYS) {
		if (result.type != duckdb::QueryResultType::MATERIALIZED_RESULT) {
			return set_error(error_out, "Duckbox ANSI rendering requires a materialized result");
		}
		auto &materialized = result.Cast<duckdb::MaterializedQueryResult>();
		duckdb::BoxRenderer renderer(config);
		AnsiDuckBoxRenderer ansi;
		renderer.Render(*conn.context, result.names, materialized.Collection(), ansi);
		rendered = ansi.str();
	} else {
		rendered = result.ToBox(*conn.context, config);
	}
	*out = duckbox_dup(rendered);
	if (!*out) {
		return set_error(error_out, "failed to allocate Duckbox output");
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
		return render_query_result(*conn, *result, options, out, error_out);
	} catch (const std::exception &ex) {
		return set_error(error_out, ex.what());
	} catch (...) {
		return set_error(error_out, "unknown Duckbox rendering error");
	}
}

extern "C" duckdb_state duckdb_rs_duckbox_render_result(duckdb_connection connection, duckdb_result *result,
                                                        const duckdb_rs_duckbox_options *options, char **out,
                                                        char **error_out) {
	if (out) {
		*out = nullptr;
	}
	if (error_out) {
		*error_out = nullptr;
	}
	if (!connection) {
		return set_error(error_out, "duckdb_rs_duckbox_render_result requires a non-null connection");
	}
	if (!result) {
		return set_error(error_out, "duckdb_rs_duckbox_render_result requires a non-null result");
	}
	if (!out) {
		return set_error(error_out, "duckdb_rs_duckbox_render_result requires a non-null output pointer");
	}
	if (!result->internal_data) {
		return set_error(error_out, "duckdb_rs_duckbox_render_result requires an initialized result");
	}

	try {
		auto conn = reinterpret_cast<duckdb::Connection *>(connection);
		auto &result_data = *(reinterpret_cast<duckdb::DuckDBResultData *>(result->internal_data));
		return render_query_result(*conn, *result_data.result, options, out, error_out);
	} catch (const std::exception &ex) {
		return set_error(error_out, ex.what());
	} catch (...) {
		return set_error(error_out, "unknown Duckbox rendering error");
	}
}
