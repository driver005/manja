#include "manja/plugin.h"

#include <stddef.h>

#define BAD_STR(s) { (s), sizeof(s) - 1u }

#if defined(BAD_STRUCT_SIZE)
#define BAD_SIZE ((uint32_t)(sizeof(ManjaPluginDescriptorV1) - 8u))
#define BAD_MAJOR MANJA_PLUGIN_ABI_MAJOR
#define BAD_MINOR MANJA_PLUGIN_ABI_MINOR
#elif defined(BAD_MAJOR)
#define BAD_SIZE ((uint32_t)sizeof(ManjaPluginDescriptorV1))
#define BAD_MAJOR 2u
#define BAD_MINOR MANJA_PLUGIN_ABI_MINOR
#elif defined(BAD_MINOR)
#define BAD_SIZE ((uint32_t)sizeof(ManjaPluginDescriptorV1))
#define BAD_MAJOR MANJA_PLUGIN_ABI_MAJOR
#define BAD_MINOR (MANJA_PLUGIN_ABI_MINOR + 1u)
#else
#define BAD_SIZE ((uint32_t)sizeof(ManjaPluginDescriptorV1))
#define BAD_MAJOR MANJA_PLUGIN_ABI_MAJOR
#define BAD_MINOR MANJA_PLUGIN_ABI_MINOR
#endif

static int32_t bad_activate(const ManjaHostApiV1 *host) {
    (void)host;
    return MANJA_OK;
}

#if defined(BAD_ID_EMPTY)
#define BAD_ID ((ManjaString){ NULL, 0u })
#elif defined(BAD_ID_UTF8)
static const char bad_id_bytes[2] = { (char)0xff, (char)0xfe };
#define BAD_ID ((ManjaString){ bad_id_bytes, 2u })
#else
#define BAD_ID ((ManjaString)BAD_STR("bad_abi"))
#endif

#if defined(BAD_VERSION)
#define BAD_VERSION_TEXT ((ManjaString)BAD_STR("1.0"))
#else
#define BAD_VERSION_TEXT ((ManjaString)BAD_STR("1.0.0"))
#endif

#if defined(BAD_NO_ACTIVATE)
#define BAD_ACTIVATE NULL
#else
#define BAD_ACTIVATE bad_activate
#endif

static const ManjaPluginDescriptorV1 bad_descriptor = {
    .struct_size = BAD_SIZE,
    .abi_major = BAD_MAJOR,
    .abi_minor = BAD_MINOR,
    .plugin_id = BAD_ID,
    .version = BAD_VERSION_TEXT,
    .activate = BAD_ACTIVATE,
    .deactivate = NULL,
};

const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void) {
    return &bad_descriptor;
}
