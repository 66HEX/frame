use crate::settings::model::{
    AudioFiltersConfig, ConversionConfig, DeinterlaceMode, DelogoConfig, DenoiseMode,
    FilterStrength, FilterValue, LensCorrectionConfig, LoudnormPreset, Lut3dConfig,
    Lut3dInterpolation, SharpenMode, SourceMetadata, VideoFiltersConfig,
};
use crate::settings::updates::{normalize_delogo_config, post_crop_frame_dimensions};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VideoScalarFilter {
    Brightness,
    Contrast,
    Saturation,
    Gamma,
    Hue,
    Temperature,
    Sharpen,
    GaussianBlur,
    Deband,
    Deblock,
    Vignette,
    FadeInTenths,
    FadeOutTenths,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AudioScalarFilter {
    Limiter,
    Bass,
    Treble,
    HighPass,
    LowPass,
    NoiseReduction,
    DeEsser,
    StereoWidth,
    SilenceRemove,
    DeClick,
    FadeInTenths,
    FadeOutTenths,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PassFilterEdited {
    HighPass,
    LowPass,
}

pub fn apply_video_scalar_filter(
    config: &mut ConversionConfig,
    filter: VideoScalarFilter,
    enabled: bool,
    value: i32,
) -> bool {
    let before = config.video_filters;
    match filter {
        VideoScalarFilter::Brightness => {
            apply_i32(
                &mut config.video_filters.color.brightness,
                enabled,
                value,
                -100,
                100,
            );
        }
        VideoScalarFilter::Contrast => {
            apply_u32(
                &mut config.video_filters.color.contrast,
                enabled,
                value,
                0,
                200,
            );
        }
        VideoScalarFilter::Saturation => {
            apply_u32(
                &mut config.video_filters.color.saturation,
                enabled,
                value,
                0,
                300,
            );
        }
        VideoScalarFilter::Gamma => {
            apply_u32(
                &mut config.video_filters.color.gamma,
                enabled,
                value,
                10,
                300,
            );
        }
        VideoScalarFilter::Hue => {
            apply_i32(&mut config.video_filters.hue, enabled, value, -180, 180);
        }
        VideoScalarFilter::Temperature => {
            apply_u32(
                &mut config.video_filters.temperature,
                enabled,
                value,
                2000,
                12_000,
            );
        }
        VideoScalarFilter::Sharpen => {
            apply_u32(&mut config.video_filters.sharpen, enabled, value, 0, 100);
        }
        VideoScalarFilter::GaussianBlur => {
            apply_u32(
                &mut config.video_filters.gaussian_blur,
                enabled,
                value,
                0,
                100,
            );
        }
        VideoScalarFilter::Deband => {
            apply_u32(&mut config.video_filters.deband, enabled, value, 0, 100);
        }
        VideoScalarFilter::Deblock => {
            apply_u32(&mut config.video_filters.deblock, enabled, value, 0, 100);
        }
        VideoScalarFilter::Vignette => {
            apply_u32(&mut config.video_filters.vignette, enabled, value, 0, 100);
        }
        VideoScalarFilter::FadeInTenths => {
            apply_u32(
                &mut config.video_filters.fade_in_tenths,
                enabled,
                value,
                1,
                300,
            );
        }
        VideoScalarFilter::FadeOutTenths => {
            apply_u32(
                &mut config.video_filters.fade_out_tenths,
                enabled,
                value,
                1,
                300,
            );
        }
    }
    before != config.video_filters
}

pub fn apply_video_sharpen_mode(config: &mut ConversionConfig, mode: SharpenMode) -> bool {
    let before = config.video_filters.sharpen_mode;
    config.video_filters.sharpen_mode = mode;
    before != mode
}

pub fn apply_video_denoise(
    config: &mut ConversionConfig,
    enabled: bool,
    strength: FilterStrength,
) -> bool {
    let before = config.video_filters;
    config.video_filters.denoise_enabled = enabled;
    config.video_filters.denoise_strength = strength;
    before != config.video_filters
}

pub fn apply_video_denoise_mode(config: &mut ConversionConfig, mode: DenoiseMode) -> bool {
    let before = config.video_filters.denoise_mode;
    config.video_filters.denoise_mode = mode;
    before != mode
}

pub const fn apply_video_stabilization(config: &mut ConversionConfig, enabled: bool) -> bool {
    let before = config.video_filters.stabilization_enabled;
    config.video_filters.stabilization_enabled = enabled;
    before != enabled
}

pub const fn apply_video_grayscale(config: &mut ConversionConfig, enabled: bool) -> bool {
    let before = config.video_filters.grayscale;
    config.video_filters.grayscale = enabled;
    before != enabled
}

pub fn apply_video_deinterlace(config: &mut ConversionConfig, mode: DeinterlaceMode) -> bool {
    let before = config.video_filters;
    config.video_filters.deinterlace = mode;
    if mode == DeinterlaceMode::On {
        config.video_filters.detelecine_enabled = false;
    }
    before != config.video_filters
}

pub fn apply_video_detelecine(config: &mut ConversionConfig, enabled: bool) -> bool {
    let before = config.video_filters;
    config.video_filters.detelecine_enabled = enabled;
    if enabled && config.video_filters.deinterlace == DeinterlaceMode::On {
        config.video_filters.deinterlace = DeinterlaceMode::Off;
    }
    before != config.video_filters
}

pub fn apply_video_lens_correction(
    config: &mut ConversionConfig,
    enabled: bool,
    k1: i32,
    k2: i32,
) -> bool {
    let before = config.video_filters.lens_correction;
    config.video_filters.lens_correction = LensCorrectionConfig {
        enabled,
        k1: k1.clamp(-100, 100),
        k2: k2.clamp(-100, 100),
    };
    before != config.video_filters.lens_correction
}

pub fn apply_video_delogo(
    config: &mut ConversionConfig,
    mut delogo: DelogoConfig,
    metadata: Option<&SourceMetadata>,
) -> bool {
    let before = config.video_filters.delogo;
    let bounds = post_crop_frame_dimensions(config, metadata);
    normalize_delogo_config(&mut delogo, bounds);
    config.video_filters.delogo = delogo;
    before != config.video_filters.delogo
}

pub fn apply_lut3d(config: &mut ConversionConfig, lut3d: Option<Lut3dConfig>) -> bool {
    let next = lut3d.map(|mut lut| {
        lut.path = lut.path.trim().to_string();
        if lut.path.is_empty() {
            lut.enabled = false;
        }
        lut
    });
    if config.lut3d == next {
        return false;
    }
    config.lut3d = next;
    true
}

pub fn apply_lut3d_path(config: &mut ConversionConfig, path: Option<String>) -> bool {
    let path = path
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let next = path.map(|path| Lut3dConfig {
        enabled: true,
        path,
        interpolation: config
            .lut3d
            .as_ref()
            .map_or_else(Default::default, |lut| lut.interpolation),
    });
    if config.lut3d == next {
        return false;
    }
    config.lut3d = next;
    true
}

pub fn apply_lut3d_enabled(config: &mut ConversionConfig, enabled: bool) -> bool {
    let Some(lut) = config.lut3d.as_mut() else {
        return false;
    };
    let next_enabled = enabled && !lut.path.trim().is_empty();
    if lut.enabled == next_enabled {
        return false;
    }
    lut.enabled = next_enabled;
    true
}

pub fn apply_lut3d_interpolation(
    config: &mut ConversionConfig,
    interpolation: Lut3dInterpolation,
) -> bool {
    if let Some(lut) = config.lut3d.as_mut() {
        if lut.interpolation == interpolation {
            return false;
        }
        lut.interpolation = interpolation;
        return true;
    }
    if interpolation == Lut3dInterpolation::default() {
        return false;
    }
    config.lut3d = Some(Lut3dConfig {
        enabled: false,
        path: String::new(),
        interpolation,
    });
    true
}

pub const fn apply_speed(config: &mut ConversionConfig, enabled: bool, value: u32) -> bool {
    let clamped = if value < 25 {
        25
    } else if value > 400 {
        400
    } else {
        value
    };
    let changed = config.speed.enabled != enabled || config.speed.value != clamped;
    config.speed = FilterValue {
        enabled,
        value: clamped,
    };
    changed
}

pub fn reset_video_filters(config: &mut ConversionConfig) -> bool {
    let before = config.video_filters;
    let before_lut3d = config.lut3d.clone();
    config.video_filters = VideoFiltersConfig::default();
    config.lut3d = None;
    before != config.video_filters || before_lut3d != config.lut3d
}

pub fn apply_audio_scalar_filter(
    config: &mut ConversionConfig,
    filter: AudioScalarFilter,
    enabled: bool,
    value: i32,
) -> bool {
    let before = config.audio_filters;
    match filter {
        AudioScalarFilter::Limiter => {
            apply_i32(&mut config.audio_filters.limiter, enabled, value, -12, 0);
        }
        AudioScalarFilter::Bass => {
            apply_i32(&mut config.audio_filters.bass, enabled, value, -20, 20);
        }
        AudioScalarFilter::Treble => {
            apply_i32(&mut config.audio_filters.treble, enabled, value, -20, 20);
        }
        AudioScalarFilter::HighPass => {
            apply_u32(
                &mut config.audio_filters.high_pass,
                enabled,
                value,
                20,
                2000,
            );
            normalize_pass_gap(&mut config.audio_filters, PassFilterEdited::HighPass);
        }
        AudioScalarFilter::LowPass => {
            apply_u32(
                &mut config.audio_filters.low_pass,
                enabled,
                value,
                1000,
                20_000,
            );
            normalize_pass_gap(&mut config.audio_filters, PassFilterEdited::LowPass);
        }
        AudioScalarFilter::NoiseReduction => {
            apply_u32(
                &mut config.audio_filters.noise_reduction,
                enabled,
                value,
                1,
                30,
            );
        }
        AudioScalarFilter::DeEsser => {
            apply_u32(&mut config.audio_filters.de_esser, enabled, value, 0, 100);
        }
        AudioScalarFilter::StereoWidth => {
            apply_u32(
                &mut config.audio_filters.stereo_width,
                enabled,
                value,
                0,
                200,
            );
        }
        AudioScalarFilter::SilenceRemove => {
            apply_i32(
                &mut config.audio_filters.silence_remove,
                enabled,
                value,
                -80,
                -10,
            );
        }
        AudioScalarFilter::DeClick => {
            apply_u32(&mut config.audio_filters.de_click, enabled, value, 0, 100);
        }
        AudioScalarFilter::FadeInTenths => {
            apply_u32(
                &mut config.audio_filters.fade_in_tenths,
                enabled,
                value,
                1,
                300,
            );
        }
        AudioScalarFilter::FadeOutTenths => {
            apply_u32(
                &mut config.audio_filters.fade_out_tenths,
                enabled,
                value,
                1,
                300,
            );
        }
    }
    before != config.audio_filters
}

pub fn apply_audio_loudnorm_preset(config: &mut ConversionConfig, preset: LoudnormPreset) -> bool {
    let before = config.audio_filters.loudnorm_preset;
    config.audio_filters.loudnorm_preset = preset;
    before != preset
}

pub fn apply_audio_compressor(
    config: &mut ConversionConfig,
    enabled: bool,
    strength: FilterStrength,
) -> bool {
    let before = config.audio_filters;
    config.audio_filters.compressor_enabled = enabled;
    config.audio_filters.compressor_strength = strength;
    before != config.audio_filters
}

pub fn apply_audio_dynamic_normalize(
    config: &mut ConversionConfig,
    enabled: bool,
    strength: FilterStrength,
) -> bool {
    let before = config.audio_filters;
    config.audio_filters.dynamic_normalize_enabled = enabled;
    config.audio_filters.dynamic_normalize_strength = strength;
    before != config.audio_filters
}

pub fn reset_audio_filters(config: &mut ConversionConfig) -> bool {
    let before_filters = config.audio_filters;
    let before_volume = config.audio_volume;
    let before_normalize = config.audio_normalize;
    config.audio_filters = AudioFiltersConfig::default();
    config.audio_volume = super::model::DEFAULT_AUDIO_VOLUME;
    config.audio_normalize = false;
    before_filters != config.audio_filters
        || before_volume != config.audio_volume
        || before_normalize != config.audio_normalize
}

#[must_use]
pub fn has_active_video_filters(config: &ConversionConfig) -> bool {
    let filters = &config.video_filters;
    filters.color.brightness.enabled
        || filters.color.contrast.enabled
        || filters.color.saturation.enabled
        || filters.color.gamma.enabled
        || filters.hue.enabled
        || filters.temperature.enabled
        || filters.sharpen.enabled
        || filters.gaussian_blur.enabled
        || filters.stabilization_enabled
        || filters.denoise_enabled
        || filters.deband.enabled
        || filters.deblock.enabled
        || filters.vignette.enabled
        || filters.grayscale
        || filters.deinterlace != DeinterlaceMode::Off
        || filters.detelecine_enabled
        || filters.lens_correction.enabled
        || filters.delogo.enabled
        || filters.fade_in_tenths.enabled
        || filters.fade_out_tenths.enabled
        || config.lut3d.as_ref().is_some_and(|lut| lut.enabled)
}

#[must_use]
pub const fn is_speed_active(config: &ConversionConfig) -> bool {
    config.speed.enabled && config.speed.value != 100
}

#[must_use]
pub const fn has_active_audio_filters(config: &ConversionConfig) -> bool {
    config.audio_volume != super::model::DEFAULT_AUDIO_VOLUME
        || config.audio_normalize
        || config.audio_filters.compressor_enabled
        || config.audio_filters.dynamic_normalize_enabled
        || config.audio_filters.silence_remove.enabled
        || config.audio_filters.de_click.enabled
        || config.audio_filters.fade_in_tenths.enabled
        || config.audio_filters.fade_out_tenths.enabled
        || config.audio_filters.limiter.enabled
        || config.audio_filters.bass.enabled
        || config.audio_filters.treble.enabled
        || config.audio_filters.high_pass.enabled
        || config.audio_filters.low_pass.enabled
        || config.audio_filters.noise_reduction.enabled
        || config.audio_filters.de_esser.enabled
        || config.audio_filters.stereo_width.enabled
}

fn apply_i32(target: &mut FilterValue<i32>, enabled: bool, value: i32, min: i32, max: i32) {
    target.enabled = enabled;
    target.value = value.clamp(min, max);
}

fn apply_u32(target: &mut FilterValue<u32>, enabled: bool, value: i32, min: u32, max: u32) {
    target.enabled = enabled;
    let min_i32 = i32::try_from(min).unwrap_or(i32::MAX);
    let max_i32 = i32::try_from(max).unwrap_or(i32::MAX);
    let clamped = value.clamp(min_i32, max_i32);
    target.value = u32::try_from(clamped).unwrap_or(min);
}

fn normalize_pass_gap(filters: &mut AudioFiltersConfig, edited: PassFilterEdited) {
    const MIN_GAP: u32 = 100;

    if !filters.high_pass.enabled || !filters.low_pass.enabled {
        return;
    }

    if filters.high_pass.value + MIN_GAP <= filters.low_pass.value {
        return;
    }

    match edited {
        PassFilterEdited::HighPass => {
            filters.low_pass.value = (filters.high_pass.value + MIN_GAP).clamp(1000, 20_000);
            if filters.high_pass.value + MIN_GAP > filters.low_pass.value {
                filters.high_pass.value = filters.low_pass.value.saturating_sub(MIN_GAP).max(20);
            }
        }
        PassFilterEdited::LowPass => {
            filters.high_pass.value = filters
                .low_pass
                .value
                .saturating_sub(MIN_GAP)
                .clamp(20, 2000);
            if filters.high_pass.value + MIN_GAP > filters.low_pass.value {
                filters.low_pass.value = (filters.high_pass.value + MIN_GAP).min(20_000);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stabilization_persists_active_intent_and_reset_clears_it() {
        let mut config = ConversionConfig {
            video_filters: serde_json::from_value(
                serde_json::json!({"stabilizationEnabled": true}),
            )
            .unwrap(),
            ..Default::default()
        };
        assert!(has_active_video_filters(&config));
        assert!(!apply_video_stabilization(&mut config, true));
        let legacy: VideoFiltersConfig = serde_json::from_str("{}").unwrap();
        assert!(!legacy.stabilization_enabled);
        let saved = serde_json::to_value(&config).unwrap();
        assert_eq!(saved["videoFilters"]["stabilizationEnabled"], true);
        assert!(reset_video_filters(&mut config));
        assert!(!has_active_video_filters(&config));
    }

    #[test]
    fn stabilization_is_removed_for_still_image_sources() {
        let mut config = ConversionConfig::default();
        apply_video_stabilization(&mut config, true);
        let metadata = crate::settings::SourceMetadata {
            media_kind: Some(crate::settings::SourceKind::Image),
            ..Default::default()
        };
        crate::settings::normalize_output_config(&mut config, Some(&metadata));
        assert!(!config.video_filters.stabilization_enabled);
    }

    #[test]
    fn reset_audio_filters_preserves_audio_bitrate_mode() {
        let mut config = ConversionConfig {
            audio_bitrate_mode: "vbr".to_string(),
            opus_vbr: false,
            audio_normalize: true,
            audio_volume: 140,
            ..ConversionConfig::default()
        };

        assert!(reset_audio_filters(&mut config));

        assert_eq!(config.audio_bitrate_mode, "vbr");
        assert!(!config.opus_vbr);
    }

    #[test]
    fn high_pass_update_preserves_minimum_gap() {
        let mut config = ConversionConfig::default();
        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::LowPass,
            true,
            1000,
        ));

        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::HighPass,
            true,
            980,
        ));

        assert_eq!(config.audio_filters.low_pass.value, 1080);
    }

    #[test]
    fn legacy_json_deserializes_to_identical_defaults_and_preserves_copy_eq() {
        fn assert_copy_eq<T: Copy + Eq + PartialEq>(value: T) -> (T, T) {
            (value, value)
        }
        let vf_pair = assert_copy_eq(VideoFiltersConfig::default());
        assert_eq!(vf_pair.0, vf_pair.1);
        let af_pair = assert_copy_eq(AudioFiltersConfig::default());
        assert_eq!(af_pair.0, af_pair.1);

        let empty_config: ConversionConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(empty_config, ConversionConfig::default());

        let legacy_json = serde_json::json!({
            "container": "mkv",
            "videoCodec": "libx265",
            "videoFilters": {
                "grayscale": true,
                "sharpen": { "enabled": true, "value": 45 }
            },
            "audioFilters": {
                "compressorEnabled": true,
                "bass": { "enabled": true, "value": 4 }
            }
        });
        let parsed: ConversionConfig = serde_json::from_value(legacy_json).unwrap();
        assert_eq!(parsed.lut3d, None);
        assert_eq!(
            parsed.speed,
            FilterValue {
                enabled: false,
                value: 100
            }
        );
        assert_eq!(parsed.video_filters.sharpen_mode, SharpenMode::Standard);
        assert_eq!(parsed.video_filters.denoise_mode, DenoiseMode::Standard);
        assert_eq!(
            parsed.video_filters.deblock,
            FilterValue {
                enabled: false,
                value: 25
            }
        );
        assert!(!parsed.video_filters.detelecine_enabled);
        assert_eq!(
            parsed.video_filters.lens_correction,
            LensCorrectionConfig::default()
        );
        assert_eq!(parsed.video_filters.delogo, DelogoConfig::default());
        assert_eq!(
            parsed.video_filters.fade_in_tenths,
            FilterValue {
                enabled: false,
                value: 10
            }
        );
        assert_eq!(
            parsed.audio_filters.loudnorm_preset,
            LoudnormPreset::Standard16
        );
        assert!(!parsed.audio_filters.dynamic_normalize_enabled);
        assert_eq!(
            parsed.audio_filters.dynamic_normalize_strength,
            FilterStrength::Medium
        );
        assert_eq!(
            parsed.audio_filters.silence_remove,
            FilterValue {
                enabled: false,
                value: -50
            }
        );
        assert_eq!(
            parsed.audio_filters.de_click,
            FilterValue {
                enabled: false,
                value: 50
            }
        );
        assert_eq!(
            parsed.audio_filters.fade_out_tenths,
            FilterValue {
                enabled: false,
                value: 10
            }
        );
        assert!(parsed.video_filters.grayscale);
        assert_eq!(parsed.video_filters.sharpen.value, 45);
        assert!(parsed.audio_filters.compressor_enabled);
        assert_eq!(parsed.audio_filters.bass.value, 4);
    }

    #[test]
    fn video_filter_setters_clamp_ranges_and_reset_clears_new_fields() {
        let mut config = ConversionConfig::default();

        assert!(apply_video_scalar_filter(
            &mut config,
            VideoScalarFilter::Deblock,
            true,
            150
        ));
        assert_eq!(config.video_filters.deblock.value, 100);
        assert!(apply_video_scalar_filter(
            &mut config,
            VideoScalarFilter::Deblock,
            true,
            -10
        ));
        assert_eq!(config.video_filters.deblock.value, 0);

        assert!(apply_video_scalar_filter(
            &mut config,
            VideoScalarFilter::FadeInTenths,
            true,
            0
        ));
        assert_eq!(config.video_filters.fade_in_tenths.value, 1);
        assert!(apply_video_scalar_filter(
            &mut config,
            VideoScalarFilter::FadeOutTenths,
            true,
            999
        ));
        assert_eq!(config.video_filters.fade_out_tenths.value, 300);

        assert!(apply_video_lens_correction(&mut config, true, -250, 250));
        assert_eq!(
            config.video_filters.lens_correction,
            LensCorrectionConfig {
                enabled: true,
                k1: -100,
                k2: 100,
            }
        );

        assert!(apply_video_sharpen_mode(&mut config, SharpenMode::Adaptive));
        assert!(!apply_video_sharpen_mode(
            &mut config,
            SharpenMode::Adaptive
        ));
        assert!(apply_video_denoise_mode(
            &mut config,
            DenoiseMode::HighQuality
        ));

        assert!(apply_lut3d_path(
            &mut config,
            Some("  /tmp/film.cube ".into())
        ));
        assert!(apply_lut3d_interpolation(
            &mut config,
            Lut3dInterpolation::Pyramid
        ));
        assert_eq!(
            config.lut3d,
            Some(Lut3dConfig {
                enabled: true,
                path: "/tmp/film.cube".into(),
                interpolation: Lut3dInterpolation::Pyramid,
            })
        );
        assert!(apply_lut3d_enabled(&mut config, false));
        assert!(!config.lut3d.as_ref().unwrap().enabled);
        assert!(apply_lut3d_enabled(&mut config, true));
        assert!(has_active_video_filters(&config));

        assert!(apply_speed(&mut config, true, 10));
        assert_eq!(config.speed.value, 25);
        assert!(apply_speed(&mut config, true, 900));
        assert_eq!(config.speed.value, 400);
        assert!(is_speed_active(&config));

        assert!(reset_video_filters(&mut config));
        assert!(!has_active_video_filters(&config));
        assert_eq!(config.lut3d, None);
        assert_eq!(config.video_filters, VideoFiltersConfig::default());
    }

    #[test]
    fn audio_filter_setters_clamp_ranges_and_reset_clears_new_fields() {
        let mut config = ConversionConfig::default();

        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::SilenceRemove,
            true,
            -120
        ));
        assert_eq!(config.audio_filters.silence_remove.value, -80);
        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::SilenceRemove,
            true,
            0
        ));
        assert_eq!(config.audio_filters.silence_remove.value, -10);
        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::DeClick,
            true,
            200
        ));
        assert_eq!(config.audio_filters.de_click.value, 100);
        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::FadeInTenths,
            true,
            0
        ));
        assert_eq!(config.audio_filters.fade_in_tenths.value, 1);
        assert!(apply_audio_scalar_filter(
            &mut config,
            AudioScalarFilter::FadeOutTenths,
            true,
            500
        ));
        assert_eq!(config.audio_filters.fade_out_tenths.value, 300);
        assert!(apply_audio_loudnorm_preset(
            &mut config,
            LoudnormPreset::Web14
        ));
        assert!(apply_audio_dynamic_normalize(
            &mut config,
            true,
            FilterStrength::High
        ));
        assert!(has_active_audio_filters(&config));
        assert!(reset_audio_filters(&mut config));
        assert!(!has_active_audio_filters(&config));
        assert_eq!(config.audio_filters, AudioFiltersConfig::default());
    }

    #[test]
    fn detelecine_and_deinterlace_on_are_mutually_exclusive_while_auto_is_allowed() {
        let mut config = ConversionConfig::default();
        assert!(apply_video_deinterlace(&mut config, DeinterlaceMode::On));
        assert!(apply_video_detelecine(&mut config, true));
        assert!(config.video_filters.detelecine_enabled);
        assert_eq!(config.video_filters.deinterlace, DeinterlaceMode::Off);

        assert!(apply_video_deinterlace(&mut config, DeinterlaceMode::Auto));
        assert!(config.video_filters.detelecine_enabled);
        assert_eq!(config.video_filters.deinterlace, DeinterlaceMode::Auto);

        assert!(apply_video_deinterlace(&mut config, DeinterlaceMode::On));
        assert!(!config.video_filters.detelecine_enabled);
        assert_eq!(config.video_filters.deinterlace, DeinterlaceMode::On);

        // Normalization also clears detelecine if both were persisted together.
        config.video_filters.detelecine_enabled = true;
        assert!(crate::settings::normalize_output_config(&mut config, None));
        assert!(!config.video_filters.detelecine_enabled);
        assert_eq!(config.video_filters.deinterlace, DeinterlaceMode::On);
    }

    #[test]
    fn delogo_setter_and_normalization_respect_post_crop_bounds() {
        let metadata = SourceMetadata {
            media_kind: Some(crate::settings::SourceKind::Video),
            width: Some(1920),
            height: Some(1080),
            ..Default::default()
        };
        let mut config = ConversionConfig::default();
        assert!(apply_video_delogo(
            &mut config,
            DelogoConfig {
                enabled: true,
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
            Some(&metadata),
        ));
        assert_eq!(
            config.video_filters.delogo,
            DelogoConfig {
                enabled: true,
                x: 1,
                y: 1,
                width: 1,
                height: 1,
            }
        );

        config.crop = Some(crate::settings::CropSettings {
            enabled: true,
            x: 100,
            y: 100,
            width: 200,
            height: 120,
            source_width: Some(1920),
            source_height: Some(1080),
            aspect_ratio: None,
        });
        assert!(apply_video_delogo(
            &mut config,
            DelogoConfig {
                enabled: true,
                x: 250,
                y: 180,
                width: 100,
                height: 80,
            },
            Some(&metadata),
        ));
        assert_eq!(
            config.video_filters.delogo,
            DelogoConfig {
                enabled: true,
                x: 198,
                y: 118,
                width: 1,
                height: 1,
            }
        );

        // Disabled default delogo is preserved even on a tiny 2x2 frame,
        // while enabling delogo on < 3x3 disables it cleanly.
        let tiny = SourceMetadata {
            media_kind: Some(crate::settings::SourceKind::Image),
            width: Some(2),
            height: Some(2),
            ..Default::default()
        };
        let mut tiny_cfg = ConversionConfig {
            container: "png".into(),
            ..Default::default()
        };
        crate::settings::normalize_output_config(&mut tiny_cfg, Some(&tiny));
        assert_eq!(tiny_cfg.video_filters.delogo, DelogoConfig::default());
        assert!(apply_video_delogo(
            &mut tiny_cfg,
            DelogoConfig {
                enabled: true,
                x: 1,
                y: 1,
                width: 1,
                height: 1,
            },
            Some(&tiny),
        ));
        assert!(!tiny_cfg.video_filters.delogo.enabled);
    }

    #[test]
    fn normalization_clears_incompatible_modes_across_images_copy_and_audio_only() {
        let image = SourceMetadata {
            media_kind: Some(crate::settings::SourceKind::Image),
            width: Some(1280),
            height: Some(720),
            ..Default::default()
        };
        let mut img_cfg = ConversionConfig::default();
        apply_video_detelecine(&mut img_cfg, true);
        apply_video_denoise_mode(&mut img_cfg, DenoiseMode::Temporal);
        apply_video_scalar_filter(&mut img_cfg, VideoScalarFilter::FadeInTenths, true, 15);
        apply_video_scalar_filter(&mut img_cfg, VideoScalarFilter::FadeOutTenths, true, 20);
        apply_speed(&mut img_cfg, true, 150);
        apply_lut3d_path(&mut img_cfg, Some("/tmp/grade.cube".into()));
        crate::settings::normalize_output_config(&mut img_cfg, Some(&image));
        assert!(!img_cfg.video_filters.detelecine_enabled);
        assert_eq!(img_cfg.video_filters.denoise_mode, DenoiseMode::Standard);
        assert!(!img_cfg.video_filters.fade_in_tenths.enabled);
        assert!(!img_cfg.video_filters.fade_out_tenths.enabled);
        assert!(!img_cfg.speed.enabled);
        assert!(img_cfg.lut3d.as_ref().unwrap().enabled);

        // Stream copy disables lut3d (keeping draft path) and speed, and resets filters.
        let mut copy_cfg = ConversionConfig {
            processing_mode: crate::settings::ProcessingMode::CopyVideo,
            selected_audio_tracks: vec![0],
            ..Default::default()
        };
        apply_lut3d_path(&mut copy_cfg, Some("/tmp/grade.cube".into()));
        apply_speed(&mut copy_cfg, true, 175);
        apply_video_scalar_filter(&mut copy_cfg, VideoScalarFilter::Deblock, true, 75);
        crate::settings::normalize_output_config(&mut copy_cfg, None);
        assert!(!copy_cfg.lut3d.as_ref().unwrap().enabled);
        assert_eq!(copy_cfg.lut3d.as_ref().unwrap().path, "/tmp/grade.cube");
        assert!(!copy_cfg.speed.enabled);
        assert!(!copy_cfg.video_filters.deblock.enabled);

        // Audio-only re-encode preserves speed and audio filters, while disabling lut3d.
        let audio = SourceMetadata {
            media_kind: Some(crate::settings::SourceKind::Audio),
            ..Default::default()
        };
        let mut audio_cfg = ConversionConfig {
            container: "mp3".into(),
            selected_audio_tracks: vec![0],
            ..Default::default()
        };
        apply_lut3d_path(&mut audio_cfg, Some("/tmp/grade.cube".into()));
        apply_speed(&mut audio_cfg, true, 125);
        apply_audio_dynamic_normalize(&mut audio_cfg, true, FilterStrength::High);
        crate::settings::normalize_output_config(&mut audio_cfg, Some(&audio));
        assert!(!audio_cfg.lut3d.as_ref().unwrap().enabled);
        assert!(audio_cfg.speed.enabled);
        assert_eq!(audio_cfg.speed.value, 125);
        assert!(audio_cfg.audio_filters.dynamic_normalize_enabled);

        // Audio copy disables speed and resets audio filters.
        audio_cfg.processing_mode = crate::settings::ProcessingMode::CopyAudio;
        crate::settings::normalize_output_config(&mut audio_cfg, Some(&audio));
        assert!(!audio_cfg.speed.enabled);
        assert!(!audio_cfg.audio_filters.dynamic_normalize_enabled);
    }
}
