use super::*;

/// Focus and entity registration used to install the IME/text input handler
/// while the editor surface paints.
pub struct EditorInput<V: EntityInputHandler + 'static> {
    /// Focused shell handle that receives text input.
    pub focus_handle: FocusHandle,
    /// Root shell entity implementing `EntityInputHandler`.
    pub view: Entity<V>,
}
