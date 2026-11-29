use crate::settings::model::defaults::{
    DEFAULT_AUDIO_FILTER_DE_CLICK, DEFAULT_AUDIO_FILTER_DE_ESSER, DEFAULT_AUDIO_FILTER_FADE_TENTHS,
    DEFAULT_AUDIO_FILTER_HIGH_PASS, DEFAULT_AUDIO_FILTER_LIMITER, DEFAULT_AUDIO_FILTER_LOW_PASS,
    DEFAULT_AUDIO_FILTER_NOISE_REDUCTION, DEFAULT_AUDIO_FILTER_SILENCE_REMOVE,
    DEFAULT_AUDIO_VOLUME, DEFAULT_DELOGO_HEIGHT, DEFAULT_DELOGO_WIDTH, DEFAULT_DELOGO_X,
    DEFAULT_DELOGO_Y, DEFAULT_VIDEO_FILTER_BLUR, DEFAULT_VIDEO_FILTER_DEBAND,
    DEFAULT_VIDEO_FILTER_DEBLOCK, DEFAULT_VIDEO_FILTER_FADE_TENTHS, DEFAULT_VIDEO_FILTER_SHARPEN,
    DEFAULT_VIDEO_FILTER_TEMPERATURE, DEFAULT_VIDEO_FILTER_VIGNETTE,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FilterValue<T> {
    pub enabled: bool,
    pub value: T,
}

impl<T: Default> Default for FilterValue<T> {
    fn default() -> Self {
        Self {
            enabled: false,
            value: T::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FilterStrength {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeinterlaceMode {
    #[default]
    Off,
    Auto,
    On,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DenoiseMode {
    #[default]
    Standard,
    Temporal,
    HighQuality,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SharpenMode {
    #[default]
    Standard,
    Adaptive,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoudnormPreset {
    Web14,
    #[default]
    Standard16,
    Broadcast23,
}

impl LoudnormPreset {
    #[must_use]
    pub const fn lufs(self) -> i32 {
        match self {
            Self::Web14 => -14,
            Self::Standard16 => -16,
            Self::Broadcast23 => -23,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LensCorrectionConfig {
    pub enabled: bool,
    pub k1: i32,
    pub k2: i32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DelogoConfig {
    pub enabled: bool,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Default for DelogoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            x: DEFAULT_DELOGO_X,
            y: DEFAULT_DELOGO_Y,
            width: DEFAULT_DELOGO_WIDTH,
            height: DEFAULT_DELOGO_HEIGHT,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Lut3dInterpolation {
    Nearest,
    Trilinear,
    #[default]
    Tetrahedral,
    Pyramid,
    Prism,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lut3dConfig {
    pub enabled: bool,
    pub path: String,
    pub interpolation: Lut3dInterpolation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VideoColorFiltersConfig {
    pub brightness: FilterValue<i32>,
    pub contrast: FilterValue<u32>,
    pub saturation: FilterValue<u32>,
    pub gamma: FilterValue<u32>,
}

impl Default for VideoColorFiltersConfig {
    fn default() -> Self {
        Self {
            brightness: FilterValue {
                enabled: false,
                value: 0,
            },
            contrast: FilterValue {
                enabled: false,
                value: 100,
            },
            saturation: FilterValue {
                enabled: false,
                value: 100,
            },
            gamma: FilterValue {
                enabled: false,
                value: 100,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "video filter configuration mirrors persisted UI toggle fields"
)]
pub struct VideoFiltersConfig {
    pub color: VideoColorFiltersConfig,
    pub hue: FilterValue<i32>,
    pub temperature: FilterValue<u32>,
    pub sharpen: FilterValue<u32>,
    pub sharpen_mode: SharpenMode,
    pub gaussian_blur: FilterValue<u32>,
    pub stabilization_enabled: bool,
    pub denoise_enabled: bool,
    pub denoise_strength: FilterStrength,
    pub denoise_mode: DenoiseMode,
    pub deband: FilterValue<u32>,
    pub deblock: FilterValue<u32>,
    pub vignette: FilterValue<u32>,
    pub grayscale: bool,
    pub deinterlace: DeinterlaceMode,
    pub detelecine_enabled: bool,
    pub lens_correction: LensCorrectionConfig,
    pub delogo: DelogoConfig,
    pub fade_in_tenths: FilterValue<u32>,
    pub fade_out_tenths: FilterValue<u32>,
}

impl Default for VideoFiltersConfig {
    fn default() -> Self {
        Self {
            color: VideoColorFiltersConfig::default(),
            hue: FilterValue {
                enabled: false,
                value: 0,
            },
            temperature: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_TEMPERATURE,
            },
            sharpen: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_SHARPEN,
            },
            sharpen_mode: SharpenMode::Standard,
            gaussian_blur: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_BLUR,
            },
            stabilization_enabled: false,
            denoise_enabled: false,
            denoise_strength: FilterStrength::Medium,
            denoise_mode: DenoiseMode::Standard,
            deband: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_DEBAND,
            },
            deblock: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_DEBLOCK,
            },
            vignette: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_VIGNETTE,
            },
            grayscale: false,
            deinterlace: DeinterlaceMode::Off,
            detelecine_enabled: false,
            lens_correction: LensCorrectionConfig::default(),
            delogo: DelogoConfig::default(),
            fade_in_tenths: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_FADE_TENTHS,
            },
            fade_out_tenths: FilterValue {
                enabled: false,
                value: DEFAULT_VIDEO_FILTER_FADE_TENTHS,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AudioFiltersConfig {
    pub compressor_enabled: bool,
    pub compressor_strength: FilterStrength,
    pub loudnorm_preset: LoudnormPreset,
    pub dynamic_normalize_enabled: bool,
    pub dynamic_normalize_strength: FilterStrength,
    pub silence_remove: FilterValue<i32>,
    pub de_click: FilterValue<u32>,
    pub fade_in_tenths: FilterValue<u32>,
    pub fade_out_tenths: FilterValue<u32>,
    pub limiter: FilterValue<i32>,
    pub bass: FilterValue<i32>,
    pub treble: FilterValue<i32>,
    pub high_pass: FilterValue<u32>,
    pub low_pass: FilterValue<u32>,
    pub noise_reduction: FilterValue<u32>,
    pub de_esser: FilterValue<u32>,
    pub stereo_width: FilterValue<u32>,
}

impl Default for AudioFiltersConfig {
    fn default() -> Self {
        Self {
            compressor_enabled: false,
            compressor_strength: FilterStrength::Medium,
            loudnorm_preset: LoudnormPreset::Standard16,
            dynamic_normalize_enabled: false,
            dynamic_normalize_strength: FilterStrength::Medium,
            silence_remove: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_SILENCE_REMOVE,
            },
            de_click: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_DE_CLICK,
            },
            fade_in_tenths: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_FADE_TENTHS,
            },
            fade_out_tenths: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_FADE_TENTHS,
            },
            limiter: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_LIMITER,
            },
            bass: FilterValue {
                enabled: false,
                value: 0,
            },
            treble: FilterValue {
                enabled: false,
                value: 0,
            },
            high_pass: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_HIGH_PASS,
            },
            low_pass: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_LOW_PASS,
            },
            noise_reduction: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_NOISE_REDUCTION,
            },
            de_esser: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_FILTER_DE_ESSER,
            },
            stereo_width: FilterValue {
                enabled: false,
                value: DEFAULT_AUDIO_VOLUME,
            },
        }
    }
}
