//! Shared conversion, probing, and event payload types.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_MAX_CONCURRENCY: usize = 2;
pub const VOLUME_EPSILON: f64 = 0.01;

/// A persisted filter parameter that preserves its draft value while disabled.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct FilterValue<T> {
    /// Whether the filter parameter participates in the generated `FFmpeg` chain.
    pub enabled: bool,
    /// The UI-domain value. Core maps it to `FFmpeg` units during chain building.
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

/// Shared low/medium/high strength selector for choice-based filters.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum FilterStrength {
    /// Lowest processing amount.
    Low,
    /// Balanced default processing amount.
    #[default]
    Medium,
    /// Highest processing amount.
    High,
}

/// Deinterlace behavior for video sources.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DeinterlaceMode {
    /// Do not emit a deinterlace filter.
    #[default]
    Off,
    /// Deinterlace frames marked as interlaced.
    Auto,
    /// Deinterlace all frames.
    On,
}

/// Denoise algorithm selector for video and image sources.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DenoiseMode {
    /// Fast 3D spatiotemporal denoiser (`hqdn3d`).
    #[default]
    Standard,
    /// Adaptive temporal averaging denoiser (`atadenoise`, video only).
    Temporal,
    /// High-quality non-local means denoiser (`nlmeans`).
    HighQuality,
}

/// Sharpening algorithm selector for video and image sources.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum SharpenMode {
    /// Unsharp mask (`unsharp`).
    #[default]
    Standard,
    /// Contrast adaptive sharpening (`cas`).
    Adaptive,
}

/// Integrated loudness target preset for EBU R128 normalization.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum LoudnormPreset {
    /// Streaming/web target (-14 LUFS).
    Web14,
    /// Standard media target (-16 LUFS).
    #[default]
    Standard16,
    /// Broadcast EBU R128 target (-23 LUFS).
    Broadcast23,
}

impl LoudnormPreset {
    /// Returns the integrated loudness target in LUFS.
    #[must_use]
    pub const fn lufs(self) -> i32 {
        match self {
            Self::Web14 => -14,
            Self::Standard16 => -16,
            Self::Broadcast23 => -23,
        }
    }
}

/// Radial lens distortion correction parameters (`-100..=100` mapped to `-1.0..=1.0`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LensCorrectionConfig {
    /// Whether lens correction participates in the generated `FFmpeg` chain.
    pub enabled: bool,
    /// Quadratic distortion coefficient in UI units (`-100..=100`).
    pub k1: i32,
    /// Double-quadratic distortion coefficient in UI units (`-100..=100`).
    pub k2: i32,
}

/// Logo/watermark removal region in post-crop pixel coordinates.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DelogoConfig {
    /// Whether logo removal is active.
    pub enabled: bool,
    /// Left coordinate in pixels (`>= 1`).
    pub x: u32,
    /// Top coordinate in pixels (`>= 1`).
    pub y: u32,
    /// Region width in pixels (`>= 1`).
    pub width: u32,
    /// Region height in pixels (`>= 1`).
    pub height: u32,
}

impl Default for DelogoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            x: 16,
            y: 16,
            width: 64,
            height: 32,
        }
    }
}

/// Interpolation method used when applying a 3D `.cube` LUT.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Default, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Lut3dInterpolation {
    /// Nearest defined LUT entry.
    Nearest,
    /// Trilinear interpolation across the surrounding 8 points.
    Trilinear,
    /// Tetrahedral interpolation.
    #[default]
    Tetrahedral,
    /// Pyramid interpolation.
    Pyramid,
    /// Prism interpolation.
    Prism,
}

impl Lut3dInterpolation {
    /// Returns the `FFmpeg` `lut3d=interp=...` option value.
    #[must_use]
    pub const fn as_ffmpeg_str(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Trilinear => "trilinear",
            Self::Tetrahedral => "tetrahedral",
            Self::Pyramid => "pyramid",
            Self::Prism => "prism",
        }
    }
}

/// External 3D LUT file configuration (`.cube`).
#[derive(Debug, Serialize, Deserialize, Clone, Default, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Lut3dConfig {
    /// Whether the 3D LUT participates in the generated `FFmpeg` chain.
    pub enabled: bool,
    /// Path to the `.cube` LUT file.
    pub path: String,
    /// Interpolation method for LUT lookup.
    pub interpolation: Lut3dInterpolation,
}

/// Color adjustment filters that are emitted as one combined `FFmpeg` `eq` filter.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct VideoColorFiltersConfig {
    /// Brightness percentage in the UI range -100..100.
    pub brightness: FilterValue<i32>,
    /// Contrast percentage in the UI range 0..200.
    pub contrast: FilterValue<u32>,
    /// Saturation percentage in the UI range 0..300.
    pub saturation: FilterValue<u32>,
    /// Gamma percentage in the UI range 10..300.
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

