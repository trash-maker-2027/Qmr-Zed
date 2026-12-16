use std::str::FromStr;

use cpal::DeviceId;
use settings::{RegisterSetting, Settings};

#[derive(Clone, Debug, RegisterSetting)]
pub struct AudioSettings {
    /// Select specific output audio device.
    pub output_audio_device: Option<DeviceId>,
}

impl Settings for AudioSettings {
    fn from_settings(content: &settings::SettingsContent) -> Self {
        AudioSettings {
            output_audio_device: content
                .audio
                .as_ref()
                .and_then(|audio| audio.output_audio_device.as_ref())
                .and_then(|x| x.0.as_ref().and_then(|id| DeviceId::from_str(&id).ok())),
        }
    }
}
