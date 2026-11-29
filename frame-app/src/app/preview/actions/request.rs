use crate::app::preview::actions::overlay::valid_preview_dimensions;
use crate::app::preview::panel::preview_duration_seconds;
use crate::app::preview::state::{
    PREVIEW_ADAPTIVE_SCALE, PREVIEW_DIMENSION_QUANTUM, PREVIEW_MIN_ADAPTIVE_HEIGHT,
    PREVIEW_MIN_ADAPTIVE_WIDTH, PreviewRuntimeDimensions, PreviewRuntimeKey, PreviewRuntimeRequest,
};
use crate::conversion_runner::core_config_from_gpui;
use crate::file_queue::FileItem;
use crate::numeric::rounded_f64_to_u64;
use crate::preview_engine::{
    DEFAULT_PREVIEW_FPS, DEFAULT_PREVIEW_MAX_HEIGHT, DEFAULT_PREVIEW_MAX_WIDTH,
    PreviewSessionConfig, PreviewSourceKind as EnginePreviewSourceKind,
};
use crate::settings::{
    AudioFiltersConfig, ConversionConfig, CropSettings, FilterValue, Lut3dConfig, OverlaySettings,
    SourceKind, SourceMetadata, VideoFiltersConfig,
};
use crate::source_metadata::{MetadataStatus, SourceMetadataEntry};
use gpui::{Bounds, Pixels};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

pub(super) fn preview_runtime_request(
    selected_file: &FileItem,
    metadata_entry: &SourceMetadataEntry,
    include_applied_crop: bool,
    include_committed_overlay: bool,
    include_applied_delogo: bool,
    preview_dimensions: PreviewRuntimeDimensions,
) -> Option<PreviewRuntimeRequest> {
    if metadata_entry.status != MetadataStatus::Ready {
        return None;
    }

    let metadata = metadata_entry.metadata.as_ref()?;
    let source_kind = engine_source_kind(metadata);
    let duration_seconds = preview_duration_seconds(Some(metadata));
    let (source_width, source_height) = valid_preview_dimensions(metadata.width, metadata.height);
    let source_is_palette = metadata.pixel_format.as_deref() == Some("pal8");
    let mut preview_config = selected_file.config.clone();
    if !include_applied_crop {
        preview_config.crop = None;
        preview_config.resolution = "original".to_string();
        preview_config.custom_width = None;
        preview_config.custom_height = None;
    }
    if !include_committed_overlay {
        preview_config.overlay = None;
    }
    if !include_applied_delogo {
        preview_config.video_filters.delogo.enabled = false;
    }
    let core_config = core_config_from_gpui(&preview_config);
    let video_index = metadata
        .source_timing
        .as_ref()
        .and_then(|timing| timing.first_video_stream_index);
    // The video child disables audio and subtitles; their preview processes
    // have separate input clocks and must not affect this enabled stream set.
    let source_clock = frame_core::source_timing::resolve_source_clock(
        metadata.source_timing.as_ref(),
        metadata.source_format.as_deref(),
        video_index,
        video_index.as_slice(),
    );
    let preview_burn_clock = frame_core::source_timing::resolve_preview_burn_clock(
        &core_config,
        metadata.source_timing.as_ref(),
        metadata.source_format.as_deref(),
        &metadata
            .audio_tracks
            .iter()
            .map(|track| track.index)
            .collect::<Vec<_>>(),
        &metadata
            .subtitle_tracks
            .iter()
            .map(|track| (track.index, track.codec.as_str()))
            .collect::<Vec<_>>(),
    );
    let selected_audio_track = preview_selected_audio_track(&preview_config, metadata);
    let mut visual_identity = DefaultHasher::new();
    preview_visual_hash(&preview_config, source_is_palette, source_clock)
        .hash(&mut visual_identity);
    if let Some(clock) = preview_burn_clock {
        clock.hash(&mut visual_identity);
    }
    metadata.sample_aspect_ratio.hash(&mut visual_identity);
    let key = PreviewRuntimeKey {
        file_id: selected_file.id.clone(),
        path: selected_file.path.clone(),
        source_kind,
        source_width,
        source_height,
        duration_millis: rounded_f64_to_u64(duration_seconds * 1000.0),
        preview_dimensions,
        visual_hash: visual_identity.finish(),
        edit_crop: !include_applied_crop,
        edit_overlay: !include_committed_overlay,
        edit_delogo: !include_applied_delogo,
        audio_hash: preview_audio_hash(&preview_config, selected_audio_track),
    };
    let config = PreviewSessionConfig {
        file_id: key.file_id.clone(),
        path: PathBuf::from(&selected_file.path),
        source_kind,
        source_width,
        source_height,
        source_is_palette,
        source_sample_aspect_ratio: metadata.sample_aspect_ratio,
        request_token: 0,
        source_clock,
        preview_burn_clock,
        selected_audio_track,
        duration_seconds,
        max_width: preview_dimensions.max_width,
        max_height: preview_dimensions.max_height,
        fps: DEFAULT_PREVIEW_FPS,
        conversion_config: core_config,
    };

    Some(PreviewRuntimeRequest { key, config })
}

