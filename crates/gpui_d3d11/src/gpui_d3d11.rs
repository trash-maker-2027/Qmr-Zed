#![cfg(target_os = "windows")]

mod directx_atlas;
mod directx_devices;
mod directx_renderer;

use directx_atlas::DirectXAtlas;
pub use directx_devices::{DirectXDevices, try_to_recover_from_device_lost};
pub use directx_renderer::{
    DISABLE_DIRECT_COMPOSITION, DirectXRenderer, FontInfo, color_glyph_shaders,
};
