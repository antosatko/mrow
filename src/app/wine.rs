//! What the Windows build does differently under Wine, which Steam's Proton
//! is made of.

use bevy::{
    a11y::ManageAccessibilityUpdates,
    prelude::*,
    render::settings::{Backends, WgpuSettings},
};

/// Whether the game runs under Wine rather than on Windows.
fn running() -> bool {
    use std::ffi::{CStr, c_char, c_void};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const LIBRARY: &CStr = c"ntdll.dll";
    /// Only Wine's own `ntdll.dll` has it.
    const FUNCTION: &CStr = c"wine_get_version";
    // SAFETY: both names are C strings that outlive the calls, every process
    // has `ntdll.dll` loaded for as long as it runs, and the function found
    // is not called.
    unsafe {
        let library = GetModuleHandleA(LIBRARY.as_ptr());
        !library.is_null() && !GetProcAddress(library, FUNCTION.as_ptr()).is_null()
    }
}

/// Draws with Vulkan, unless `WGPU_BACKEND` names another: Wine's DirectX
/// shader compiler does not know all that Bevy's shaders use.
pub(super) fn choose_backend(settings: &mut WgpuSettings) {
    if running() && Backends::from_env().is_none() {
        settings.backends = Some(Backends::VULKAN);
    }
}

/// Keeps the interface from screen readers: Wine's `uiautomationcore.dll`
/// crashes the game when the focus moves.
pub(super) fn silence_accessibility(mut updates: ResMut<ManageAccessibilityUpdates>) {
    if running() {
        updates.set(false);
    }
}
