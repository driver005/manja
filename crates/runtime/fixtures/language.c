#include "manja/plugin.h"

#include <string.h>

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static int grammar_marker = 15;

static const void *language_get_grammar(void) {
    return &grammar_marker;
}

static int32_t language_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->log || !host->register_language ||
        !host->find_language) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    char id[] = "alpha";
    char display[] = "Alpha Language";
    char extension_one[] = "alp";
    char extension_two[] = "alpha";
    char filename[] = "AlphaFile";
    char line_comment[] = "#";
    char block_start[] = "<!--";
    char block_end[] = "-->";
    char highlights[] = "(identifier) @variable";
    ManjaString extensions[2] = {
        { extension_one, sizeof(extension_one) - 1u },
        { extension_two, sizeof(extension_two) - 1u },
    };
    ManjaString filenames[1] = {
        { filename, sizeof(filename) - 1u },
    };
    ManjaBracketPairV1 brackets[1] = {
        {
            { block_start, sizeof(block_start) - 1u },
            { block_end, sizeof(block_end) - 1u },
        },
    };
    ManjaLanguageDescriptorV1 alpha;
    memset(&alpha, 0, sizeof(alpha));
    alpha.struct_size = (uint32_t)sizeof(alpha);
    alpha.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    alpha.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    alpha.id = (ManjaString){ id, sizeof(id) - 1u };
    alpha.display_name = (ManjaString){ display, sizeof(display) - 1u };
    alpha.extensions = extensions;
    alpha.extension_count = 2u;
    alpha.filenames = filenames;
    alpha.filename_count = 1u;
    alpha.line_comment = (ManjaString){ line_comment, sizeof(line_comment) - 1u };
    alpha.block_comment_start = (ManjaString){ block_start, sizeof(block_start) - 1u };
    alpha.block_comment_end = (ManjaString){ block_end, sizeof(block_end) - 1u };
    alpha.brackets = brackets;
    alpha.bracket_count = 1u;
    alpha.highlights_query = (ManjaString){ highlights, sizeof(highlights) - 1u };
    alpha.grammar_abi_version = 14u;
    alpha.get_grammar = language_get_grammar;

    int32_t status = host->register_language(host->host, &alpha);
    if (status != MANJA_OK) {
        return status;
    }
    memset(id, 'X', sizeof(id) - 1u);
    memset(display, 'X', sizeof(display) - 1u);
    memset(extension_one, 'X', sizeof(extension_one) - 1u);
    memset(extension_two, 'X', sizeof(extension_two) - 1u);
    memset(filename, 'X', sizeof(filename) - 1u);
    memset(line_comment, 'X', sizeof(line_comment) - 1u);
    memset(block_start, 'X', sizeof(block_start) - 1u);
    memset(block_end, 'X', sizeof(block_end) - 1u);
    memset(highlights, 'X', sizeof(highlights) - 1u);

    const ManjaLanguageDescriptorV1 *found = NULL;
    status = host->find_language(host->host, (ManjaString)MANJA_STR("alpha"), &found);
    if (status != MANJA_OK || found == NULL || found->id.len != 5u ||
        memcmp(found->id.data, "alpha", 5u) != 0) {
        return MANJA_ERR_PLUGIN;
    }
    if (found->get_grammar != language_get_grammar ||
        found->get_grammar() != &grammar_marker) {
        return MANJA_ERR_PLUGIN;
    }

    ManjaString beta_extensions[1] = { MANJA_STR("bet") };
    ManjaLanguageDescriptorV1 beta;
    memset(&beta, 0, sizeof(beta));
    beta.struct_size = (uint32_t)sizeof(beta);
    beta.abi_major = MANJA_PLUGIN_ABI_MAJOR;
    beta.abi_minor = MANJA_PLUGIN_ABI_MINOR;
    beta.id = (ManjaString)MANJA_STR("beta");
    beta.display_name = (ManjaString)MANJA_STR("Beta Language");
    beta.extensions = beta_extensions;
    beta.extension_count = 1u;
    beta.line_comment = (ManjaString)MANJA_STR("//");
    beta.block_comment_start = (ManjaString)MANJA_STR("/*");
    beta.block_comment_end = (ManjaString)MANJA_STR("*/");
    beta.highlights_query = (ManjaString)MANJA_STR("(identifier) @variable");
    beta.grammar_abi_version = MANJA_GRAMMAR_ABI_VERSION;
    beta.get_grammar = language_get_grammar;
    status = host->register_language(host->host, &beta);
    if (status != MANJA_OK) {
        return status;
    }

    host->log(host->host, 2, (ManjaString)MANJA_STR("language plugin active"));
    return MANJA_OK;
}

static int32_t language_deactivate(void) {
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 language_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR("lang_plugin"),
    .version = MANJA_STR("1.0.0"),
    .activate = language_activate,
    .deactivate = language_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &language_descriptor;
}
