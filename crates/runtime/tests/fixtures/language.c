#include "manja/plugin.h"

#include <stddef.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;

static const void *language_get_grammar(void) {
    return &grammar_marker;
}

static ManjaString alpha_extensions[] = { MANJA_STR("alp"), MANJA_STR("alpha") };
static ManjaString alpha_filenames[] = { MANJA_STR("AlphaFile") };
static ManjaBracketPairV1 alpha_brackets[] = {
    { MANJA_STR("<!--"), MANJA_STR("-->") },
};
static ManjaString beta_extensions[] = { MANJA_STR("bet") };

static ManjaLanguageDescriptorV1 alpha_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("alpha"),
    .display_name = MANJA_STR("Alpha Language"),
    .extensions = alpha_extensions,
    .extension_count = 2u,
    .filenames = alpha_filenames,
    .filename_count = 1u,
    .line_comment = MANJA_STR("#"),
    .block_comment_start = MANJA_STR("<!--"),
    .block_comment_end = MANJA_STR("-->"),
    .brackets = alpha_brackets,
    .bracket_count = 1u,
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = 14u,
    .get_grammar = language_get_grammar,
};

static ManjaLanguageDescriptorV1 beta_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("beta"),
    .display_name = MANJA_STR("Beta Language"),
    .extensions = beta_extensions,
    .extension_count = 1u,
    .line_comment = MANJA_STR("//"),
    .block_comment_start = MANJA_STR("/*"),
    .block_comment_end = MANJA_STR("*/"),
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = language_get_grammar,
};

static int32_t language_descriptor(void *instance,
                                   const ManjaLanguageDescriptorV1 **out_language) {
    if (!instance || !out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = (const ManjaLanguageDescriptorV1 *)instance;
    return MANJA_OK;
}

static int32_t language_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->log || !host->register_language_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaLanguageServiceV1 alpha_service = {
        .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),
        .abi_major = MANJA_PLUGIN_ABI_MAJOR,
        .abi_minor = MANJA_PLUGIN_ABI_MINOR,
        .instance = &alpha_descriptor,
        .descriptor = language_descriptor,
    };
    int32_t status = host->register_language_service(host->host, &alpha_service);
    if (status != MANJA_OK) {
        return status;
    }
    ManjaLanguageServiceV1 beta_service = {
        .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),
        .abi_major = MANJA_PLUGIN_ABI_MAJOR,
        .abi_minor = MANJA_PLUGIN_ABI_MINOR,
        .instance = &beta_descriptor,
        .descriptor = language_descriptor,
    };
    status = host->register_language_service(host->host, &beta_service);
    if (status != MANJA_OK) {
        return status;
    }
    host->log(host->host, 2, (ManjaString)MANJA_STR("language plugin active"));
    return MANJA_OK;
}

static int32_t language_deactivate(void) {
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 language_descriptor_v1 = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("lang_plugin"),
    .version = MANJA_STR("1.0.0"),
    .activate = language_activate,
    .deactivate = language_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &language_descriptor_v1;
}
