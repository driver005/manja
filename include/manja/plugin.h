#ifndef MANJA_PLUGIN_H
#define MANJA_PLUGIN_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define MANJA_PLUGIN_ABI_MAJOR 1u
#define MANJA_PLUGIN_ABI_MINOR 0u
#define MANJA_PLUGIN_ENTRY_SYMBOL "manja_plugin_descriptor_v1"
#define MANJA_GRAMMAR_ABI_VERSION 15u

/*
 * All functions use the C calling convention. The ABI is append-only within
 * a major version: new fields and function pointers go at the end, existing
 * fields are never reordered or removed. Every extensible struct begins with
 * struct_size so either side can detect older/newer layouts.
 *
 * Borrowing: all strings and byte ranges passed to a function are borrowed for
 * the duration of the call unless documented otherwise. The receiver copies
 * anything it retains. No allocation is ever freed by the other side.
 */

typedef struct ManjaString {
    const char *data;
    size_t len;
} ManjaString;

typedef struct ManjaByteRange {
    uint64_t start;
    uint64_t end;
} ManjaByteRange;

typedef struct ManjaBracketPairV1 {
    ManjaString open;
    ManjaString close;
} ManjaBracketPairV1;

typedef struct ManjaLanguageDescriptorV1 {
    uint32_t struct_size;
    uint32_t abi_major;
    uint32_t abi_minor;

    ManjaString id;
    ManjaString display_name;
    const ManjaString *extensions;
    size_t extension_count;
    const ManjaString *filenames;
    size_t filename_count;
    ManjaString line_comment;
    ManjaString block_comment_start;
    ManjaString block_comment_end;
    const ManjaBracketPairV1 *brackets;
    size_t bracket_count;

    ManjaString highlights_query;
    ManjaString injections_query;
    ManjaString locals_query;
    ManjaString tags_query;

    uint32_t grammar_abi_version;
    /* Returns a borrowed tree-sitter TSLanguage pointer. */
    const void *(*get_grammar)(void);
} ManjaLanguageDescriptorV1;

typedef uint64_t ManjaSyntaxSession;

typedef struct ManjaEditDeltaV1 {
    uint64_t version;
    uint64_t start_byte;
    uint64_t old_end_byte;
    uint64_t new_end_byte;
} ManjaEditDeltaV1;

typedef struct ManjaHighlightSpanV1 {
    uint64_t start_byte;
    uint64_t end_byte;
    uint32_t highlight_id;
    uint32_t flags;
} ManjaHighlightSpanV1;

typedef struct ManjaHighlightSinkV1 {
    uint32_t struct_size;
    void *user_data;
    int32_t (*emit)(void *user_data,
                    const ManjaHighlightSpanV1 *spans,
                    size_t span_count,
                    const ManjaString *names,
                    size_t name_count);
} ManjaHighlightSinkV1;

typedef struct ManjaHostApiV1 ManjaHostApiV1;

typedef struct ManjaSyntaxServiceV1 {
    uint32_t struct_size;
    uint32_t abi_major;
    uint32_t abi_minor;
    void *instance;

    int32_t (*create_session)(void *instance,
                              const ManjaHostApiV1 *host,
                              ManjaString language_id,
                              uint64_t document,
                              uint64_t version,
                              ManjaSyntaxSession *out_session);
    int32_t (*apply_edit)(void *instance,
                          ManjaSyntaxSession session,
                          uint64_t document,
                          const ManjaEditDeltaV1 *delta);
    int32_t (*highlight)(void *instance,
                         ManjaSyntaxSession session,
                         uint64_t document,
                         uint64_t version,
                         ManjaByteRange range,
                         const ManjaHighlightSinkV1 *sink);
    void (*destroy_session)(void *instance, ManjaSyntaxSession session);
} ManjaSyntaxServiceV1;

struct ManjaHostApiV1 {
    uint32_t struct_size;
    uint32_t abi_major;
    uint32_t abi_minor;
    void *host;

    void (*log)(void *host, int32_t level, ManjaString message);
    int32_t (*register_language)(void *host,
                                 const ManjaLanguageDescriptorV1 *language);
    int32_t (*register_syntax_service)(void *host,
                                       const ManjaSyntaxServiceV1 *service);
    int32_t (*find_language)(void *host,
                             ManjaString language_id,
                             const ManjaLanguageDescriptorV1 **out_language);
    int32_t (*document_length)(void *host,
                               uint64_t document,
                               uint64_t version,
                               uint64_t *out_length);
    int32_t (*document_read)(void *host,
                             uint64_t document,
                             uint64_t version,
                             uint64_t offset,
                             uint8_t *buffer,
                             size_t capacity,
                             size_t *out_written);
};

typedef struct ManjaPluginDescriptorV1 {
    uint32_t struct_size;
    uint32_t abi_major;
    uint32_t abi_minor;

    ManjaString plugin_id;
    ManjaString version;

    int32_t (*activate)(const ManjaHostApiV1 *host);
    int32_t (*deactivate)(void);
} ManjaPluginDescriptorV1;

typedef const ManjaPluginDescriptorV1 *(*ManjaPluginDescriptorFn)(void);

/* Status/error codes. */
#define MANJA_OK 0
#define MANJA_ERR_INVALID_ARGUMENT (-1)
#define MANJA_ERR_INVALID_STATE (-2)
#define MANJA_ERR_UNSUPPORTED (-3)
#define MANJA_ERR_ABI_MISMATCH (-4)
#define MANJA_ERR_NOT_FOUND (-5)
#define MANJA_ERR_ALREADY_EXISTS (-6)
#define MANJA_ERR_LIMIT (-7)
#define MANJA_ERR_INTERNAL (-8)
#define MANJA_ERR_PLUGIN (-9)

#ifdef __cplusplus
}
#endif

#endif /* MANJA_PLUGIN_H */
