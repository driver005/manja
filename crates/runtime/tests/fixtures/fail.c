#include "manja/plugin.h"

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;

static const void *fail_get_grammar(void) {
    return &grammar_marker;
}

static ManjaString fail_extensions[] = { MANJA_STR("orp") };

static ManjaLanguageDescriptorV1 fail_language_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("orphan"),
    .display_name = MANJA_STR("Orphan"),
    .extensions = fail_extensions,
    .extension_count = 1u,
    .line_comment = MANJA_STR("//"),
    .block_comment_start = MANJA_STR("/*"),
    .block_comment_end = MANJA_STR("*/"),
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = fail_get_grammar,
};

static int32_t fail_language_descriptor_fn(
    void *instance,
    const ManjaLanguageDescriptorV1 **out_language) {
    if (!instance || !out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = (const ManjaLanguageDescriptorV1 *)instance;
    return MANJA_OK;
}

static int32_t fail_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->register_language_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaLanguageServiceV1 language_service = {
        .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),
        .abi_major = MANJA_PLUGIN_ABI_MAJOR,
        .abi_minor = MANJA_PLUGIN_ABI_MINOR,
        .instance = &fail_language_descriptor,
        .descriptor = fail_language_descriptor_fn,
    };
    (void)host->register_language_service(host->host, &language_service);
    return MANJA_ERR_PLUGIN;
}

static int32_t fail_deactivate(void) {
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 fail_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("fail_plugin"),
    .version = MANJA_STR("1.0.0"),
    .activate = fail_activate,
    .deactivate = fail_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &fail_descriptor;
}
