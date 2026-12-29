#include "manja/plugin.h"

#include <stddef.h>

#define BAD_STR(s) { (s), sizeof(s) - 1u }

#ifdef BAD_STRUCT_SIZE
#define BAD_SIZE ((uint32_t)(sizeof(ManjaPluginDescriptorV1) - 8u))
#define BAD_MAJOR MANJA_PLUGIN_ABI_MAJOR
#else
#define BAD_SIZE ((uint32_t)sizeof(ManjaPluginDescriptorV1))
#define BAD_MAJOR 2u
#endif

static int32_t bad_activate(const ManjaHostApiV1 *host) {
    (void)host;
    return MANJA_OK;
}

static const ManjaPluginDescriptorV1 bad_descriptor = {
    .struct_size = BAD_SIZE,
    .abi_major = BAD_MAJOR,
    .abi_minor = MANJA_PLUGIN_ABI_MINOR,
    .plugin_id = BAD_STR("bad_abi"),
    .version = BAD_STR("1.0.0"),
    .activate = bad_activate,
    .deactivate = NULL,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &bad_descriptor;
}
