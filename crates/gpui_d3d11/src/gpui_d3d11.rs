#![cfg(target_os = "windows")]

mod directx_atlas;
mod directx_devices;
mod directx_renderer;

use directx_atlas::DirectXAtlas;
pub use directx_devices::DirectXDevices;
pub use directx_renderer::{
    DISABLE_DIRECT_COMPOSITION, DirectXRenderer, FontInfo, shader_resources,
};