pub(in crate::app) fn preview_runtime_dimensions(
    canvas_bounds: Option<Bounds<Pixels>>,
    target_zoom: f64,
) -> PreviewRuntimeDimensions {
    let Some(bounds) = canvas_bounds else {
        return default_preview_runtime_dimensions();
    };
    let canvas_width = f64::from(bounds.size.width.as_f32());
    let canvas_height = f64::from(bounds.size.height.as_f32());
    if canvas_width <= 0.0 || canvas_height <= 0.0 {
        return default_preview_runtime_dimensions();
    }

    let zoom = if target_zoom.is_finite() {
        target_zoom.max(1.0)
    } else {
        1.0
    };
    PreviewRuntimeDimensions {
        max_width: quantized_preview_dimension(canvas_width * zoom * PREVIEW_ADAPTIVE_SCALE)
            .clamp(PREVIEW_MIN_ADAPTIVE_WIDTH, DEFAULT_PREVIEW_MAX_WIDTH),
        max_height: quantized_preview_dimension(canvas_height * zoom * PREVIEW_ADAPTIVE_SCALE)
            .clamp(PREVIEW_MIN_ADAPTIVE_HEIGHT, DEFAULT_PREVIEW_MAX_HEIGHT),
    }
}

pub(super) const fn default_preview_runtime_dimensions() -> PreviewRuntimeDimensions {
    PreviewRuntimeDimensions {
        max_width: DEFAULT_PREVIEW_MAX_WIDTH,
        max_height: DEFAULT_PREVIEW_MAX_HEIGHT,
    }
}

pub(super) fn quantized_preview_dimension(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let quantum = f64::from(PREVIEW_DIMENSION_QUANTUM);
    let quantized = (value / quantum).ceil() * quantum;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "preview dimensions are finite and clamped before use"
    )]
    {
        quantized.min(f64::from(u32::MAX)) as u32
    }
}

