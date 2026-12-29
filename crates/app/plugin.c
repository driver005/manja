#include "manja/plugin.h"

#include <stdlib.h>
#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

typedef struct FixtureSession {
    const ManjaHostApiV1 *host;
    uint64_t document;
    uint64_t version;
    uint64_t length;
} FixtureSession;

static int grammar_marker = 15;
static const ManjaHostApiV1 *g_host = NULL;

static const void *fixture_get_grammar(void) {
    return &grammar_marker;
}

static const ManjaBracketPairV1 fixture_brackets[] = {
    { .open = MANJA_STR("("), .close = MANJA_STR(")") },
};

static const ManjaString fixture_rust_extensions[] = { MANJA_STR("rs") };
static const ManjaString fixture_rust_filenames[] = { MANJA_STR("RustFile") };
static const ManjaString fixture_json_extensions[] = { MANJA_STR("json") };
static const ManjaString fixture_json_filenames[] = {
    MANJA_STR("script.rs"),
    MANJA_STR("JsonFile"),
};

static const ManjaLanguageDescriptorV1 fixture_rust_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("rust"),
    .display_name = MANJA_STR("Rust"),
    .extensions = fixture_rust_extensions,
    .extension_count = 1u,
    .filenames = fixture_rust_filenames,
    .filename_count = 1u,
    .line_comment = MANJA_STR("//"),
    .block_comment_start = MANJA_STR("/*"),
    .block_comment_end = MANJA_STR("*/"),
    .brackets = fixture_brackets,
    .bracket_count = 1u,
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = fixture_get_grammar,
};

static const ManjaLanguageDescriptorV1 fixture_json_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("json"),
    .display_name = MANJA_STR("JSON"),
    .extensions = fixture_json_extensions,
    .extension_count = 1u,
    .filenames = fixture_json_filenames,
    .filename_count = 2u,
    .line_comment = MANJA_STR("//"),
    .block_comment_start = MANJA_STR("/*"),
    .block_comment_end = MANJA_STR("*/"),
    .brackets = fixture_brackets,
    .bracket_count = 1u,
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = fixture_get_grammar,
};

static int32_t fixture_rust_descriptor_fn(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = &fixture_rust_descriptor;
    return MANJA_OK;
}

static int32_t fixture_json_descriptor_fn(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = &fixture_json_descriptor;
    return MANJA_OK;
}

static const ManjaLanguageServiceV1 fixture_rust_service = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .instance = NULL,
    .descriptor = fixture_rust_descriptor_fn,
};

static const ManjaLanguageServiceV1 fixture_json_service = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .instance = NULL,
    .descriptor = fixture_json_descriptor_fn,
};

static int32_t fixture_create_session(void *instance,
                                      const ManjaHostApiV1 *host,
                                      const ManjaLanguageCatalogV1 *catalog,
                                      uint64_t document,
                                      uint64_t version,
                                      ManjaSession *out_session) {
    (void)instance;
    if (!host || !host->host || !host->document_length || !catalog || !out_session) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    const ManjaLanguageDescriptorV1 *primary = catalog->primary;
    if (!primary || primary->id.data == NULL || primary->id.len == 0u ||
        primary->struct_size != sizeof(ManjaLanguageDescriptorV1)) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (catalog->language_count == 0u || !catalog->languages) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    int contains_primary = 0;
    for (size_t index = 0; index < catalog->language_count; ++index) {
        const ManjaLanguageDescriptorV1 *language = catalog->languages[index];
        if (!language) {
            return MANJA_ERR_INVALID_ARGUMENT;
        }
        if (language == primary) {
            contains_primary = 1;
        }
    }
    if (!contains_primary) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    int matches_rust = primary->id.len == 4u &&
                       memcmp(primary->id.data, "rust", 4u) == 0;
    int matches_json = primary->id.len == 4u &&
                       memcmp(primary->id.data, "json", 4u) == 0;
    if (!matches_rust && !matches_json) {
        return MANJA_ERR_NOT_FOUND;
    }
    uint64_t length = 0;
    int32_t status = host->document_length(host->host, document, version, &length);
    if (status != MANJA_OK) {
        return status;
    }
    FixtureSession *session = (FixtureSession *)calloc(1, sizeof(FixtureSession));
    if (!session) {
        return MANJA_ERR_INTERNAL;
    }
    session->host = host;
    session->document = document;
    session->version = version;
    session->length = length;
    *out_session = (ManjaSession)(uintptr_t)session;
    return MANJA_OK;
}

