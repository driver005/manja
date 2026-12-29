#include "manja/plugin.h"

#include <stdio.h>

#ifndef RECORD_N
#define RECORD_N 0
#endif
#ifndef PLUGIN_ID
#define PLUGIN_ID "record"
#endif

#define MANJA_STR(s) { (s), sizeof(s) - 1u }

static const ManjaHostApiV1 *g_host = NULL;

static void log_event(const char *prefix) {
    if (!g_host || !g_host->host || !g_host->log) {
        return;
    }
    char message[64];
    int written = snprintf(message, sizeof(message), "%s-%d", prefix, RECORD_N);
    if (written < 0 || (size_t)written >= sizeof(message)) {
        return;
    }
    g_host->log(g_host->host, 1, (ManjaString){ message, (size_t)written });
}

static int32_t record_activate(const ManjaHostApiV1 *host) {
    if (!host || !host->host || !host->log) {
        return MANJA_ERR_INVALID_ARGUMENT;
    }
    g_host = host;
    log_event("activate");
    return MANJA_OK;
}

static int32_t record_deactivate(void) {
    log_event("deactivate");
#ifdef RECORD_DEACTIVATE_ERROR
    return MANJA_ERR_PLUGIN;
#else
    return MANJA_OK;
#endif
}

static const ManjaPluginDescriptorV1 record_descriptor = {
    .struct_size = (uint32_t)sizeof(ManjaPluginDescriptorV1),
    .abi_major = MANJA_PLUGIN_ABI_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = MANJA_STR(PLUGIN_ID),
    .version = MANJA_STR("1.0.0"),
    .activate = record_activate,
    .deactivate = record_deactivate,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &record_descriptor;
}
