#include "manja/plugin.h"

#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;

static const void *fail_get_grammar(void) {
    return &grammar_marker;
}

static int32_t fail_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->register_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    ManjaString extensions[1] = { MANJA_STR("orp") };
    ManjaLanguageDescriptorV1 language;
    memset(&language, 0, sizeof(language));
    language.struct_size = (uint32_t)sizeof(language);
    language.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    language.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    language.id = (ManjaString)MANJA_STR("orphan");
    language.display_name = (ManjaString)MANJA_STR("Orphan");
    language.extensions = extensions;
    language.extension_count = 1u;
    language.line_comment = (ManjaString)MANJA_STR("//");
    language.block_comment_start = (ManjaString)MANJA_STR("/*");
    language.block_comment_end = (ManjaString)MANJA_STR("*/");
    language.highlights_query = (ManjaString)MANJA_STR("(identifier) @variable");
    language.grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION;
    language.get_grammar = fail_get_grammar;
    (void)host->register_language(host->host, &language);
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
