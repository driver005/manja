#include "manja/plugin.h"

#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int invalid_grammar_marker = 15;

static const void *invalid_get_grammar(void) {
    return &invalid_grammar_marker;
}

static int32_t invalid_error_descriptor(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    (void)out_language;
    return MANJA_ERR_NOT_FOUND;
}

static int32_t invalid_null_descriptor(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = NULL;
    return MANJA_OK;
}

static const ManjaLanguageDescriptorV1 invalid_size_descriptor = {
    .struct_size = 0u,
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("bad_size"),
    .display_name = MANJA_STR("Bad Size"),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = invalid_get_grammar,
};

static int32_t invalid_size_descriptor_fn(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = &invalid_size_descriptor;
    return MANJA_OK;
}

static const ManjaLanguageDescriptorV1 invalid_content_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR(""),
    .display_name = MANJA_STR("Invalid Content"),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = invalid_get_grammar,
};

static int32_t invalid_content_descriptor_fn(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = &invalid_content_descriptor;
    return MANJA_OK;
}

static const ManjaString invalid_valid_extensions[] = { MANJA_STR("val") };
static const ManjaString invalid_valid_filenames[] = { MANJA_STR("ValidFile") };

static const ManjaLanguageDescriptorV1 invalid_valid_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaLanguageDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .id = MANJA_STR("valid"),
    .display_name = MANJA_STR("Valid"),
    .extensions = invalid_valid_extensions,
    .extension_count = 1u,
    .filenames = invalid_valid_filenames,
    .filename_count = 1u,
    .line_comment = MANJA_STR("//"),
    .block_comment_start = MANJA_STR("/*"),
    .block_comment_end = MANJA_STR("*/"),
    .highlights_query = MANJA_STR("(identifier) @variable"),
    .injections_query = MANJA_STR(""),
    .locals_query = MANJA_STR(""),
    .tags_query = MANJA_STR(""),
    .grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION,
    .get_grammar = invalid_get_grammar,
};

static int32_t invalid_valid_descriptor_fn(
    void *instance, const ManjaLanguageDescriptorV1 **out_language) {
    (void)instance;
    if (!out_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    *out_language = &invalid_valid_descriptor;
    return MANJA_OK;
}

#define INVALID_LANGUAGE_SERVICE(callback)                                      \
    {                                                                           \
        .struct_size = (uint32_t)sizeof(ManjaLanguageServiceV1),                \
        .abi_major = MANJA_PLUGIN_ABI_MAJOR,                                    \
        .abi_minor = MANJA_PLUGIN_ABI_MINOR,                                    \
        .instance = NULL,                                                       \
        .descriptor = callback,                                                 \
    }

static const ManjaLanguageServiceV1 invalid_services[] = {
    INVALID_LANGUAGE_SERVICE(invalid_error_descriptor),
    INVALID_LANGUAGE_SERVICE(invalid_null_descriptor),
    INVALID_LANGUAGE_SERVICE(invalid_size_descriptor_fn),
    INVALID_LANGUAGE_SERVICE(invalid_content_descriptor_fn),
    INVALID_LANGUAGE_SERVICE(invalid_valid_descriptor_fn),
};

static int32_t invalid_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->register_language_service) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    for (size_t index = 0;
         index < sizeof(invalid_services) / sizeof(invalid_services[0]);
         ++index) {
        int32_t status =
            host->register_language_service(host->host, &invalid_services[index]);
        if (status != MANJA_OK) {
            return status;
        }
    }
    return MANJA_OK;
}

static int32_t invalid_deactivate(void) {
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 invalid_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("language.invalid"),
    .version = MANJA_STR("0.1.0"),
    .activate = invalid_activate,
    .deactivate = invalid_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &invalid_descriptor;
}