/// Video and image filter configuration in stable UI units.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "video filter configuration mirrors persisted UI toggle fields"
)]
pub struct VideoFiltersConfig {
    /// Combined brightness/contrast/saturation/gamma adjustment group.
    pub color: VideoColorFiltersConfig,
    /// Hue rotation in degrees, -180..180.
    pub hue: FilterValue<i32>,
    /// Color temperature in Kelvin, 2000..12000.
    pub temperature: FilterValue<u32>,
    /// Sharpen amount, 0..100.
    pub sharpen: FilterValue<u32>,
    /// Sharpening algorithm selector.
    pub sharpen_mode: SharpenMode,
    /// Gaussian blur amount, 0..100.
    pub gaussian_blur: FilterValue<u32>,
    /// Reduces camera shake with the single-pass `deshake` video filter.
    pub stabilization_enabled: bool,
    /// Enables video/image denoising with the configured algorithm and strength.
    pub denoise_enabled: bool,
    /// Denoise strength preset.
    pub denoise_strength: FilterStrength,
    /// Denoise algorithm selector.
    pub denoise_mode: DenoiseMode,
    /// Deband amount, 0..100.
    pub deband: FilterValue<u32>,
    /// Deblock strength, 0..100.
    pub deblock: FilterValue<u32>,
    /// Vignette amount, 0..100.
    pub vignette: FilterValue<u32>,
    /// Enables grayscale conversion.
    pub grayscale: bool,
    /// Deinterlace mode for video sources.
    pub deinterlace: DeinterlaceMode,
    /// Enables inverse telecine (`fieldmatch,decimate`) for video sources.
    pub detelecine_enabled: bool,
    /// Radial lens distortion correction parameters.
    pub lens_correction: LensCorrectionConfig,
    /// Logo/watermark removal region.
    pub delogo: DelogoConfig,
    /// Video fade-in duration in tenths of a second (`1..=300`, `0.1s..=30.0s`).
    pub fade_in_tenths: FilterValue<u32>,
    /// Video fade-out duration in tenths of a second (`1..=300`, `0.1s..=30.0s`).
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
                value: 6500,
            },
            sharpen: FilterValue {
                enabled: false,
                value: 25,
            },
            sharpen_mode: SharpenMode::Standard,
            gaussian_blur: FilterValue {
                enabled: false,
                value: 20,
            },
            stabilization_enabled: false,
            denoise_enabled: false,
            denoise_strength: FilterStrength::Medium,
            denoise_mode: DenoiseMode::Standard,
            deband: FilterValue {
                enabled: false,
                value: 25,
            },
            deblock: FilterValue {
                enabled: false,
                value: 25,
            },
            vignette: FilterValue {
                enabled: false,
                value: 35,
            },
            grayscale: false,
            deinterlace: DeinterlaceMode::Off,
            detelecine_enabled: false,
            lens_correction: LensCorrectionConfig::default(),
            delogo: DelogoConfig::default(),
            fade_in_tenths: FilterValue {
                enabled: false,
                value: 10,
            },
            fade_out_tenths: FilterValue {
                enabled: false,
                value: 10,
            },
        }
    }
}

/// Audio filter configuration in stable UI units.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AudioFiltersConfig {
    /// Enables `acompressor` with a fixed strength preset.
    pub compressor_enabled: bool,
    /// Compressor strength preset.
    pub compressor_strength: FilterStrength,
    /// Integrated loudness target preset for EBU R128 normalization.
    pub loudnorm_preset: LoudnormPreset,
    /// Enables dynamic audio normalization (`dynaudnorm`).
    pub dynamic_normalize_enabled: bool,
    /// Dynamic audio normalization strength preset.
    pub dynamic_normalize_strength: FilterStrength,
    /// Silence removal threshold in dBFS (`-80..=-10`).
    pub silence_remove: FilterValue<i32>,
    /// Impulsive click removal sensitivity (`0..=100`).
    pub de_click: FilterValue<u32>,
    /// Audio fade-in duration in tenths of a second (`1..=300`, `0.1s..=30.0s`).
    pub fade_in_tenths: FilterValue<u32>,
    /// Audio fade-out duration in tenths of a second (`1..=300`, `0.1s..=30.0s`).
    pub fade_out_tenths: FilterValue<u32>,
    /// Limiter ceiling in dB, -12..0.
    pub limiter: FilterValue<i32>,
    /// Bass gain in dB, -20..20.
    pub bass: FilterValue<i32>,
    /// Treble gain in dB, -20..20.
    pub treble: FilterValue<i32>,
    /// High-pass cutoff in Hz, 20..2000.
    pub high_pass: FilterValue<u32>,
    /// Low-pass cutoff in Hz, 1000..20000.
    pub low_pass: FilterValue<u32>,
    /// FFT noise reduction amount in dB, 1..30.
    pub noise_reduction: FilterValue<u32>,
    /// De-esser intensity, 0..100.
    pub de_esser: FilterValue<u32>,
    /// Stereo side width, 0..200.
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
                value: -50,
            },
            de_click: FilterValue {
                enabled: false,
                value: 50,
            },
            fade_in_tenths: FilterValue {
                enabled: false,
                value: 10,
            },
            fade_out_tenths: FilterValue {
                enabled: false,
                value: 10,
            },
            limiter: FilterValue {
                enabled: false,
                value: -1,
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
                value: 80,
            },
            low_pass: FilterValue {
                enabled: false,
                value: 16_000,
            },
            noise_reduction: FilterValue {
                enabled: false,
                value: 12,
            },
            de_esser: FilterValue {
                enabled: false,
                value: 35,
            },
            stereo_width: FilterValue {
                enabled: false,
                value: 100,
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    pub index: u32,
    pub codec: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codec_tag: Option<u32>,
    pub channels: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_layout: Option<String>,
    pub language: Option<String>,
    pub label: Option<String>,
    /// Genuine title/name metadata, without the display label's handler fallback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata_title: Option<String>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bitrate_kbps: Option<f64>,
    pub sample_rate: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub index: u32,
    pub codec: String,
    pub language: Option<String>,
    pub label: Option<String>,
}

