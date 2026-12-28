// Modified by Longbridge for gpui-fast.
mod cosmic_text_system;
mod fast;
mod wgpu_atlas;
mod wgpu_context;
mod wgpu_renderer;

pub use cosmic_text_system::*;
pub use fast::dynamic_textures::WgpuDynamicTexture;
#[cfg(not(target_family = "wasm"))]
pub use fast::wgpu_context::{release_gpu_context, wgpu_context};
pub use wgpu;
pub use wgpu_atlas::*;
pub use wgpu_context::*;
#[cfg(all(not(target_family = "wasm"), any(test, feature = "headless-renderer")))]
pub use wgpu_renderer::WgpuHeadlessRenderer;
pub use wgpu_renderer::{GpuContext, WgpuRenderer, WgpuSurfaceConfig};

use std::sync::atomic::{AtomicBool, Ordering};

static FONT_DARK_MODE: AtomicBool = AtomicBool::new(true);

/// Switches glyph alpha transfer between egui's dark-mode coverage boost and light-mode raw coverage.
pub fn set_font_dark_mode(dark: bool) {
    FONT_DARK_MODE.store(dark, Ordering::Relaxed);
}