pub(super) fn preview_visual_hash(
    config: &ConversionConfig,
    source_is_palette: bool,
    source_clock: frame_core::source_timing::ResolvedSourceClock,
) -> u64 {
    let mut state = DefaultHasher::new();
    frame_core::dimensions::output_raster_policy(
        &config.container,
        config.processing_mode.copies_video(),
    )
    .hash(&mut state);
    let tiff_output =
        !config.processing_mode.copies_video() && config.container.eq_ignore_ascii_case("tiff");
    tiff_output.hash(&mut state);
    (tiff_output && source_is_palette).hash(&mut state);
    let precise_overlay = !config.processing_mode.copies_video()
        && config.overlay.as_ref().is_some_and(|overlay| {
            overlay.enabled
                && !overlay.path.trim().is_empty()
                && frame_core::filters::high_depth_image_overlay(
                    &config.container,
                    &config.pixel_format,
                    overlay.opacity,
                )
        });
    precise_overlay.hash(&mut state);
    config.rotation.hash(&mut state);
    config.flip_horizontal.hash(&mut state);
    config.flip_vertical.hash(&mut state);
    config.resolution.hash(&mut state);
    config.custom_width.hash(&mut state);
    config.custom_height.hash(&mut state);
    config.scaling_algorithm.hash(&mut state);
    config.fps.hash(&mut state);
    hash_crop(config.crop.as_ref(), &mut state);
    config.subtitle_burn_path.hash(&mut state);
    if !config.processing_mode.copies_video()
        && config
            .subtitle_burn_path
            .as_deref()
            .is_some_and(|path| !path.is_empty())
    {
        source_clock.hash(&mut state);
    }
    config.subtitle_font_name.hash(&mut state);
    config.subtitle_font_size.hash(&mut state);
    config.subtitle_font_color.hash(&mut state);
    config.subtitle_outline_color.hash(&mut state);
    config.subtitle_position.hash(&mut state);
    hash_overlay(config.overlay.as_ref(), &mut state);
    hash_lut3d(config.lut3d.as_ref(), &mut state);
    if !config.processing_mode.copies_video()
        && !frame_core::media_rules::is_image_container(&config.container)
    {
        hash_filter_value(&config.speed, &mut state);
    }
    hash_video_filters(&config.video_filters, &mut state);
    if !config.processing_mode.copies_video()
        && !frame_core::media_rules::is_image_container(&config.container)
        && has_active_fade(
            config.video_filters.fade_in_tenths,
            config.video_filters.fade_out_tenths,
        )
    {
        hash_trim_bounds(config, &mut state);
    }
    config.gif_colors.hash(&mut state);
    config.gif_dither.hash(&mut state);
    state.finish()
}

pub(super) fn preview_audio_hash(
    config: &ConversionConfig,
    selected_audio_track: Option<u32>,
) -> u64 {
    let mut state = DefaultHasher::new();
    selected_audio_track.hash(&mut state);
    config.audio_volume.hash(&mut state);
    config.audio_normalize.hash(&mut state);
    if config.audio_normalize {
        config.audio_filters.loudnorm_preset.hash(&mut state);
    }
    if selected_audio_track.is_some() && !config.processing_mode.copies_audio() {
        hash_filter_value(&config.speed, &mut state);
        if has_active_fade(
            config.audio_filters.fade_in_tenths,
            config.audio_filters.fade_out_tenths,
        ) {
            hash_trim_bounds(config, &mut state);
        }
    }
    hash_audio_filters(&config.audio_filters, &mut state);
    state.finish()
}

const fn has_active_fade(
    fade_in_tenths: FilterValue<u32>,
    fade_out_tenths: FilterValue<u32>,
) -> bool {
    (fade_in_tenths.enabled && fade_in_tenths.value > 0)
        || (fade_out_tenths.enabled && fade_out_tenths.value > 0)
}

fn hash_trim_bounds(config: &ConversionConfig, state: &mut DefaultHasher) {
    config
        .start_time
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .hash(state);
    config
        .end_time
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .hash(state);
}

pub(super) const fn preview_runtime_hash_changed(
    current: &PreviewRuntimeKey,
    next: &PreviewRuntimeKey,
) -> bool {
    current.visual_hash != next.visual_hash || current.audio_hash != next.audio_hash
}