/// Explicit edits for a source audio stream. Missing fields inherit. An empty
/// language or title removes that tag. Text is exported only in Preserve mode.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Eq, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AudioTrackOverride {
    /// Requested output Hz when audio is re-encoded; absent uses automatic negotiation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_rate: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_default: Option<bool>,
}

/// A sidecar subtitle file that should remain selectable in the exported media.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalSubtitleTrack {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub is_forced: bool,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProbeMetadata {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::aspect::deserialize_optional_sample_aspect_ratio"
    )]
    pub sample_aspect_ratio: Option<crate::aspect::SampleAspectRatio>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_timing: Option<crate::source_timing::SourceTiming>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_format: Option<String>,
    #[serde(default = "default_media_kind")]
    pub media_kind: String,
    pub duration: Option<String>,
    pub bitrate: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub resolution: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame_rate: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video_bitrate_kbps: Option<f64>,
    pub audio_tracks: Vec<AudioTrack>,
    pub subtitle_tracks: Vec<SubtitleTrack>,
    #[serde(default)]
    pub tags: Option<FfprobeTags>,
    pub pixel_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_depth: Option<u8>,
    pub color_space: Option<String>,
    pub color_range: Option<String>,
    pub color_primaries: Option<String>,
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_stream_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport_stream: Option<TransportStreamMetadata>,
}

