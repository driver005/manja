#include "manja/plugin.h"

#include <stdio.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;

static const void *probe_get_grammar(void) {
    return &grammar_marker;
}

static ManjaString probe_extensions[] = { MANJA_STR("probe") };

static ManjaLanguageDescriptorV1 probe_language_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("probe"),
    .display_name = MANJA_STR("Probe"),
    .extensions = probe_extensions,
    .extension_count = 1u,
    .line_comment = MANJA_STR("//"),
    .block_comment_start = MANJA_STR("/*"),
    .block_comment_end = MANJA_STR("*/"),
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = probe_get_grammar,
};

static int32_t probe_language_descriptor_fn(
    void *instance,
    const ManjaLanguageDescriptorV1 **out_language) {
    if (!instance || !out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = (const ManjaLanguageDescriptorV1 *)instance;
    return MANJA_OK;
}

static int32_t probe_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->log || !host->register_language_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaLanguageServiceV1 base = {
        .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),
        .abi_major = MANJA_PLUGIN_ABI_MAJOR,
        .abi_minor = MANJA_PLUGIN_ABI_MINOR,
        .instance = &probe_language_descriptor,
        .descriptor = probe_language_descriptor_fn,
    };
    ManjaLanguageServiceV1 missing_descriptor = base;
    missing_descriptor.descriptor = NULL;
    ManjaLanguageServiceV1 bad_size = base;
    bad_size.struct_size -= 4u;
    ManjaLanguageServiceV1 bad_major = base;
    bad_major.abi_major = MANJA_PLUGIN_ABI_MAJOR + 1u;
    ManjaLanguageServiceV1 bad_minor = base;
    bad_minor.abi_minor = MANJA_PLUGIN_ABI_MINOR + 1u;

    int32_t statuses[7];
    statuses[0] = host->register_language_service(host->host, &base);
    statuses[1] = host->register_language_service(host->host, &base);
    statuses[2] = host->register_language_service(host->host, NULL);
    statuses[3] = host->register_language_service(host->host, &missing_descriptor);
    statuses[4] = host->register_language_service(host->host, &bad_size);
    statuses[5] = host->register_language_service(host->host, &bad_major);
    statuses[6] = host->register_language_service(host->host, &bad_minor);

    char message[160];
    int written = snprintf(message,
                           sizeof(message),
                           "probe-statuses:%d,%d,%d,%d,%d,%d,%d",
                           statuses[0],
                           statuses[1],
                           statuses[2],
                           statuses[3],
                           statuses[4],
                           statuses[5],
                           statuses[6]);
    if (written < 0 || (size_t)written >= sizeof(message)) {
        return MANJA_ERR_INTERNAL;
    }
    host->log(host->host, 1, (ManjaString){ message, (size_t)written });
    return MANJA_OK;
}

static int32_t probe_deactivate(void) {
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 probe_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("probe_plugin"),
    .version = MANJA_STR("1.0.0"),
    .activate = probe_activate,
    .deactivate = probe_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &probe_descriptor;
}