pub(super) fn hash_video_filters(filters: &VideoFiltersConfig, state: &mut DefaultHasher) {
    hash_filter_value(&filters.color.brightness, state);
    hash_filter_value(&filters.color.contrast, state);
    hash_filter_value(&filters.color.saturation, state);
    hash_filter_value(&filters.color.gamma, state);
    hash_filter_value(&filters.hue, state);
    hash_filter_value(&filters.temperature, state);
    hash_filter_value(&filters.sharpen, state);
    if filters.sharpen.enabled {
        filters.sharpen_mode.hash(state);
    }
    hash_filter_value(&filters.gaussian_blur, state);
    filters.stabilization_enabled.hash(state);
    filters.denoise_enabled.hash(state);
    if filters.denoise_enabled {
        filters.denoise_strength.hash(state);
        filters.denoise_mode.hash(state);
    }
    hash_filter_value(&filters.deband, state);
    hash_filter_value(&filters.deblock, state);
    hash_filter_value(&filters.vignette, state);
    filters.grayscale.hash(state);
    filters.deinterlace.hash(state);
    filters.detelecine_enabled.hash(state);
    filters.lens_correction.enabled.hash(state);
    if filters.lens_correction.enabled {
        filters.lens_correction.k1.hash(state);
        filters.lens_correction.k2.hash(state);
    }
    filters.delogo.enabled.hash(state);
    if filters.delogo.enabled {
        filters.delogo.x.hash(state);
        filters.delogo.y.hash(state);
        filters.delogo.width.hash(state);
        filters.delogo.height.hash(state);
    }
    hash_filter_value(&filters.fade_in_tenths, state);
    hash_filter_value(&filters.fade_out_tenths, state);
}

pub(super) fn hash_audio_filters(filters: &AudioFiltersConfig, state: &mut DefaultHasher) {
    filters.compressor_enabled.hash(state);
    if filters.compressor_enabled {
        filters.compressor_strength.hash(state);
    }
    filters.dynamic_normalize_enabled.hash(state);
    if filters.dynamic_normalize_enabled {
        filters.dynamic_normalize_strength.hash(state);
    }
    hash_filter_value(&filters.silence_remove, state);
    hash_filter_value(&filters.de_click, state);
    hash_filter_value(&filters.fade_in_tenths, state);
    hash_filter_value(&filters.fade_out_tenths, state);
    hash_filter_value(&filters.limiter, state);
    hash_filter_value(&filters.bass, state);
    hash_filter_value(&filters.treble, state);
    hash_filter_value(&filters.high_pass, state);
    hash_filter_value(&filters.low_pass, state);
    hash_filter_value(&filters.noise_reduction, state);
    hash_filter_value(&filters.de_esser, state);
    hash_filter_value(&filters.stereo_width, state);
}

pub(super) fn hash_lut3d(lut3d: Option<&Lut3dConfig>, state: &mut DefaultHasher) {
    let Some(lut) = lut3d else {
        false.hash(state);
        return;
    };

    lut.enabled.hash(state);
    if lut.enabled {
        lut.path.hash(state);
        lut.interpolation.hash(state);
    }
}

pub(super) fn hash_filter_value<T: Hash>(filter: &FilterValue<T>, state: &mut DefaultHasher) {
    filter.enabled.hash(state);
    if filter.enabled {
        filter.value.hash(state);
    }
}

pub(super) fn hash_crop(crop: Option<&CropSettings>, state: &mut DefaultHasher) {
    let Some(crop) = crop else {
        false.hash(state);
        return;
    };

    crop.enabled.hash(state);
    crop.x.hash(state);
    crop.y.hash(state);
    crop.width.hash(state);
    crop.height.hash(state);
    crop.source_width.hash(state);
    crop.source_height.hash(state);
    crop.aspect_ratio.hash(state);
}

pub(super) fn hash_overlay(overlay: Option<&OverlaySettings>, state: &mut DefaultHasher) {
    let Some(overlay) = overlay else {
        false.hash(state);
        return;
    };

    overlay.enabled.hash(state);
    overlay.path.hash(state);
    overlay.x.to_bits().hash(state);
    overlay.y.to_bits().hash(state);
    overlay.width.to_bits().hash(state);
    overlay.opacity.to_bits().hash(state);
    overlay.anchor.hash(state);
}

pub(super) fn engine_source_kind(metadata: &SourceMetadata) -> EnginePreviewSourceKind {
    match metadata.source_kind() {
        SourceKind::Video => EnginePreviewSourceKind::Video,
        SourceKind::Audio => EnginePreviewSourceKind::Audio,
        SourceKind::Image => EnginePreviewSourceKind::Image,
    }
}

