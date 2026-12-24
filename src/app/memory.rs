//! Keeps the memory the game takes close to what it uses, on the graphics
//! card and in main memory.

use bevy::{
    prelude::*,
    render::{
        RenderPlugin,
        settings::{MemoryHints, RenderCreation, WgpuSettings},
    },
};

/// Has graphics memory reserved in small blocks: with Bevy's usual ones a
/// third of what is reserved stays empty.
pub(super) fn render_plugin() -> RenderPlugin {
    #[cfg_attr(windows, expect(unused_mut, reason = "changed on other systems"))]
    let mut settings = WgpuSettings {
        memory_hints: MemoryHints::MemoryUsage,
        ..default()
    };
    // Checking indirect draws takes two buffers for each of ours, and only
    // DirectX needs it. Bevy leaves it on wherever DirectX is not ruled out.
    #[cfg(not(windows))]
    settings
        .instance_flags
        .remove(bevy::render::settings::InstanceFlags::VALIDATION_INDIRECT_CALL);
    RenderPlugin {
        render_creation: RenderCreation::Automatic(Box::new(settings)),
        ..default()
    }
}

/// Allocations from this size on go back to the system as soon as they are
/// freed. Smaller than a decoded texture, larger than what is allocated in
/// most frames.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
const RETURNED: i32 = 1 << 20;

/// Stops glibc from keeping what loading has freed. It raises the size it
/// hands back by itself to that of the largest block freed, which with
/// textures ends in gigabytes that are never used again. Other systems'
/// allocators do not.
pub(super) fn return_freed_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        /// `M_MMAP_THRESHOLD` in glibc's `malloc.h`.
        const MMAP_THRESHOLD: i32 = -3;
        unsafe extern "C" {
            safe fn mallopt(parameter: i32, value: i32) -> i32;
        }
        mallopt(MMAP_THRESHOLD, RETURNED);
    }
}