/// Program-level metadata exposed by MPEG-TS/M2TS sources.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransportStreamMetadata {
    pub packet_size: Option<u16>,
    pub program_id: Option<u32>,
    pub service_name: Option<String>,
    pub service_provider: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "conversion config mirrors UI toggles and serialized API fields"
)]
pub struct ConversionConfig {
    #[serde(default = "default_processing_mode")]
    pub processing_mode: String,
    pub container: String,
    pub video_codec: String,
    pub video_bitrate_mode: String,
    pub video_bitrate: String,
    #[serde(default)]
    pub video_two_pass: bool,
    pub audio_codec: String,
    pub audio_bitrate: String,
    #[serde(default = "default_audio_bitrate_mode")]
    pub audio_bitrate_mode: String,
    #[serde(default = "default_opus_vbr")]
    pub opus_vbr: bool,
    #[serde(default = "default_audio_quality")]
    pub audio_quality: String,
    pub audio_channels: String,
    #[serde(default = "default_audio_volume")]
    pub audio_volume: f64,
    #[serde(default)]
    pub audio_normalize: bool,
    #[serde(default)]
    pub video_filters: VideoFiltersConfig,
    #[serde(default)]
    pub audio_filters: AudioFiltersConfig,
    pub selected_audio_tracks: Vec<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub audio_track_overrides: BTreeMap<u32, AudioTrackOverride>,
    pub selected_subtitle_tracks: Vec<u32>,
    #[serde(default)]
    pub external_subtitle_tracks: Vec<ExternalSubtitleTrack>,
    pub subtitle_burn_path: Option<String>,
    #[serde(default)]
    pub subtitle_font_name: Option<String>,
    #[serde(default)]
    pub subtitle_font_size: Option<String>,
    #[serde(default)]
    pub subtitle_font_color: Option<String>,
    #[serde(default)]
    pub subtitle_outline_color: Option<String>,
    #[serde(default)]
    pub subtitle_position: Option<String>,
    pub resolution: String,
    pub custom_width: Option<String>,
    pub custom_height: Option<String>,
    pub scaling_algorithm: String,
    pub fps: String,
    pub crf: u8,
    #[serde(default = "default_quality")]
    pub quality: u32,
    pub preset: String,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    #[serde(default)]
    pub metadata: MetadataConfig,
    #[serde(default = "default_rotation")]
    pub rotation: String,
    #[serde(default)]
    pub flip_horizontal: bool,
    #[serde(default)]
    pub flip_vertical: bool,
    #[serde(default)]
    pub crop: Option<CropConfig>,
    #[serde(default)]
    pub overlay: Option<OverlayConfig>,
    #[serde(default)]
    pub lut3d: Option<Lut3dConfig>,
    #[serde(default = "default_speed")]
    pub speed: FilterValue<u32>,
    #[serde(default)]
    pub nvenc_spatial_aq: bool,
    #[serde(default)]
    pub nvenc_temporal_aq: bool,
    #[serde(default)]
    pub videotoolbox_allow_sw: bool,
    #[serde(default = "default_hw_decode")]
    pub hw_decode: bool,
    #[serde(default = "default_pixel_format")]
    pub pixel_format: String,
    #[serde(default = "default_image_jpeg_quality")]
    pub image_jpeg_quality: u32,
    #[serde(default = "default_image_jpeg_huffman")]
    pub image_jpeg_huffman: String,
    #[serde(default = "default_image_jxl_lossless")]
    pub image_jxl_lossless: bool,
    #[serde(default)]
    pub image_webp_lossless: bool,
    #[serde(default = "default_image_webp_quality")]
    pub image_webp_quality: u32,
    #[serde(default = "default_image_webp_compression")]
    pub image_webp_compression: u32,
    #[serde(default = "default_image_webp_preset")]
    pub image_webp_preset: String,
    #[serde(default = "default_image_png_compression")]
    pub image_png_compression: u32,
    #[serde(default = "default_image_png_prediction")]
    pub image_png_prediction: String,
    #[serde(default = "default_image_tiff_compression")]
    pub image_tiff_compression: String,
    #[serde(default = "default_gif_colors")]
    pub gif_colors: u16,
    #[serde(default = "default_gif_dither")]
    pub gif_dither: String,
    #[serde(default = "default_gif_loop")]
    pub gif_loop: u16,
}

impl ConversionConfig {
    /// Whether the selected video stream is passed through as encoded packets.
    #[must_use]
    pub fn copies_video(&self) -> bool {
        matches!(self.processing_mode.trim(), "copy" | "copyVideo")
    }

    /// Whether every selected audio stream is passed through as encoded packets.
    #[must_use]
    pub fn copies_audio(&self) -> bool {
        matches!(self.processing_mode.trim(), "copy" | "copyAudio")
    }

    pub fn set_video_copy(&mut self, copy: bool) {
        self.set_stream_modes(copy, self.copies_audio());
    }

    pub fn set_audio_copy(&mut self, copy: bool) {
        self.set_stream_modes(self.copies_video(), copy);
    }

    fn set_stream_modes(&mut self, video_copy: bool, audio_copy: bool) {
        let mode = match (video_copy, audio_copy) {
            (false, false) => "reencode",
            (true, true) => "copy",
            (true, false) => "copyVideo",
            (false, true) => "copyAudio",
        };
        mode.clone_into(&mut self.processing_mode);
    }
}

fn default_rotation() -> String {
    "0".to_string()
}

fn default_media_kind() -> String {
    "video".to_string()
}

fn default_processing_mode() -> String {
    "reencode".to_string()
}

const fn default_quality() -> u32 {
    50
}

const fn default_audio_volume() -> f64 {
    100.0
}

fn default_audio_bitrate_mode() -> String {
    "bitrate".to_string()
}

const fn default_opus_vbr() -> bool {
    true
}

fn default_audio_quality() -> String {
    "4".to_string()
}

const fn default_hw_decode() -> bool {
    false
}

fn default_pixel_format() -> String {
    "auto".to_string()
}

const fn default_image_jpeg_quality() -> u32 {
    85
}

fn default_image_jpeg_huffman() -> String {
    "optimal".to_string()
}

const fn default_image_jxl_lossless() -> bool {
    true
}

const fn default_image_webp_quality() -> u32 {
    75
}

const fn default_image_webp_compression() -> u32 {
    4
}

fn default_image_webp_preset() -> String {
    "default".to_string()
}

const fn default_image_png_compression() -> u32 {
    9
}

fn default_image_png_prediction() -> String {
    "paeth".to_string()
}

fn default_image_tiff_compression() -> String {
    "packbits".to_string()
}

pub const MIN_GIF_COLORS: u16 = 3;

const fn default_gif_colors() -> u16 {
    256
}

fn default_gif_dither() -> String {
    "sierra2_4a".to_string()
}

