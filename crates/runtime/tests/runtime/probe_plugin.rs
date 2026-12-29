use super::*;

pub(super) struct ProbePlugin;

impl ProbePlugin {
    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let api = unsafe { &*host };
        let mut base_extensions = [ManjaString::empty()];
        let base = TestPlugins::base_language_descriptor(
            b"probe",
            b"Probe",
            b"probe",
            &mut base_extensions,
        );
        let mut statuses = Vec::new();
        statuses.push(unsafe { TestPlugins::register_language(api, &base) });
        statuses.push(unsafe { TestPlugins::register_language(api, &base) });

        let mut bad_grammar = base;
        bad_grammar.grammar_abi_version = 12;
        statuses.push(unsafe { TestPlugins::register_language(api, &bad_grammar) });

        let mut missing_grammar_fn = base;
        missing_grammar_fn.get_grammar = None;
        statuses.push(unsafe { TestPlugins::register_language(api, &missing_grammar_fn) });

        let mut bad_size = base;
        bad_size.struct_size -= 4;
        statuses.push(unsafe { TestPlugins::register_language(api, &bad_size) });

        let mut bad_major = base;
        bad_major.abi_major = 2;
        statuses.push(unsafe { TestPlugins::register_language(api, &bad_major) });

        let bad_extensions = [ManjaString::from_bytes(b".bad")];
        let mut bad_extension = base;
        bad_extension.extensions = bad_extensions.as_ptr();
        bad_extension.extension_count = 1;
        statuses.push(unsafe { TestPlugins::register_language(api, &bad_extension) });

        let mut bad_utf8 = base;
        let invalid = [0xff_u8];
        bad_utf8.id = ManjaString::from_bytes(&invalid);
        statuses.push(unsafe { TestPlugins::register_language(api, &bad_utf8) });

        PROBE_STATUSES
            .lock()
            .expect("probe statuses lock")
            .extend(statuses);
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }
}
