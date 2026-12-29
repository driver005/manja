use super::HostApi;

/// In-process plugin hosted by the runtime without a dynamic library.
///
/// Host plugins follow the same registration, dependency, activation, and
/// cleanup lifecycle as dynamically loaded plugins. `activate` receives a safe
/// [`HostApi`] view that lives only for the call; `deactivate` releases the
/// plugin's own resources after the runtime removes its registrations.
pub trait HostPlugin: Send + Sync {
    /// Activates plugin contributions through the supplied host view.
    fn activate(&self, host: &HostApi<'_>) -> i32;

    /// Deactivates plugin contributions and releases plugin-owned resources.
    fn deactivate(&self) -> i32;
}