pub(super) fn preview_selected_audio_track(
    config: &ConversionConfig,
    metadata: &SourceMetadata,
) -> Option<u32> {
    config.selected_audio_tracks.iter().copied().find(|index| {
        metadata
            .audio_tracks
            .iter()
            .any(|track| track.index == *index)
    })
}

#[cfg(test)]
mod stabilization_tests {
    use super::*;
    use crate::settings::{
        DelogoConfig, DenoiseMode, FilterStrength, LensCorrectionConfig, LoudnormPreset,
        Lut3dInterpolation, ProcessingMode, SharpenMode,
    };
    use frame_core::source_timing::ResolvedSourceClock;

    type ConfigMutation = (&'static str, fn(&mut ConversionConfig));

    fn visual_hash(config: &ConversionConfig) -> u64 {
        preview_visual_hash(config, false, ResolvedSourceClock::Unknown)
    }

    #[test]
    fn stabilization_changes_preview_visual_identity() {
        let mut filters = VideoFiltersConfig::default();
        let mut before = DefaultHasher::new();
        hash_video_filters(&filters, &mut before);
        filters.stabilization_enabled = true;
        let mut after = DefaultHasher::new();
        hash_video_filters(&filters, &mut after);
        assert_ne!(before.finish(), after.finish());
    }

    #[test]
    fn new_video_filters_lut3d_and_speed_change_preview_visual_identity() {
        let baseline = ConversionConfig::default();
        let baseline_hash = visual_hash(&baseline);

        let visual_mutations: [ConfigMutation; 11] = [
            ("lut3d", |c| {
                c.lut3d = Some(Lut3dConfig {
                    enabled: true,
                    path: "/tmp/film.cube".into(),
                    interpolation: Lut3dInterpolation::Tetrahedral,
                });
            }),
            ("speed", |c| {
                c.speed = FilterValue {
                    enabled: true,
                    value: 150,
                };
            }),
            ("sharpen_mode", |c| {
                c.video_filters.sharpen.enabled = true;
                c.video_filters.sharpen_mode = SharpenMode::Adaptive;
            }),
            ("denoise_mode", |c| {
                c.video_filters.denoise_enabled = true;
                c.video_filters.denoise_mode = DenoiseMode::HighQuality;
            }),
            ("deblock", |c| {
                c.video_filters.deblock = FilterValue {
                    enabled: true,
                    value: 40,
                };
            }),
            ("detelecine", |c| {
                c.video_filters.detelecine_enabled = true;
            }),
            ("lens_correction", |c| {
                c.video_filters.lens_correction = LensCorrectionConfig {
                    enabled: true,
                    k1: -25,
                    k2: 10,
                };
            }),
            ("delogo_enabled", |c| {
                c.video_filters.delogo.enabled = true;
            }),
            ("delogo_geometry", |c| {
                c.video_filters.delogo = DelogoConfig {
                    enabled: true,
                    x: 40,
                    y: 20,
                    width: 80,
                    height: 40,
                };
            }),
            ("video_fade_in", |c| {
                c.video_filters.fade_in_tenths = FilterValue {
                    enabled: true,
                    value: 15,
                };
            }),
            ("video_fade_out", |c| {
                c.video_filters.fade_out_tenths = FilterValue {
                    enabled: true,
                    value: 20,
                };
            }),
        ];

        for (label, mutate) in visual_mutations {
            let mut mutated = baseline.clone();
            mutate(&mut mutated);
            assert_ne!(
                visual_hash(&mutated),
                baseline_hash,
                "{label} must change preview visual hash"
            );
        }
    }

    #[test]
    fn mode_and_geometry_parameter_edits_change_preview_visual_identity() {
        let baseline = ConversionConfig::default();

        let mut lut_a = baseline.clone();
        lut_a.lut3d = Some(Lut3dConfig {
            enabled: true,
            path: "/tmp/film.cube".into(),
            interpolation: Lut3dInterpolation::Tetrahedral,
        });
        let mut lut_b = lut_a.clone();
        lut_b.lut3d.as_mut().unwrap().interpolation = Lut3dInterpolation::Trilinear;
        assert_ne!(visual_hash(&lut_a), visual_hash(&lut_b));

        let mut sharpen_std = baseline.clone();
        sharpen_std.video_filters.sharpen.enabled = true;
        let mut sharpen_cas = sharpen_std.clone();
        sharpen_cas.video_filters.sharpen_mode = SharpenMode::Adaptive;
        assert_ne!(visual_hash(&sharpen_std), visual_hash(&sharpen_cas));

        let mut denoise_std = baseline.clone();
        denoise_std.video_filters.denoise_enabled = true;
        let mut denoise_hq = denoise_std.clone();
        denoise_hq.video_filters.denoise_mode = DenoiseMode::HighQuality;
        assert_ne!(visual_hash(&denoise_std), visual_hash(&denoise_hq));

        let mut delogo_a = baseline.clone();
        delogo_a.video_filters.delogo.enabled = true;
        let mut delogo_b = delogo_a.clone();
        delogo_b.video_filters.delogo.x = 32;
        assert_ne!(visual_hash(&delogo_a), visual_hash(&delogo_b));

        let mut lens_a = baseline;
        lens_a.video_filters.lens_correction.enabled = true;
        let mut lens_b = lens_a.clone();
        lens_b.video_filters.lens_correction.k2 = -15;
        assert_ne!(visual_hash(&lens_a), visual_hash(&lens_b));
    }

    #[test]
    fn new_audio_filters_loudnorm_preset_and_speed_change_preview_audio_identity() {
        let baseline = ConversionConfig::default();
        let baseline_hash = preview_audio_hash(&baseline, Some(0));

        let audio_mutations: [ConfigMutation; 7] = [
            ("speed", |c| {
                c.speed = FilterValue {
                    enabled: true,
                    value: 125,
                };
            }),
            ("loudnorm_preset_when_normalized", |c| {
                c.audio_normalize = true;
                c.audio_filters.loudnorm_preset = LoudnormPreset::Broadcast23;
            }),
            ("dynamic_normalize", |c| {
                c.audio_filters.dynamic_normalize_enabled = true;
            }),
            ("silence_remove", |c| {
                c.audio_filters.silence_remove = FilterValue {
                    enabled: true,
                    value: -45,
                };
            }),
            ("de_click", |c| {
                c.audio_filters.de_click = FilterValue {
                    enabled: true,
                    value: 60,
                };
            }),
            ("audio_fade_in", |c| {
                c.audio_filters.fade_in_tenths = FilterValue {
                    enabled: true,
                    value: 12,
                };
            }),
            ("audio_fade_out", |c| {
                c.audio_filters.fade_out_tenths = FilterValue {
                    enabled: true,
                    value: 25,
                };
            }),
        ];

        for (label, mutate) in audio_mutations {
            let mut mutated = baseline.clone();
            mutate(&mut mutated);
            assert_ne!(
                preview_audio_hash(&mutated, Some(0)),
                baseline_hash,
                "{label} must change preview audio hash"
            );
        }

        let mut norm_default = baseline.clone();
        norm_default.audio_normalize = true;
        let mut norm_web = norm_default.clone();
        norm_web.audio_filters.loudnorm_preset = LoudnormPreset::Web14;
        assert_ne!(
            preview_audio_hash(&norm_default, Some(0)),
            preview_audio_hash(&norm_web, Some(0))
        );

        let mut dyna_med = baseline.clone();
        dyna_med.audio_filters.dynamic_normalize_enabled = true;
        let mut dyna_high = dyna_med.clone();
        dyna_high.audio_filters.dynamic_normalize_strength = FilterStrength::High;
        assert_ne!(
            preview_audio_hash(&dyna_med, Some(0)),
            preview_audio_hash(&dyna_high, Some(0))
        );

        // Loudnorm preset change is ignored when normalize is disabled.
        let mut norm_off_web = baseline.clone();
        norm_off_web.audio_filters.loudnorm_preset = LoudnormPreset::Web14;
        assert_eq!(preview_audio_hash(&norm_off_web, Some(0)), baseline_hash);

        // Speed only affects preview audio hash when audio is active and re-encoded.
        let mut fast = baseline.clone();
        fast.speed = FilterValue {
            enabled: true,
            value: 150,
        };
        assert_eq!(
            preview_audio_hash(&fast, None),
            preview_audio_hash(&baseline, None)
        );
        fast.processing_mode = ProcessingMode::CopyAudio;
        let mut copy_base = baseline;
        copy_base.processing_mode = ProcessingMode::CopyAudio;
        assert_eq!(
            preview_audio_hash(&fast, Some(0)),
            preview_audio_hash(&copy_base, Some(0))
        );
    }

    #[test]
    fn trim_bounds_invalidate_preview_hashes_only_when_corresponding_fades_are_active() {
        let baseline = ConversionConfig::default();
        let mut trimmed = baseline.clone();
        trimmed.start_time = Some("00:00:02.000".into());
        trimmed.end_time = Some("00:00:08.000".into());
        assert_eq!(visual_hash(&trimmed), visual_hash(&baseline));
        assert_eq!(
            preview_audio_hash(&trimmed, Some(0)),
            preview_audio_hash(&baseline, Some(0))
        );

        let mut zero_video_fade = baseline.clone();
        zero_video_fade.video_filters.fade_out_tenths = FilterValue {
            enabled: true,
            value: 0,
        };
        let mut zero_video_fade_trimmed = zero_video_fade.clone();
        zero_video_fade_trimmed.end_time = Some("00:00:06.000".into());
        assert_eq!(
            visual_hash(&zero_video_fade_trimmed),
            visual_hash(&zero_video_fade)
        );

        for assign_fade in [
            |c: &mut ConversionConfig| {
                c.video_filters.fade_in_tenths = FilterValue {
                    enabled: true,
                    value: 15,
                };
            },
            |c: &mut ConversionConfig| {
                c.video_filters.fade_out_tenths = FilterValue {
                    enabled: true,
                    value: 15,
                };
            },
        ] {
            let mut fade_base = baseline.clone();
            assign_fade(&mut fade_base);
            let mut start_changed = fade_base.clone();
            start_changed.start_time = Some("00:00:01.000".into());
            let mut end_changed = fade_base.clone();
            end_changed.end_time = Some("00:00:07.000".into());
            assert_ne!(visual_hash(&start_changed), visual_hash(&fade_base));
            assert_ne!(visual_hash(&end_changed), visual_hash(&fade_base));
            assert_eq!(
                preview_audio_hash(&start_changed, Some(0)),
                preview_audio_hash(&fade_base, Some(0))
            );
        }

        for assign_fade in [
            |c: &mut ConversionConfig| {
                c.audio_filters.fade_in_tenths = FilterValue {
                    enabled: true,
                    value: 15,
                };
            },
            |c: &mut ConversionConfig| {
                c.audio_filters.fade_out_tenths = FilterValue {
                    enabled: true,
                    value: 15,
                };
            },
        ] {
            let mut fade_base = baseline.clone();
            assign_fade(&mut fade_base);
            let mut start_changed = fade_base.clone();
            start_changed.start_time = Some("00:00:01.000".into());
            let mut end_changed = fade_base.clone();
            end_changed.end_time = Some("00:00:07.000".into());
            assert_ne!(
                preview_audio_hash(&start_changed, Some(0)),
                preview_audio_hash(&fade_base, Some(0))
            );
            assert_ne!(
                preview_audio_hash(&end_changed, Some(0)),
                preview_audio_hash(&fade_base, Some(0))
            );
            assert_eq!(visual_hash(&start_changed), visual_hash(&fade_base));
            assert_eq!(
                preview_audio_hash(&start_changed, None),
                preview_audio_hash(&fade_base, None)
            );
        }
    }
}