const fn default_gif_loop() -> u16 {
    0
}

const fn default_speed() -> FilterValue<u32> {
    FilterValue {
        enabled: false,
        value: 100,
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CropConfig {
    pub enabled: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct OverlayConfig {
    pub enabled: bool,
    pub path: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub opacity: f64,
    pub anchor: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct MetadataConfig {
    pub mode: MetadataMode,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub comment: Option<String>,
    #[serde(default)]
    pub service_name: Option<String>,
    #[serde(default)]
    pub service_provider: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum MetadataMode {
    #[default]
    Preserve,
    Clean,
    Replace,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct EncodingStats {
    pub frame: Option<u64>,
    pub fps: Option<f64>,
    pub size_bytes: Option<u64>,
    pub bitrate_kbps: Option<f64>,
    pub speed: Option<f64>,
    pub media_seconds: f64,
    pub elapsed_seconds: f64,
    pub eta_seconds: Option<f64>,
    pub duration_seconds: Option<f64>,
    pub pass: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProgressPayload {
    pub id: String,
    pub progress: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<EncodingStats>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StartedPayload {
    pub id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CancelledPayload {
    pub id: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CompletedPayload {
    pub id: String,
    pub output_path: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ErrorPayload {
    pub id: String,
    pub error: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct LogPayload {
    pub id: String,
    pub line: String,
}

#[derive(Deserialize)]
pub struct FfprobeOutput {
    pub streams: Vec<FfprobeStream>,
    pub format: FfprobeFormat,
    #[serde(default)]
    pub programs: Vec<FfprobeProgram>,
}

#[derive(Deserialize)]
pub struct FfprobeProgram {
    pub program_id: Option<u32>,
    #[serde(default)]
    pub streams: Vec<FfprobeStream>,
    pub tags: Option<FfprobeTags>,
}

#[derive(Deserialize)]
pub struct FfprobeStream {
    #[serde(default)]
    pub disposition: FfprobeDisposition,
    pub sample_aspect_ratio: Option<String>,
    pub index: u32,
    pub codec_type: String,
    pub codec_name: Option<String>,
    pub codec_tag: Option<String>,
    pub time_base: Option<String>,
    pub start_pts: Option<i64>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub channels: Option<i32>,
    pub bit_rate: Option<String>,
    pub avg_frame_rate: Option<String>,
    pub channel_layout: Option<String>,
    pub tags: Option<FfprobeTags>,
    pub pix_fmt: Option<String>,
    pub component_depth: Option<u8>,
    pub color_space: Option<String>,
    pub color_range: Option<String>,
    pub color_primaries: Option<String>,
    pub profile: Option<String>,
    pub sample_rate: Option<String>,
    pub ts_packetsize: Option<String>,
    #[serde(default)]
    pub side_data_list: Vec<FfprobeSideData>,
}

#[derive(Default, Deserialize)]
pub struct FfprobeDisposition {
    #[serde(default)]
    pub default: i32,
}

#[derive(Deserialize)]
pub struct FfprobeSideData {
    pub rotation: Option<f64>,
}

#[derive(Deserialize)]
pub struct FfprobeFormat {
    pub format_name: Option<String>,
    pub start_time: Option<String>,
    pub duration: Option<String>,
    pub bit_rate: Option<String>,
    pub tags: Option<FfprobeTags>,
    pub ts_packetsize: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct FfprobeTags {
    #[serde(alias = "TITLE")]
    pub title: Option<String>,
    pub name: Option<String>,
    #[serde(alias = "ARTIST")]
    pub artist: Option<String>,
    #[serde(alias = "ALBUM")]
    pub album: Option<String>,
    #[serde(alias = "GENRE")]
    pub genre: Option<String>,
    #[serde(alias = "DATE")]
    pub date: Option<String>,
    #[serde(rename = "creation_time")]
    pub creation_time: Option<String>,
    pub language: Option<String>,
    pub handler_name: Option<String>,
    #[serde(alias = "COMMENT")]
    pub comment: Option<String>,
    #[serde(rename = "DESCRIPTION")]
    pub description_upper: Option<String>,
    pub service_name: Option<String>,
    pub service_provider: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConversionTask {
    pub id: String,
    pub file_path: String,
    pub output_directory: String,
    pub output_name: Option<String>,
    pub config: ConversionConfig,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn minimal_config_json() -> serde_json::Value {
        json!({
            "container": "mp4",
            "videoCodec": "libx264",
            "videoBitrateMode": "crf",
            "videoBitrate": "5000",
            "audioCodec": "aac",
            "audioBitrate": "128",
            "audioChannels": "original",
            "selectedAudioTracks": [1],
            "selectedSubtitleTracks": [],
            "subtitleBurnPath": null,
            "resolution": "original",
            "customWidth": null,
            "customHeight": null,
            "scalingAlgorithm": "bicubic",
            "fps": "original",
            "crf": 23,
            "preset": "medium",
            "startTime": null,
            "endTime": null
        })
    }

    #[test]
    fn conversion_config_deserializes_legacy_boundary_defaults() {
        let config: ConversionConfig = serde_json::from_value(minimal_config_json()).unwrap();

        assert_eq!(config.processing_mode, "reencode");
        assert_eq!(config.audio_bitrate_mode, "bitrate");
        assert!(config.opus_vbr);
        assert_eq!(config.audio_quality, "4");
        assert!((config.audio_volume - 100.0).abs() < f64::EPSILON);
        assert_eq!(config.quality, 50);
        assert_eq!(config.rotation, "0");
        assert_eq!(config.pixel_format, "auto");
        assert_eq!(config.image_jpeg_quality, 85);
        assert_eq!(config.image_jpeg_huffman, "optimal");
        assert!(!config.image_webp_lossless);
        assert_eq!(config.image_webp_quality, 75);
        assert_eq!(config.image_webp_compression, 4);
        assert_eq!(config.image_webp_preset, "default");
        assert_eq!(config.image_png_compression, 9);
        assert_eq!(config.image_png_prediction, "paeth");
        assert_eq!(config.image_tiff_compression, "packbits");
        assert_eq!(config.gif_colors, 256);
        assert_eq!(config.gif_dither, "sierra2_4a");
        assert_eq!(config.gif_loop, 0);
        assert_eq!(config.metadata.mode, MetadataMode::Preserve);
        assert!(config.external_subtitle_tracks.is_empty());
        assert_eq!(config.metadata.service_name, None);
        assert_eq!(config.metadata.service_provider, None);
        assert_eq!(config.lut3d, None);
        assert_eq!(
            config.speed,
            FilterValue {
                enabled: false,
                value: 100
            }
        );
        assert_eq!(config.video_filters, VideoFiltersConfig::default());
        assert_eq!(config.audio_filters, AudioFiltersConfig::default());
    }

    #[test]
    fn new_filter_configs_deserialize_legacy_empty_json_with_expected_defaults() {
        let video: VideoFiltersConfig = serde_json::from_value(json!({})).unwrap();
        assert_eq!(video, VideoFiltersConfig::default());
        assert_eq!(video.sharpen_mode, SharpenMode::Standard);
        assert_eq!(video.denoise_mode, DenoiseMode::Standard);
        assert_eq!(
            video.deblock,
            FilterValue {
                enabled: false,
                value: 25
            }
        );
        assert!(!video.detelecine_enabled);
        assert_eq!(
            video.lens_correction,
            LensCorrectionConfig {
                enabled: false,
                k1: 0,
                k2: 0
            }
        );
        assert_eq!(
            video.delogo,
            DelogoConfig {
                enabled: false,
                x: 16,
                y: 16,
                width: 64,
                height: 32
            }
        );
        assert_eq!(
            video.fade_in_tenths,
            FilterValue {
                enabled: false,
                value: 10
            }
        );
        assert_eq!(
            video.fade_out_tenths,
            FilterValue {
                enabled: false,
                value: 10
            }
        );

        let audio: AudioFiltersConfig = serde_json::from_value(json!({})).unwrap();
        assert_eq!(audio, AudioFiltersConfig::default());
        assert_eq!(audio.loudnorm_preset, LoudnormPreset::Standard16);
        assert!(!audio.dynamic_normalize_enabled);
        assert_eq!(audio.dynamic_normalize_strength, FilterStrength::Medium);
        assert_eq!(
            audio.silence_remove,
            FilterValue {
                enabled: false,
                value: -50
            }
        );
        assert_eq!(
            audio.de_click,
            FilterValue {
                enabled: false,
                value: 50
            }
        );
        assert_eq!(
            audio.fade_in_tenths,
            FilterValue {
                enabled: false,
                value: 10
            }
        );
        assert_eq!(
            audio.fade_out_tenths,
            FilterValue {
                enabled: false,
                value: 10
            }
        );

        let lens: LensCorrectionConfig = serde_json::from_value(json!({})).unwrap();
        assert_eq!(lens, LensCorrectionConfig::default());

        let delogo: DelogoConfig = serde_json::from_value(json!({})).unwrap();
        assert_eq!(delogo, DelogoConfig::default());

        let lut: Lut3dConfig = serde_json::from_value(json!({})).unwrap();
        assert_eq!(lut, Lut3dConfig::default());
        assert_eq!(lut.interpolation, Lut3dInterpolation::Tetrahedral);
    }

    #[test]
    fn new_filter_enums_and_configs_round_trip_in_camel_case() {
        assert_eq!(LoudnormPreset::Web14.lufs(), -14);
        assert_eq!(LoudnormPreset::Standard16.lufs(), -16);
        assert_eq!(LoudnormPreset::Broadcast23.lufs(), -23);

        for (interp, expected_str, expected_json) in [
            (Lut3dInterpolation::Nearest, "nearest", "nearest"),
            (Lut3dInterpolation::Trilinear, "trilinear", "trilinear"),
            (
                Lut3dInterpolation::Tetrahedral,
                "tetrahedral",
                "tetrahedral",
            ),
            (Lut3dInterpolation::Pyramid, "pyramid", "pyramid"),
            (Lut3dInterpolation::Prism, "prism", "prism"),
        ] {
            assert_eq!(interp.as_ffmpeg_str(), expected_str);
            let encoded = serde_json::to_value(interp).unwrap();
            assert_eq!(encoded, expected_json);
            let restored: Lut3dInterpolation = serde_json::from_value(encoded).unwrap();
            assert_eq!(restored, interp);
        }

        let mut config: ConversionConfig = serde_json::from_value(minimal_config_json()).unwrap();
        config.video_filters = VideoFiltersConfig {
            sharpen_mode: SharpenMode::Adaptive,
            denoise_mode: DenoiseMode::HighQuality,
            deblock: FilterValue {
                enabled: true,
                value: 60,
            },
            detelecine_enabled: true,
            lens_correction: LensCorrectionConfig {
                enabled: true,
                k1: -25,
                k2: 15,
            },
            delogo: DelogoConfig {
                enabled: true,
                x: 40,
                y: 20,
                width: 120,
                height: 48,
            },
            fade_in_tenths: FilterValue {
                enabled: true,
                value: 15,
            },
            fade_out_tenths: FilterValue {
                enabled: true,
                value: 25,
            },
            ..VideoFiltersConfig::default()
        };
        config.audio_filters = AudioFiltersConfig {
            loudnorm_preset: LoudnormPreset::Broadcast23,
            dynamic_normalize_enabled: true,
            dynamic_normalize_strength: FilterStrength::High,
            silence_remove: FilterValue {
                enabled: true,
                value: -42,
            },
            de_click: FilterValue {
                enabled: true,
                value: 80,
            },
            fade_in_tenths: FilterValue {
                enabled: true,
                value: 5,
            },
            fade_out_tenths: FilterValue {
                enabled: true,
                value: 30,
            },
            ..AudioFiltersConfig::default()
        };
        config.lut3d = Some(Lut3dConfig {
            enabled: true,
            path: "/luts/cinema.cube".to_string(),
            interpolation: Lut3dInterpolation::Prism,
        });
        config.speed = FilterValue {
            enabled: true,
            value: 175,
        };

        let encoded = serde_json::to_value(&config).unwrap();
        assert_eq!(encoded["videoFilters"]["sharpenMode"], "adaptive");
        assert_eq!(encoded["videoFilters"]["denoiseMode"], "highQuality");
        assert_eq!(encoded["videoFilters"]["detelecineEnabled"], true);
        assert_eq!(encoded["audioFilters"]["loudnormPreset"], "broadcast23");
        assert_eq!(encoded["audioFilters"]["dynamicNormalizeEnabled"], true);
        assert_eq!(encoded["lut3d"]["interpolation"], "prism");
        assert_eq!(encoded["speed"]["value"], 175);

        let restored: ConversionConfig = serde_json::from_value(encoded).unwrap();
        assert_eq!(restored.video_filters, config.video_filters);
        assert_eq!(restored.audio_filters, config.audio_filters);
        assert_eq!(restored.lut3d, config.lut3d);
        assert_eq!(restored.speed, config.speed);
    }

    #[test]
    fn stream_modes_round_trip_and_changing_one_preserves_the_other() {
        for (video, audio, saved) in [
            (false, false, "reencode"),
            (true, true, "copy"),
            (false, true, "copyAudio"),
            (true, false, "copyVideo"),
        ] {
            let mut config: ConversionConfig =
                serde_json::from_value(minimal_config_json()).unwrap();
            config.set_video_copy(video);
            config.set_audio_copy(audio);
            let json = serde_json::to_value(&config).unwrap();
            assert_eq!(json["processingMode"], saved);
            let mut restored: ConversionConfig = serde_json::from_value(json).unwrap();
            assert_eq!(
                (restored.copies_video(), restored.copies_audio()),
                (video, audio)
            );
            restored.set_audio_copy(!audio);
            assert_eq!(restored.copies_video(), video);
            restored.set_video_copy(!video);
            assert_eq!(restored.copies_audio(), !audio);
        }
    }

    #[test]
    fn conversion_config_serializes_camel_case_fields() {
        let config: ConversionConfig = serde_json::from_value(minimal_config_json()).unwrap();
        let serialized = serde_json::to_value(config).unwrap();

        assert_eq!(serialized["processingMode"], "reencode");
        assert_eq!(serialized["audioBitrateMode"], "bitrate");
        assert_eq!(serialized["opusVbr"], true);
        assert_eq!(serialized["imageJpegQuality"], 85);
        assert_eq!(serialized["imageWebpPreset"], "default");
        assert_eq!(serialized["imagePngPrediction"], "paeth");
        assert_eq!(serialized["metadata"]["mode"], "preserve");
        assert_eq!(serialized["externalSubtitleTracks"], json!([]));
        assert!(serialized.get("processing_mode").is_none());
    }

    #[test]
    fn opus_vbr_explicit_values_roundtrip() {
        for opus_vbr in [false, true] {
            let mut json = minimal_config_json();
            json["opusVbr"] = json!(opus_vbr);
            let config: ConversionConfig = serde_json::from_value(json).unwrap();
            assert_eq!(config.opus_vbr, opus_vbr);
            let encoded = serde_json::to_value(config).unwrap();
            assert_eq!(encoded["opusVbr"], opus_vbr);
            let restored: ConversionConfig = serde_json::from_value(encoded).unwrap();
            assert_eq!(restored.opus_vbr, opus_vbr);
        }
    }

    #[test]
    fn transport_service_metadata_serializes_additively() {
        let mut config: ConversionConfig = serde_json::from_value(minimal_config_json()).unwrap();
        config.container = "m2ts".to_string();
        config.metadata.service_name = Some("Frame Service".to_string());
        config.metadata.service_provider = Some("Frame".to_string());

        let serialized = serde_json::to_value(&config).unwrap();
        let restored: ConversionConfig = serde_json::from_value(serialized.clone()).unwrap();

        assert_eq!(serialized["container"], "m2ts");
        assert_eq!(serialized["metadata"]["serviceName"], "Frame Service");
        assert_eq!(serialized["metadata"]["serviceProvider"], "Frame");
        assert_eq!(restored.container, "m2ts");
        assert_eq!(
            restored.metadata.service_name.as_deref(),
            Some("Frame Service")
        );
    }

    #[test]
    fn probe_metadata_defaults_to_video_kind() {
        let metadata: ProbeMetadata = serde_json::from_value(json!({
            "audioTracks": [],
            "subtitleTracks": []
        }))
        .unwrap();

        assert_eq!(metadata.media_kind, "video");
    }

    #[test]
    fn optional_copy_source_facts_round_trip_without_breaking_old_metadata() {
        let old = json!({
            "audioTracks": [{"index":1,"codec":"adpcm_swf","channels":"1"}],
            "subtitleTracks": []
        });
        let mut metadata: ProbeMetadata = serde_json::from_value(old).unwrap();
        assert!(metadata.source_format.is_none());
        assert!(metadata.audio_tracks[0].codec_tag.is_none());
        metadata.source_format = Some("mov,mp4,m4a,3gp,3g2,mj2".into());
        metadata.audio_tracks[0].codec_tag = Some(0x4653_736d);
        let value = serde_json::to_value(&metadata).unwrap();
        assert_eq!(value["audioTracks"][0]["codecTag"], 0x4653_736d_u32);
        let restored: ProbeMetadata = serde_json::from_value(value).unwrap();
        assert_eq!(restored.source_format, metadata.source_format);
        assert_eq!(restored.audio_tracks[0].codec_tag, Some(0x4653_736d));
    }

    #[test]
    fn audio_metadata_title_preserves_empty_and_does_not_infer_old_labels() {
        let old = json!({"index":1,"codec":"aac","channels":"2","label":"SoundHandler"});
        let mut track: AudioTrack = serde_json::from_value(old).unwrap();
        assert!(track.metadata_title.is_none());
        let absent = serde_json::to_value(&track).unwrap();
        assert!(absent.get("metadataTitle").is_none());
        for value in ["", " ", "Żółć = commentary"] {
            track.metadata_title = Some(value.into());
            let serialized = serde_json::to_value(&track).unwrap();
            assert_eq!(serialized["metadataTitle"], value);
            let restored: AudioTrack = serde_json::from_value(serialized).unwrap();
            assert_eq!(restored.metadata_title.as_deref(), Some(value));
            assert_eq!(restored.label.as_deref(), Some("SoundHandler"));
        }
    }

    #[test]
    fn ffprobe_tags_accept_uppercase_aliases() {
        let tags: FfprobeTags = serde_json::from_value(json!({
            "TITLE": "Clip",
            "ARTIST": "Frame",
            "DESCRIPTION": "Demo"
        }))
        .unwrap();

        assert_eq!(tags.title.as_deref(), Some("Clip"));
        assert_eq!(tags.artist.as_deref(), Some("Frame"));
        assert_eq!(tags.description_upper.as_deref(), Some("Demo"));
    }
}
