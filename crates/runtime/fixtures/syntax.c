#include "manja/plugin.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

typedef struct SyntaxSession {
    const ManjaHostApiV1 *host;
    uint64_t document;
    uint64_t version;
    uint64_t length;
} SyntaxSession;

static int grammar_marker = 15;

static const void *syntax_get_grammar(void) {
    return &grammar_marker;
}

static int32_t syntax_create_session(void *instance,
                                     const ManjaHostApiV1 *host,
                                     ManjaString language_id,
                                     uint64_t document,
                                     uint64_t version,
                                     ManjaSyntaxSession *out_session);

static int32_t syntax_apply_edit(void *instance,
                                 ManjaSyntaxSession session,
                                 uint64_t document,
                                 const ManjaEditDeltaV1 *delta);

static int32_t syntax_highlight(void *instance,
                                ManjaSyntaxSession session,
                                uint64_t document,
                                uint64_t version,
                                ManjaByteRange range,
                                const ManjaHighlightSinkV1 *sink);

static void syntax_destroy_session(void *instance, ManjaSyntaxSession session);

static int32_t syntax_create_session(void *instance,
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
    if (language_id.len != 4u || memcmp(language_id.data, "fake", 4u) != 0) {
        return MANJA_ERR_NOT_FOUND;
    }
    if (!host->find_language) {
        return MANJA_ERR_INVALID_STATE;
    }
    const ManjaLanguageDescriptorV1 *found = NULL;
    int32_t status =
        host->find_language(host->host, (ManjaString)MANJA_STR("fake"), &found);
    if (status != MANJA_OK || found == NULL || found->get_grammar == NULL ||
        found->get_grammar != syntax_get_grammar ||
        found->get_grammar() != &grammar_marker) {
        return MANJA_ERR_INTERNAL;
    }
    uint64_t length = 0;
    status = host->document_length(host->host, document, version, &length);
    if (status != MANJA_OK) {
        return status;
    }
    SyntaxSession *session = (SyntaxSession *)calloc(1, sizeof(SyntaxSession));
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

static int32_t syntax_apply_edit(void *instance,
                                 ManjaSyntaxSession session_handle,
                                 uint64_t document,
                                 const ManjaEditDeltaV1 *delta) {
    (void)instance;
    if (session_handle == 0u || delta == NULL) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    SyntaxSession *session = (SyntaxSession *)(uintptr_t)session_handle;
    if (session->document != document) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (delta->old_end_byte < delta->start_byte ||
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

static int32_t syntax_highlight(void *instance,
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
    SyntaxSession *session = (SyntaxSession *)(uintptr_t)session_handle;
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
    ManjaHighlightSpanV1 span;
    span.start_byte = range.start;
    span.end_byte = range.start + 1u;
    span.highlight_id = 0;
    span.flags = 0;
    ManjaString names[1] = { MANJA_STR("keyword") };
    return sink->emit(sink->user_data, &span, 1, names, 1);
}

static void syntax_destroy_session(void *instance, ManjaSyntaxSession session_handle) {
    (void)instance;
    if (session_handle != 0u) {
        free((void *)(uintptr_t)session_handle);
    }
}

static ManjaSyntaxServiceV1 syntax_service(void) {
    ManjaSyntaxServiceV1 service;
    memset(&service, 0, sizeof(service));
    service.struct_size = (uint32_t)sizeof(service);
    service.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    service.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    service.instance = &grammar_marker;
    service.create_session = syntax_create_session;
    service.apply_edit = syntax_apply_edit;
    service.highlight = syntax_highlight;
    service.destroy_session = syntax_destroy_session;
    return service;
}

static int32_t syntax_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->register_language ||
        !host->register_syntax_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
#ifndef DUPLICATE_SERVICE
    if (!host->find_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaString extensions[1] = { MANJA_STR("fake") };
    ManjaLanguageDescriptorV1 language;
    memset(&language, 0, sizeof(language));
    language.struct_size = (uint32_t)sizeof(language);
    language.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    language.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    language.id = (ManjaString)MANJA_STR("fake");
    language.display_name = (ManjaString)MANJA_STR("Fake Syntax");
    language.extensions = extensions;
    language.extension_count = 1u;
    language.line_comment = (ManjaString)MANJA_STR("//");
    language.block_comment_start = (ManjaString)MANJA_STR("/*");
    language.block_comment_end = (ManjaString)MANJA_STR("*/");
    language.highlights_query = (ManjaString)MANJA_STR("(identifier) @variable");
    language.grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION;
    language.get_grammar = syntax_get_grammar;
    int32_t status = host->register_language(host->host, &language);
    if (status != MANJA_OK) {
        return status;
    }
    ManjaSyntaxServiceV1 service = syntax_service();
    return host->register_syntax_service(host->host, &service);
#else
    if (!host->log) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaSyntaxServiceV1 service = syntax_service();
    int32_t first = host->register_syntax_service(host->host, &service);
    if (first != MANJA_OK) {
        return first;
    }
    int32_t second = host->register_syntax_service(host->host, &service);
    char message[64];
    int written = snprintf(message,
                           sizeof(message),
                           "duplicate service status %d",
                           second);
    if (written < 0 || (size_t)written >= sizeof(message)) {
        return MANJA_ERR_INTERNAL;
    }
    host->log(host->host, 1, (ManjaString){ message, (size_t)written });
    return MANJA_OK;
#endif
}

static int32_t syntax_deactivate(void) {
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 syntax_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
#ifdef DUPLICATE_SERVICE
    .plugin_id = MANJA_STR("dup_service"),
#else
    .plugin_id = MANJA_STR("fake_syntax"),
#endif
    .version = MANJA_STR("1.0.0"),
    .activate = syntax_activate,
    .deactivate = syntax_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &syntax_descriptor;
}