static int32_t fixture_apply_edit(void *instance,
                                  ManjaSession session_handle,
                                  uint64_t document,
                                  const ManjaEditDeltaV1 *delta) {
    (void)instance;
    if (session_handle == 0u || delta == NULL) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    FixtureSession *session = (FixtureSession *)(uintptr_t)session_handle;
    if (session->document != document) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (delta->version <= session->version || delta->old_end_byte < delta->start_byte ||
        delta->new_end_byte < delta->start_byte) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    uint64_t removed = delta->old_end_byte - delta->start_byte;
    uint64_t added = delta->new_end_byte - delta->start_byte;
    if (removed > session->length) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    session->length = session->length - removed + added;
    session->version = delta->version;
    return MANJA_OK;
}

static int32_t fixture_highlight(void *instance,
                                 ManjaSession session_handle,
                                 uint64_t document,
                                 uint64_t version,
                                 ManjaByteRange range,
                                 const ManjaHighlightSinkV1 *sink) {
    (void)instance;
    if (session_handle == 0u || sink == NULL || sink->emit == NULL ||
        sink->struct_size != sizeof(ManjaHighlightSinkV1)) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    FixtureSession *session = (FixtureSession *)(uintptr_t)session_handle;
    if (session->document != document || session->version != version) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (range.start > range.end || range.end > session->length) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (!session->host || !session->host->host || !session->host->document_read) {
        return MANJA_ERR_INVALID_STATE;
    }
    uint64_t want = range.end - range.start;
    if (want > 32u) {
        want = 32u;
    }
    uint8_t buffer[32];
    size_t written = 0;
    int32_t status = session->host->document_read(session->host->host,
                                                  document,
                                                  version,
                                                  range.start,
                                                  buffer,
                                                  (size_t)want,
                                                  &written);
    if (status != MANJA_OK) {
        return status;
    }
    if (range.start == range.end) {
        return sink->emit(sink->user_data, NULL, 0, NULL, 0);
    }
    uint64_t span_end = range.start + 2u;
    if (span_end > range.end) {
        span_end = range.end;
    }
    ManjaHighlightSpanV1 span;
    span.start_byte = range.start;
    span.end_byte = span_end;
    span.highlight_id = 0u;
    span.flags = 0u;
    ManjaString names[1] = { MANJA_STR("keyword") };
    return sink->emit(sink->user_data, &span, 1, names, 1);
}

static void fixture_destroy_session(void *instance, ManjaSession session_handle) {
    (void)instance;
    if (session_handle != 0u) {
        free((void *)(uintptr_t)session_handle);
    }
}

static int32_t fixture_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->register_language_service ||
        !host->register_syntax_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    g_host = host;
    int32_t status =
        host->register_language_service(host->host, &fixture_rust_service);
    if (status != MANJA_OK) {
        return status;
    }
    status = host->register_language_service(host->host, &fixture_json_service);
    if (status != MANJA_OK) {
        return status;
    }

    ManjaSyntaxServiceV1 service;
    memset(&service, 0, sizeof(service));
    service.struct_size = (uint32_t)sizeof(service);
    service.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    service.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    service.instance = &grammar_marker;
    service.create_session = fixture_create_session;
    service.apply_edit = fixture_apply_edit;
    service.highlight = fixture_highlight;
    service.destroy_session = fixture_destroy_session;
    return host->register_syntax_service(host->host, &service);
}

static int32_t fixture_deactivate(void) {
    (void)g_host;
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 fixture_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("syntax.fixture"),
    .version = MANJA_STR("0.1.0"),
    .activate = fixture_activate,
    .deactivate = fixture_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &fixture_descriptor;
}
