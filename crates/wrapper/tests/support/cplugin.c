#include "manja/plugin.h"

#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;
static const ManjaLanguageDescriptorV1 *g_descriptor = NULL;

static const void *c_get_grammar(void) {
    return &grammar_marker;
}

static int32_t c_language_descriptor(void *instance,
                                     const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language || !g_descriptor) {
        return MANJA_ERR_INVALID_STATE;
    }
    *out_language = g_descriptor;
    return MANJA_OK;
}

static int32_t c_create_session(void *instance,
                                const ManjaHostApiV1 *host,
                                const ManjaLanguageCatalogV1 *catalog,
                                uint64_t document,
                                uint64_t version,
                                ManjaSession *out_session) {
    (void)instance;
    (void)document;
    (void)version;
    if (!host || !host->host || !catalog || !catalog->primary || !out_session) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (!catalog->languages || catalog->language_count == 0u) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    if (catalog->languages[0] != catalog->primary ||
        catalog->primary->get_grammar == NULL) {
        return MANJA_ERR_INTERNAL;
    }
    if (catalog->primary->get_grammar() != &grammar_marker) {
        return MANJA_ERR_INTERNAL;
    }
    *out_session = 1u;
    return MANJA_OK;
}

static int32_t c_apply_edit(void *instance,
                            ManjaSession session,
                            uint64_t document,
                            const ManjaEditDeltaV1 *delta) {
    (void)instance;
    (void)session;
    (void)document;
    (void)delta;
    return MANJA_OK;
}

static int32_t c_highlight(void *instance,
                           ManjaSession session,
                           uint64_t document,
                           uint64_t version,
                           ManjaByteRange range,
                           const ManjaHighlightSinkV1 *sink) {
    (void)instance;
    (void)session;
    (void)document;
    (void)version;
    (void)range;
    (void)sink;
    return MANJA_OK;
}

static void c_destroy_session(void *instance, ManjaSession session) {
    (void)instance;
    (void)session;
}

static int32_t c_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->log || !host->register_syntax_service ||
        !host->document_length || !host->document_read ||
        !host->register_document_service || !host->register_language_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaString activation_message = MANJA_STR("c fixture activate");
    host->log(host->host, 1, activation_message);

    static ManjaLanguageDescriptorV1 language;
    memset(&language, 0, sizeof(language));
    language.struct_size = (uint32_t)sizeof(language);
    language.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    language.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    language.id = (ManjaString)MANJA_STR("c_fixture");
    language.display_name = (ManjaString)MANJA_STR("C Fixture");
    language.line_comment = (ManjaString)MANJA_STR("//");
    language.block_comment_start = (ManjaString)MANJA_STR("/*");
    language.block_comment_end = (ManjaString)MANJA_STR("*/");
    language.grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION;
    language.get_grammar = c_get_grammar;
    g_descriptor = &language;

    ManjaLanguageServiceV1 language_service;
    memset(&language_service, 0, sizeof(language_service));
    language_service.struct_size = (uint32_t)sizeof(language_service);
    language_service.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    language_service.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    language_service.instance = &grammar_marker;
    language_service.descriptor = c_language_descriptor;
    int32_t status = host->register_language_service(host->host, &language_service);
    if (status != MANJA_OK) {
        return status;
    }

    ManjaSyntaxServiceV1 service;
    memset(&service, 0, sizeof(service));
    service.struct_size = (uint32_t)sizeof(service);
    service.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    service.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    service.instance = &grammar_marker;
    service.create_session = c_create_session;
    service.apply_edit = c_apply_edit;
    service.highlight = c_highlight;
    service.destroy_session = c_destroy_session;
    status = host->register_syntax_service(host->host, &service);
    if (status != MANJA_OK) {
        return status;
    }
    return MANJA_OK;
}

static int32_t c_deactivate(void) {
    g_descriptor = NULL;
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 c_plugin_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("c_fixture"),
    .version = MANJA_STR("1.0.0"),
    .activate = c_activate,
    .deactivate = c_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &c_plugin_descriptor;
}
