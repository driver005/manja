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

static ManjaString fixture_string(const char *data) {
    ManjaString value;
    value.data = data;
    value.len = strlen(data);
    return value;
}

static const void *fixture_get_grammar(void) {
    return &grammar_marker;
}

static int32_t register_language(const ManjaHostApiV1 *host,
                                 const char *id,
                                 const char *display_name,
                                 const char *extension) {
    ManjaString extensions[] = { fixture_string(extension) };
    ManjaBracketPairV1 brackets[] = {
        { .open = (ManjaString)MANJA_STR("("), .close = (ManjaString)MANJA_STR(")") },
    };

    ManjaLanguageDescriptorV1 language;
    memset(&language, 0, sizeof(language));
    language.struct_size = (uint32_t)sizeof(language);
    language.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    language.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    language.id = fixture_string(id);
    language.display_name = fixture_string(display_name);
    language.extensions = extensions;
    language.extension_count = 1u;
    language.line_comment = (ManjaString)MANJA_STR("//");
    language.block_comment_start = (ManjaString)MANJA_STR("/*");
    language.block_comment_end = (ManjaString)MANJA_STR("*/");
    language.brackets = brackets;
    language.bracket_count = 1u;
    language.highlights_query = (ManjaString)MANJA_STR("(identifier) @variable");
    language.injections_query = (ManjaString)MANJA_STR("");
    language.locals_query = (ManjaString)MANJA_STR("");
    language.tags_query = (ManjaString)MANJA_STR("");
    language.grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION;
    language.get_grammar = fixture_get_grammar;
    return host->register_language(host->host, &language);
}

static int32_t fixture_create_session(void *instance,
                                      const ManjaHostApiV1 *host,
                                      ManjaString language_id,
                                      uint64_t document,
                                      uint64_t version,
                                      ManjaSyntaxSession *out_session) {
    (void)instance;
    if (!host || !host->host || !host->document_length || !out_session ||
        language_id.data == NULL) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    int matches_rust = language_id.len == 4u &&
                       memcmp(language_id.data, "rust", 4u) == 0;
    int matches_json = language_id.len == 4u &&
                       memcmp(language_id.data, "json", 4u) == 0;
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
    *out_session = (ManjaSyntaxSession)(uintptr_t)session;
    return MANJA_OK;
}

static int32_t fixture_apply_edit(void *instance,
                                  ManjaSyntaxSession session_handle,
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
                                 ManjaSyntaxSession session_handle,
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

static void fixture_destroy_session(void *instance, ManjaSyntaxSession session_handle) {
    (void)instance;
    if (session_handle != 0u) {
        free((void *)(uintptr_t)session_handle);
    }
}

static int32_t fixture_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->register_language ||
        !host->register_syntax_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    g_host = host;
    int32_t status = register_language(host, "rust", "Rust", "rs");
    if (status != MANJA_OK) {
        return status;
    }
    status = register_language(host, "json", "JSON", "json");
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
