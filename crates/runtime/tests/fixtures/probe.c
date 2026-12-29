#include "manja/plugin.h"

#include <stdio.h>
#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;

static const void *probe_get_grammar(void) {
    return &grammar_marker;
}

static ManjaLanguageDescriptorV1 probe_base_descriptor(void) {
    ManjaLanguageDescriptorV1 descriptor;
    memset(&descriptor, 0, sizeof(descriptor));
    descriptor.struct_size = (uint32_t)sizeof(descriptor);
    descriptor.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    descriptor.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    descriptor.id = (ManjaString)MANJA_STR("probe");
    descriptor.display_name = (ManjaString)MANJA_STR("Probe");
    descriptor.line_comment = (ManjaString)MANJA_STR("//");
    descriptor.block_comment_start = (ManjaString)MANJA_STR("/*");
    descriptor.block_comment_end = (ManjaString)MANJA_STR("*/");
    descriptor.highlights_query = (ManjaString)MANJA_STR("(identifier) @variable");
    descriptor.grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION;
    descriptor.get_grammar = probe_get_grammar;
    return descriptor;
}

static int32_t probe_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->log || !host->register_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaString extensions[1] = { MANJA_STR("probe") };
    ManjaLanguageDescriptorV1 base = probe_base_descriptor();
    base.extensions = extensions;
    base.extension_count = 1u;

    int32_t statuses[8];
    statuses[0] = host->register_language(host->host, &base);
    statuses[1] = host->register_language(host->host, &base);

    ManjaLanguageDescriptorV1 bad_grammar = base;
    bad_grammar.grammar_abi_version = 12u;
    statuses[2] = host->register_language(host->host, &bad_grammar);

    ManjaLanguageDescriptorV1 missing_grammar_fn = base;
    missing_grammar_fn.get_grammar = NULL;
    statuses[3] = host->register_language(host->host, &missing_grammar_fn);

    ManjaLanguageDescriptorV1 bad_size = base;
    bad_size.struct_size -= 4u;
    statuses[4] = host->register_language(host->host, &bad_size);

    ManjaLanguageDescriptorV1 bad_major = base;
    bad_major.abi_major = 2u;
    statuses[5] = host->register_language(host->host, &bad_major);

    ManjaString bad_extensions[1] = { MANJA_STR(".bad") };
    ManjaLanguageDescriptorV1 bad_extension = base;
    bad_extension.extensions = bad_extensions;
    bad_extension.extension_count = 1u;
    statuses[6] = host->register_language(host->host, &bad_extension);

    static const char invalid_id[1] = { (char)0xff };
    ManjaLanguageDescriptorV1 bad_utf8 = base;
    bad_utf8.id = (ManjaString){ invalid_id, 1u };
    statuses[7] = host->register_language(host->host, &bad_utf8);

    char message[160];
    int written = snprintf(message,
                           sizeof(message),
                           "probe-statuses:%d,%d,%d,%d,%d,%d,%d,%d",
                           statuses[0],
                           statuses[1],
                           statuses[2],
                           statuses[3],
                           statuses[4],
                           statuses[5],
                           statuses[6],
                           statuses[7]);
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
