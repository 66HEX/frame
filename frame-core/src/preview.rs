use crate::{
    dimensions::{OutputRasterPolicy, output_dimensions, output_raster_policy},
    error::ConversionError,
    filters::{
        PREVIEW_OUTPUT_LABEL, PreviewFramePolicy, VisualFilterBase, VisualFilterContext,
        VisualFilterProfile, build_audio_filters_with_timing,
        build_visual_filter_complex_with_preview_policy, has_overlay,
    },
    media_filters::active_speed_factor,
    media_rules::is_image_container,
    types::ConversionConfig,
    utils::format_ffmpeg_seconds as format_seconds,
};

#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Playback pacing, seek accuracy, source kind and palette storage are independent preview facts."
)]
pub struct PreviewFfmpegOptions {
    pub start_seconds: f64,
    pub end_seconds: Option<f64>,
    pub source_duration_seconds: Option<f64>,
    pub source_width: Option<u32>,
    pub source_height: Option<u32>,
    pub source_is_palette: bool,
    pub source_sample_aspect_ratio: Option<crate::aspect::SampleAspectRatio>,
    pub source_clock: crate::source_timing::ResolvedSourceClock,
    pub preview_burn_clock: Option<crate::source_timing::PreviewBurnClock>,
    pub max_width: u32,
    pub max_height: u32,
    pub fps: u32,
    pub realtime: bool,
    pub precise_seek: bool,
    pub source_is_image: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreviewAudioFfmpegOptions {
    pub start_seconds: f64,
    pub end_seconds: Option<f64>,
    pub source_duration_seconds: Option<f64>,
    pub sample_rate: u32,
    pub channels: u16,
    pub realtime: bool,
    pub precise_seek: bool,
    pub selected_track: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewFfmpegPlan {
    pub pixel_aspect_ratio: crate::aspect::DisplayRatio,
    /// Raster aspect before preview downscaling; independent of texture rounding.
    pub output_raster_aspect_ratio: Option<crate::aspect::DisplayRatio>,
    pub args: Vec<String>,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frame_bytes: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewAudioFfmpegPlan {
    pub args: Vec<String>,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreviewGeometry {
    preview_width: u32,
    preview_height: u32,
}

impl PreviewFfmpegPlan {
    #[must_use]
    pub fn display_aspect_ratio(&self) -> crate::aspect::DisplayRatio {
        self.pixel_aspect_ratio
            .multiplied_by(u128::from(self.width), u128::from(self.height))
            .unwrap_or_default()
    }
}

/// Builds an `FFmpeg` command plan that streams low-resolution BGRA preview
/// frames to stdout.
///
/// # Errors
///
/// Returns an error when the requested preview bounds, FPS, seek position, or
/// frame byte size are invalid.
pub fn build_ffmpeg_preview_args(
    input: &str,
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
) -> Result<PreviewFfmpegPlan, ConversionError> {
    build_preview_args_with_frame_policy(input, config, options, PreviewFramePolicy::Stream)
}

/// Builds a snapshot preview plan without the terminal playback FPS filter.
///
/// Deinterlacing receives a repeated selected frame as its temporal neighbour,
/// retaining that frame's timestamp before another format can reset the graph.
///
/// The snapshot caller must retain its one-frame output limit. Streaming callers
/// use [`build_ffmpeg_preview_args`] and preserve ordinary FPS rounding.
///
/// # Errors
/// Returns the same errors as [`build_ffmpeg_preview_args`].
pub fn build_ffmpeg_snapshot_preview_args(
    input: &str,
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
) -> Result<PreviewFfmpegPlan, ConversionError> {
    build_preview_args_with_frame_policy(input, config, options, PreviewFramePolicy::Snapshot)
}

fn build_preview_visual_graph(
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
    base: VisualFilterBase,
    geometry: PreviewGeometry,
    fps: u32,
    frame_policy: PreviewFramePolicy,
    fade_timing: PreviewFadeTiming,
) -> Result<String, ConversionError> {
    let preview_burn_clock = options.preview_burn_clock.filter(|_| {
        base != VisualFilterBase::Source
            && !crate::utils::is_audio_only_container(&config.container)
            && crate::filters::has_subtitle_burn(config)
    });
    if base != VisualFilterBase::Source && crate::filters::has_subtitle_burn(config) {
        let seek = crate::trim::RawFfmpegTime::parse(&format_seconds(options.start_seconds))
            .ok_or_else(|| {
                ConversionError::InvalidInput(
                    "Preview start position is too large to align subtitles".into(),
                )
            })?;
        crate::filters::validate_preview_subtitle_clock(
            config,
            options.source_clock,
            preview_burn_clock,
            seek.microseconds,
        )?;
    }
    Ok(build_visual_filter_complex_with_preview_policy(
        config,
        VisualFilterProfile::PreviewLowRes {
            base,
            width: geometry.preview_width,
            height: geometry.preview_height,
            fps,
            source_time_seconds: options.start_seconds,
        },
        VisualFilterContext {
            source_is_palette: options.source_is_palette,
            source_clock: options.source_clock,
            preview_burn_clock,
            source_frame_rate: None,
            output_duration_seconds: fade_timing.total_output_duration_seconds,
            preview_fade_seek_offset_seconds: fade_timing.seek_offset_seconds,
            ..VisualFilterContext::new(options.source_width, options.source_height)
        },
        frame_policy,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PreviewFadeTiming {
    total_output_duration_seconds: Option<f64>,
    seek_offset_seconds: Option<f64>,
}

fn preview_fade_timing(
    config: &ConversionConfig,
    start_seconds: f64,
    end_seconds: Option<f64>,
    source_duration_seconds: Option<f64>,
    speed_factor: f64,
) -> PreviewFadeTiming {
    let trim = crate::trim::OutputTrim::from_config(config).ok();
    let trim_start = trim
        .as_ref()
        .map_or(0.0, crate::trim::OutputTrim::input_start_seconds)
        .max(0.0);
    let total_source_span = trim
        .as_ref()
        .and_then(crate::trim::OutputTrim::source_window_seconds)
        .or_else(|| {
            source_duration_seconds
                .filter(|duration| duration.is_finite() && *duration > 0.0)
                .or(end_seconds)
                .map(|total_end| (total_end - trim_start).max(0.0))
        })
        .filter(|duration| duration.is_finite() && *duration > 0.0);
    let seek_offset = (start_seconds - trim_start).max(0.0) / speed_factor;
    PreviewFadeTiming {
        total_output_duration_seconds: total_source_span
            .map(|duration| duration / speed_factor)
            .filter(|duration| duration.is_finite() && *duration > 0.0),
        seek_offset_seconds: (seek_offset.is_finite() && seek_offset > 0.0).then_some(seek_offset),
    }
}

fn build_preview_args_with_frame_policy(
    input: &str,
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
    frame_policy: PreviewFramePolicy,
) -> Result<PreviewFfmpegPlan, ConversionError> {
    validate_preview_options(input, options)?;

    let fps = effective_preview_fps(config, options.fps);
    let geometry = preview_geometry(config, options)?;
    let frame_bytes = frame_bytes(geometry.preview_width, geometry.preview_height)?;
    let base = match output_raster_policy(&config.container, config.copies_video()) {
        OutputRasterPolicy::Source => VisualFilterBase::Source,
        OutputRasterPolicy::Exact => VisualFilterBase::Image,
        OutputRasterPolicy::Even => VisualFilterBase::Video,
    };
    let speed_factor = if base == VisualFilterBase::Source || is_image_container(&config.container)
    {
        1.0
    } else {
        active_speed_factor(config)
    };
    let output_duration_seconds = preview_duration(options).map(|duration| duration / speed_factor);
    let fade_timing = preview_fade_timing(
        config,
        options.start_seconds,
        options.end_seconds,
        options.source_duration_seconds,
        speed_factor,
    );
    let graph = build_preview_visual_graph(
        config,
        options,
        base,
        geometry,
        fps,
        frame_policy,
        fade_timing,
    )?;

    let mut args = vec![
        "-hide_banner".to_string(),
        "-nostdin".to_string(),
        "-loglevel".to_string(),
        "warning".to_string(),
    ];

    if options.start_seconds > 0.0 {
        args.push("-ss".to_string());
        args.push(format_seconds(options.start_seconds));
        if !options.precise_seek && options.end_seconds.is_none() {
            args.push("-noaccurate_seek".to_string());
        }
    }
    if options.realtime {
        args.push("-readrate".to_string());
        args.push("1".to_string());
    }
    args.push("-i".to_string());
    args.push(input.to_string());

    if base != VisualFilterBase::Source
        && has_overlay(config)
        && let Some(overlay) = &config.overlay
    {
        args.push("-i".to_string());
        args.push(overlay.path.clone());
    }

    if let Some(duration) = output_duration_seconds {
        args.push("-t".to_string());
        args.push(format_seconds(duration));
    }

    args.extend([
        "-filter_complex".to_string(),
        graph,
        "-map".to_string(),
        format!("[{PREVIEW_OUTPUT_LABEL}]"),
        "-an".to_string(),
        "-sn".to_string(),
        "-dn".to_string(),
        "-pix_fmt".to_string(),
        "bgra".to_string(),
    ]);
    args.extend(["-f".into(), "rawvideo".into(), "pipe:1".into()]);

    Ok(PreviewFfmpegPlan {
        pixel_aspect_ratio: preview_pixel_aspect_ratio(config, options, geometry),
        output_raster_aspect_ratio: options
            .source_width
            .zip(options.source_height)
            .and_then(|(w, h)| output_dimensions(config, w, h, None))
            .and_then(|(w, h)| crate::aspect::DisplayRatio::new(u128::from(w), u128::from(h))),
        args,
        width: geometry.preview_width,
        height: geometry.preview_height,
        fps,
        frame_bytes,
    })
}

fn preview_pixel_aspect_ratio(
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
    geometry: PreviewGeometry,
) -> crate::aspect::DisplayRatio {
    options
        .source_width
        .zip(options.source_height)
        .and_then(|(w, h)| {
            crate::dimensions::output_display_aspect_ratio(
                config,
                w,
                h,
                options.source_sample_aspect_ratio,
            )
        })
        .and_then(|aspect| {
            aspect.multiplied_by(
                u128::from(geometry.preview_height),
                u128::from(geometry.preview_width),
            )
        })
        .unwrap_or_default()
}

/// Builds an `FFmpeg` command plan that streams decoded preview audio as PCM
/// samples to stdout.
///
/// # Errors
///
/// Returns an error when the requested sample format, seek position, or input
/// path is invalid.
pub fn build_ffmpeg_preview_audio_args(
    input: &str,
    config: &ConversionConfig,
    options: &PreviewAudioFfmpegOptions,
) -> Result<PreviewAudioFfmpegPlan, ConversionError> {
    validate_preview_audio_options(input, options)?;

    let mut args = vec![
        "-hide_banner".to_string(),
        "-nostdin".to_string(),
        "-loglevel".to_string(),
        "warning".to_string(),
    ];

    if options.start_seconds > 0.0 {
        args.push("-ss".to_string());
        args.push(format_seconds(options.start_seconds));
        if !options.precise_seek && options.end_seconds.is_none() {
            args.push("-noaccurate_seek".to_string());
        }
    }
    if options.realtime {
        args.push("-readrate".to_string());
        args.push("1".to_string());
    }
    args.push("-i".to_string());
    args.push(input.to_string());

    let speed_factor = if config.copies_audio() {
        1.0
    } else {
        active_speed_factor(config)
    };
    let output_duration = audio_preview_duration(options).map(|duration| duration / speed_factor);
    let fade_timing = preview_fade_timing(
        config,
        options.start_seconds,
        options.end_seconds,
        options.source_duration_seconds,
        speed_factor,
    );

    if let Some(duration) = output_duration {
        args.push("-t".to_string());
        args.push(format_seconds(duration));
    }

    args.push("-vn".to_string());
    args.push("-sn".to_string());
    args.push("-dn".to_string());
    args.push("-map".to_string());
    args.push(format!("0:{}", options.selected_track));

    let audio_filters = build_audio_filters_with_timing(
        config,
        fade_timing.total_output_duration_seconds,
        fade_timing.seek_offset_seconds,
    );
    if !audio_filters.is_empty() {
        args.push("-af".to_string());
        args.push(audio_filters.join(","));
    }

    args.extend([
        "-ac".to_string(),
        options.channels.to_string(),
        "-ar".to_string(),
        options.sample_rate.to_string(),
        "-f".to_string(),
        "f32le".to_string(),
        "pipe:1".to_string(),
    ]);

    Ok(PreviewAudioFfmpegPlan {
        args,
        sample_rate: options.sample_rate,
        channels: options.channels,
    })
}

fn validate_preview_options(
    input: &str,
    options: &PreviewFfmpegOptions,
) -> Result<(), ConversionError> {
    if input.trim().is_empty() {
        return Err(ConversionError::InvalidInput(
            "Preview input path cannot be empty".to_string(),
        ));
    }
    if !options.start_seconds.is_finite() || options.start_seconds < 0.0 {
        return Err(ConversionError::InvalidInput(
            "Preview start position must be a positive finite number".to_string(),
        ));
    }
    if let Some(end_seconds) = options.end_seconds
        && (!end_seconds.is_finite() || end_seconds <= options.start_seconds)
    {
        return Err(ConversionError::InvalidInput(
            "Preview end position must be greater than start position".to_string(),
        ));
    }
    if options.max_width == 0 || options.max_height == 0 {
        return Err(ConversionError::InvalidInput(
            "Preview maximum dimensions must be non-zero".to_string(),
        ));
    }
    if options.fps == 0 {
        return Err(ConversionError::InvalidInput(
            "Preview FPS must be non-zero".to_string(),
        ));
    }
    Ok(())
}

fn preview_duration(options: &PreviewFfmpegOptions) -> Option<f64> {
    options
        .end_seconds
        .map(|end_seconds| end_seconds - options.start_seconds)
        .filter(|duration| duration.is_finite() && *duration > 0.0)
}

fn validate_preview_audio_options(
    input: &str,
    options: &PreviewAudioFfmpegOptions,
) -> Result<(), ConversionError> {
    if input.trim().is_empty() {
        return Err(ConversionError::InvalidInput(
            "Preview input path cannot be empty".to_string(),
        ));
    }
    if !options.start_seconds.is_finite() || options.start_seconds < 0.0 {
        return Err(ConversionError::InvalidInput(
            "Preview start position must be a positive finite number".to_string(),
        ));
    }
    if let Some(end_seconds) = options.end_seconds
        && (!end_seconds.is_finite() || end_seconds <= options.start_seconds)
    {
        return Err(ConversionError::InvalidInput(
            "Preview end position must be greater than start position".to_string(),
        ));
    }
    if options.sample_rate == 0 {
        return Err(ConversionError::InvalidInput(
            "Preview audio sample rate must be non-zero".to_string(),
        ));
    }
    if options.channels == 0 {
        return Err(ConversionError::InvalidInput(
            "Preview audio channel count must be non-zero".to_string(),
        ));
    }
    Ok(())
}

fn audio_preview_duration(options: &PreviewAudioFfmpegOptions) -> Option<f64> {
    options
        .end_seconds
        .map(|end_seconds| end_seconds - options.start_seconds)
        .filter(|duration| duration.is_finite() && *duration > 0.0)
}

fn effective_preview_fps(config: &ConversionConfig, preview_fps: u32) -> u32 {
    if config.copies_video() {
        return preview_fps;
    }
    config
        .fps
        .parse::<u32>()
        .ok()
        .filter(|fps| *fps > 0)
        .map_or(preview_fps, |export_fps| export_fps.min(preview_fps).max(1))
}

fn preview_geometry(
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
) -> Result<PreviewGeometry, ConversionError> {
    let export = export_dimensions(config, options)?;

    let preview = fit_dimensions(
        export.width,
        export.height,
        options.max_width,
        options.max_height,
    );

    Ok(PreviewGeometry {
        preview_width: preview.width,
        preview_height: preview.height,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Dimensions {
    width: u32,
    height: u32,
}

fn export_dimensions(
    config: &ConversionConfig,
    options: &PreviewFfmpegOptions,
) -> Result<Dimensions, ConversionError> {
    let (source_width, source_height) = match (options.source_width, options.source_height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => (width, height),
        (Some(_), Some(_)) => {
            return Err(ConversionError::InvalidInput(
                "Preview source dimensions must be non-zero".to_string(),
            ));
        }
        _ => source_dimensions_from_custom_resolution(config).ok_or_else(|| {
            ConversionError::InvalidInput(
                "Preview source dimensions are required for dynamic output geometry".to_string(),
            )
        })?,
    };

    if output_raster_policy(&config.container, config.copies_video()) == OutputRasterPolicy::Source
    {
        return Ok(Dimensions {
            width: source_width,
            height: source_height,
        });
    }

    let (width, height) =
        output_dimensions(config, source_width, source_height, None).ok_or_else(|| {
            ConversionError::InvalidInput("Preview output dimensions are invalid".to_string())
        })?;
    Ok(Dimensions { width, height })
}

fn source_dimensions_from_custom_resolution(config: &ConversionConfig) -> Option<(u32, u32)> {
    if config.resolution != "custom" {
        return None;
    }
    let width = parse_dimension(config.custom_width.as_deref())?;
    let height = parse_dimension(config.custom_height.as_deref())?;
    Some((width, height))
}

fn fit_dimensions(
    source_width: u32,
    source_height: u32,
    max_width: u32,
    max_height: u32,
) -> Dimensions {
    let width_scale = f64::from(max_width) / f64::from(source_width);
    let height_scale = f64::from(max_height) / f64::from(source_height);
    let scale = width_scale.min(height_scale).min(1.0);

    Dimensions {
        width: round_to_u32(f64::from(source_width) * scale),
        height: round_to_u32(f64::from(source_height) * scale),
    }
}

fn parse_dimension(value: Option<&str>) -> Option<u32> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "-1")
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value > 0)
}

fn round_to_u32(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 1;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "preview dimensions are finite and clamped into u32 range"
    )]
    let converted = value.round().min(f64::from(u32::MAX)) as u32;
    converted.max(1)
}

fn frame_bytes(width: u32, height: u32) -> Result<usize, ConversionError> {
    let pixels = width.checked_mul(height).ok_or_else(|| {
        ConversionError::InvalidInput("Preview frame dimensions are too large".to_string())
    })?;
    let bytes = pixels.checked_mul(4).ok_or_else(|| {
        ConversionError::InvalidInput("Preview frame byte size is too large".to_string())
    })?;
    usize::try_from(bytes).map_err(|_| {
        ConversionError::InvalidInput("Preview frame byte size is too large".to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{CropConfig, MetadataConfig, OverlayConfig};

    fn default_config() -> ConversionConfig {
        ConversionConfig {
            processing_mode: "reencode".to_string(),
            container: "mp4".to_string(),
            video_codec: "libx264".to_string(),
            video_bitrate_mode: "crf".to_string(),
            video_bitrate: "5000".to_string(),
            video_two_pass: false,
            audio_codec: "aac".to_string(),
            audio_bitrate: "192".to_string(),
            audio_bitrate_mode: "bitrate".to_string(),
            opus_vbr: true,
            audio_quality: "4".to_string(),
            audio_channels: "original".to_string(),
            audio_volume: 100.0,
            audio_normalize: false,
            video_filters: crate::types::VideoFiltersConfig::default(),
            audio_filters: crate::types::AudioFiltersConfig::default(),
            selected_audio_tracks: vec![],
            audio_track_overrides: std::collections::BTreeMap::new(),
            selected_subtitle_tracks: vec![],
            external_subtitle_tracks: vec![],
            subtitle_burn_path: None,
            subtitle_font_name: None,
            subtitle_font_size: None,
            subtitle_font_color: None,
            subtitle_outline_color: None,
            subtitle_position: None,
            resolution: "original".to_string(),
            custom_width: None,
            custom_height: None,
            scaling_algorithm: "lanczos".to_string(),
            fps: "original".to_string(),
            crf: 23,
            quality: 50,
            preset: "medium".to_string(),
            start_time: None,
            end_time: None,
            metadata: MetadataConfig::default(),
            rotation: "0".to_string(),
            flip_horizontal: false,
            flip_vertical: false,
            crop: None,
            overlay: None,
            lut3d: None,
            speed: crate::types::FilterValue {
                enabled: false,
                value: 100,
            },
            nvenc_spatial_aq: false,
            nvenc_temporal_aq: false,
            videotoolbox_allow_sw: false,
            hw_decode: false,
            pixel_format: "auto".to_string(),
            image_jpeg_quality: 85,
            image_jpeg_huffman: "optimal".to_string(),
            image_jxl_lossless: true,
            image_webp_lossless: false,
            image_webp_quality: 75,
            image_webp_compression: 4,
            image_webp_preset: "default".to_string(),
            image_png_compression: 9,
            image_png_prediction: "paeth".to_string(),
            image_tiff_compression: "packbits".to_string(),
            gif_colors: 256,
            gif_dither: "sierra2_4a".to_string(),
            gif_loop: 0,
        }
    }

    #[test]
    fn preview_uses_resolved_video_only_clock_and_validates_only_active_burn() {
        use crate::source_timing::{ResolvedSourceClock, TimeBase};
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".into());
        config.start_time = Some("9".into());
        let mut options = default_options();
        options.start_seconds = 0.123_456_789;
        options.source_clock = ResolvedSourceClock::Known {
            video_time_base: TimeBase::new(1, 1000).unwrap(),
            origin_microseconds: 0,
            minimum_start_microseconds: None,
        };
        let plan = build_ffmpeg_preview_args("source.mkv", &config, &options).unwrap();
        assert!(plan.args.windows(2).any(|pair| pair == ["-ss", "0.123457"]));
        assert!(
            plan.args
                .iter()
                .any(|value| value.contains("setpts=PTS+(round(123/(1000*TB)))"))
        );
        options.source_clock = ResolvedSourceClock::Invalid;
        assert!(build_ffmpeg_preview_args("source.mkv", &config, &options).is_err());
        options.start_seconds = 0.0;
        assert!(build_ffmpeg_preview_args("source.mkv", &config, &options).is_ok());
        options.start_seconds = 0.5;
        config.processing_mode = "copy".into();
        assert!(build_ffmpeg_preview_args("source.mkv", &config, &options).is_ok());
        config.processing_mode = "reencode".into();
        config.subtitle_burn_path = None;
        assert!(build_ffmpeg_preview_args("source.mkv", &config, &options).is_ok());
    }

    #[test]
    fn paired_export_clock_changes_only_the_active_burn_wrapper_even_at_zero_seek() {
        use crate::source_timing::{
            SourceStreamTiming, SourceTiming, TimeBase, resolve_preview_burn_clock,
        };
        let mut config = default_config();
        config.container = "mkv".into();
        config.subtitle_burn_path = Some("/tmp/clock.srt".into());
        config.selected_audio_tracks = vec![1];
        let mut timing = SourceTiming {
            format_start_microseconds: Some(1_400_000),
            format_start_invalid: false,
            first_video_stream_index: Some(0),
            streams: [(0, 145_920), (1, 126_000)]
                .map(|(index, start_pts)| SourceStreamTiming {
                    index,
                    time_base: TimeBase::new(1, 90_000),
                    start_pts: Some(start_pts),
                })
                .into(),
        };
        let mut options = default_options();
        options.start_seconds = 0.0;
        let clock =
            resolve_preview_burn_clock(&config, Some(&timing), Some("mpegts"), &[1], &[]).unwrap();
        options.source_clock = clock.visual_clock();
        let legacy = build_ffmpeg_preview_args("source.m2ts", &config, &options).unwrap();
        options.preview_burn_clock = Some(clock);
        let paired = build_ffmpeg_preview_args("source.m2ts", &config, &options).unwrap();
        let normalized = paired
            .args
            .iter()
            .map(|arg| {
                arg.replace("setpts=PTS+(round(83/(375*TB))),", "")
                    .replace(",setpts=PTS-(round(83/(375*TB)))", "")
            })
            .collect::<Vec<_>>();
        assert_ne!(paired.args, legacy.args);
        assert_eq!(normalized, legacy.args);
        assert_eq!(
            (
                paired.width,
                paired.height,
                paired.pixel_aspect_ratio,
                paired.output_raster_aspect_ratio
            ),
            (
                legacy.width,
                legacy.height,
                legacy.pixel_aspect_ratio,
                legacy.output_raster_aspect_ratio
            )
        );

        timing.streams[1].start_pts = Some(i64::MAX);
        timing.streams[1].time_base = TimeBase::new(1, 1);
        options.preview_burn_clock =
            resolve_preview_burn_clock(&config, Some(&timing), Some("mpegts"), &[1], &[]);
        assert!(build_ffmpeg_preview_args("source.m2ts", &config, &options).is_err());
        for dormant in ["no-burn", "copy", "audio"] {
            let mut config = config.clone();
            match dormant {
                "no-burn" => config.subtitle_burn_path = None,
                "copy" => config.processing_mode = "copy".into(),
                _ => config.container = "wav".into(),
            }
            assert!(
                build_ffmpeg_preview_args("source.m2ts", &config, &options).is_ok(),
                "{dormant}"
            );
        }
    }

    #[test]
    fn display_aspect_follows_oriented_crop_scale_and_padding_without_changing_payload_plan() {
        use crate::aspect::SampleAspectRatio;
        let mut config = default_config();
        let mut options = default_options();
        options.source_width = Some(320);
        options.source_height = Some(180);
        options.max_width = 320;
        options.max_height = 180;
        let square = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        options.source_sample_aspect_ratio = SampleAspectRatio::new(2, 1);
        let wide = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!(wide.args, square.args);
        assert_eq!(wide.frame_bytes, square.frame_bytes);
        assert_eq!(wide.display_aspect_ratio().exact_ratio(), Some((32, 9)));
        config.resolution = "custom".into();
        config.custom_width = Some("127".into());
        config.custom_height = Some("129".into());
        let custom = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!(
            custom.display_aspect_ratio().exact_ratio(),
            Some((145_408, 74_295))
        );
        config.processing_mode = "copy".into();
        config.rotation = "90".into();
        let copied = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!(copied.display_aspect_ratio().exact_ratio(), Some((32, 9)));
        config.processing_mode = "reencode".into();
        config.resolution = "original".into();
        let rotated = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!(rotated.display_aspect_ratio().exact_ratio(), Some((9, 32)));
    }

    #[test]
    fn output_raster_aspect_is_independent_of_rounded_preview_texture() {
        use crate::aspect::{DisplayRatio, SampleAspectRatio};
        let config = default_config();
        let mut options = default_options();
        options.source_width = Some(400);
        options.source_height = Some(4);
        options.source_sample_aspect_ratio = SampleAspectRatio::new(1, 1);
        options.max_width = 240;
        let small = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!((small.width, small.height), (240, 2));
        assert_eq!(small.pixel_aspect_ratio, DisplayRatio::new(5, 6).unwrap());
        assert_eq!(small.output_raster_aspect_ratio, DisplayRatio::new(100, 1));
        options.max_width = 400;
        let full = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!((full.width, full.height), (400, 4));
        assert_eq!(full.pixel_aspect_ratio, DisplayRatio::ONE);
        assert_eq!(
            full.output_raster_aspect_ratio,
            small.output_raster_aspect_ratio
        );
        assert_eq!(full.display_aspect_ratio(), small.display_aspect_ratio());
    }

    #[test]
    fn explicit_square_pixels_and_unknown_sar_differ_after_rounded_scaling() {
        use crate::aspect::SampleAspectRatio;
        let mut config = default_config();
        config.container = "png".into();
        config.video_codec = "png".into();
        config.resolution = "custom".into();
        config.custom_width = Some("-1".into());
        config.custom_height = Some("100".into());
        let mut options = default_options();
        options.source_width = Some(321);
        options.source_height = Some(179);
        let unknown = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        options.source_sample_aspect_ratio = SampleAspectRatio::new(1, 1);
        let known = build_ffmpeg_preview_args("source", &config, &options).unwrap();
        assert_eq!(unknown.args, known.args);
        assert_eq!(
            unknown.display_aspect_ratio().exact_ratio(),
            Some((179, 100))
        );
        assert_eq!(known.display_aspect_ratio().exact_ratio(), Some((321, 179)));
    }

    fn default_options() -> PreviewFfmpegOptions {
        PreviewFfmpegOptions {
            start_seconds: 12.345,
            end_seconds: Some(15.0),
            source_duration_seconds: None,
            source_width: Some(1920),
            source_height: Some(1080),
            source_is_palette: false,
            source_sample_aspect_ratio: None,
            source_clock: crate::source_timing::ResolvedSourceClock::Unknown,
            preview_burn_clock: None,
            max_width: 1280,
            max_height: 720,
            fps: 30,
            realtime: true,
            precise_seek: true,
            source_is_image: false,
        }
    }

    fn default_audio_options() -> PreviewAudioFfmpegOptions {
        PreviewAudioFfmpegOptions {
            start_seconds: 1.0,
            end_seconds: Some(3.5),
            source_duration_seconds: None,
            sample_rate: 48_000,
            channels: 2,
            realtime: true,
            precise_seek: true,
            selected_track: 0,
        }
    }

    #[test]
    fn bounded_video_seek_uses_accurate_decoding_without_changing_other_arguments() {
        for start_seconds in [0.0, 7.2] {
            for end_seconds in [None, Some(10.0)] {
                for precise_seek in [false, true] {
                    let options = PreviewFfmpegOptions {
                        start_seconds,
                        end_seconds,
                        precise_seek,
                        ..default_options()
                    };
                    let plan = build_ffmpeg_preview_args("input.mp4", &default_config(), &options)
                        .unwrap();
                    assert_eq!(
                        plan.args.iter().any(|arg| arg == "-noaccurate_seek"),
                        start_seconds > 0.0 && end_seconds.is_none() && !precise_seek
                    );
                    let precise = build_ffmpeg_preview_args(
                        "input.mp4",
                        &default_config(),
                        &PreviewFfmpegOptions {
                            precise_seek: true,
                            ..options
                        },
                    )
                    .unwrap();
                    let mut args = plan.args;
                    args.retain(|arg| arg != "-noaccurate_seek");
                    assert_eq!(args, precise.args);
                }
            }
        }
    }

    #[test]
    fn bounded_audio_seek_uses_accurate_decoding_without_changing_other_arguments() {
        for start_seconds in [0.0, 7.2] {
            for end_seconds in [None, Some(10.0)] {
                for precise_seek in [false, true] {
                    let options = PreviewAudioFfmpegOptions {
                        start_seconds,
                        end_seconds,
                        precise_seek,
                        ..default_audio_options()
                    };
                    let plan =
                        build_ffmpeg_preview_audio_args("input.mp4", &default_config(), &options)
                            .unwrap();
                    assert_eq!(
                        plan.args.iter().any(|arg| arg == "-noaccurate_seek"),
                        start_seconds > 0.0 && end_seconds.is_none() && !precise_seek
                    );
                    let precise = build_ffmpeg_preview_audio_args(
                        "input.mp4",
                        &default_config(),
                        &PreviewAudioFfmpegOptions {
                            precise_seek: true,
                            ..options
                        },
                    )
                    .unwrap();
                    let mut args = plan.args;
                    args.retain(|arg| arg != "-noaccurate_seek");
                    assert_eq!(args, precise.args);
                }
            }
        }
    }

    #[test]
    fn build_ffmpeg_preview_args_streams_raw_bgra_to_stdout() {
        let plan = build_ffmpeg_preview_args("input.mp4", &default_config(), &default_options())
            .expect("preview args");

        assert!(plan.args.windows(2).any(|args| args == ["-f", "rawvideo"]));
        assert_eq!(plan.args.last(), Some(&"pipe:1".to_string()));
    }

    #[test]
    fn build_ffmpeg_preview_args_uses_bgra_filter_and_frame_size() {
        let plan = build_ffmpeg_preview_args("input.mp4", &default_config(), &default_options())
            .expect("preview args");

        assert!(plan.args.iter().any(|arg| arg.contains("format=bgra")));
        assert_eq!(plan.frame_bytes, 1280 * 720 * 4);
    }

    #[test]
    fn snapshot_keeps_temporal_effects_and_nominal_rate_without_playback_pacing() {
        let mut config = default_config();
        config.fps = "8".into();
        config.video_filters.deinterlace = crate::types::DeinterlaceMode::On;
        let options = default_options();
        let mut stream = build_ffmpeg_preview_args("input.mp4", &config, &options).unwrap();
        let snapshot = build_ffmpeg_snapshot_preview_args("input.mp4", &config, &options).unwrap();
        let index = stream
            .args
            .iter()
            .position(|arg| arg == "-filter_complex")
            .unwrap()
            + 1;
        assert_eq!(stream.args[index].matches("fps=8").count(), 1);
        assert!(!snapshot.args[index].contains("fps="));
        assert_eq!(snapshot.fps, 8);
        assert!(snapshot.args[index].contains("bwdif=mode=send_frame:parity=auto:deint=all"));
        let terminal = ",fps=8,scale=";
        assert_eq!(stream.args[index].matches(terminal).count(), 1);
        stream.args[index] = stream.args[index].replace(terminal, ",scale=");
        assert!(!stream.args[index].contains("loop="));
        stream.args[index] =
            stream.args[index].replace("bwdif=", "loop=loop=1:size=1:start=0,bwdif=");
        assert_eq!(snapshot, stream);
    }

    #[test]
    fn build_ffmpeg_preview_args_maps_overlay_to_preview_label() {
        let mut config = default_config();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".to_string(),
            x: 0.5,
            y: 0.5,
            width: 0.2,
            opacity: 0.75,
            anchor: "custom".to_string(),
        });

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert!(
            plan.args
                .iter()
                .any(|arg| arg.contains("[preview_export]fps=30,scale=1280:720"))
        );
    }

    #[test]
    fn build_ffmpeg_preview_args_keeps_subtitle_style_escaping() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("C:\\Media\\John's [cut],final.srt".to_string());

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert!(plan.args.iter().any(|arg| {
            arg.contains(r"subtitles=filename=C\\:\\\\Media\\\\John\\\'s\\\ \[cut\]\,final.srt")
        }));
    }

    #[test]
    fn build_ffmpeg_preview_args_rebases_subtitle_timebase_to_source_seek() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        let mut options = default_options();
        options.start_seconds = 10.0;

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &options).expect("preview args");

        assert!(plan.args.iter().any(|arg| {
            arg.contains(
                "setpts=PTS+(round(10.000/TB)),subtitles=filename=/tmp/sub.srt,setpts=PTS-(round(10.000/TB))",
            )
        }));
    }

    #[test]
    fn preview_subtitle_clock_matches_submillisecond_input_seek() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        config.start_time = Some("0.750".to_string());
        let mut options = default_options();
        options.start_seconds = 1.234_567;
        let plan = build_ffmpeg_preview_args("input.mp4", &config, &options).unwrap();
        assert!(plan.args.windows(2).any(|pair| pair == ["-ss", "1.234567"]));
        assert!(plan.args.iter().any(|arg| arg.contains(
            "setpts=PTS+(round(1.234567/TB)),subtitles=filename=/tmp/sub.srt,setpts=PTS-(round(1.234567/TB))"
        )));
    }

    #[test]
    fn build_ffmpeg_preview_args_omits_encoder_only_args() {
        let plan = build_ffmpeg_preview_args("input.mp4", &default_config(), &default_options())
            .expect("preview args");

        assert!(
            !plan
                .args
                .iter()
                .any(|arg| matches!(arg.as_str(), "-c:v" | "-crf" | "-preset" | "-y"))
        );
    }

    #[test]
    fn build_ffmpeg_preview_args_scales_portrait_export_without_outer_canvas() {
        let mut config = default_config();
        config.resolution = "custom".to_string();
        config.custom_width = Some("1080".to_string());
        config.custom_height = Some("1920".to_string());
        config.crop = Some(CropConfig {
            enabled: true,
            x: 10.0,
            y: 20.0,
            width: 300.0,
            height: 600.0,
            source_width: None,
            source_height: None,
            aspect_ratio: None,
        });

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert_eq!(plan.width, 405);
        assert_eq!(plan.height, 720);
        assert!(plan.args.iter().any(|arg| {
            arg.contains("crop=300:600:10:20:exact=1")
                && arg.contains("scale=1080:1920:force_original_aspect_ratio=decrease")
                && arg.contains("scale=405:720")
                && !arg.contains("pad=405:720")
        }));
    }

    #[test]
    fn build_ffmpeg_preview_args_swaps_preview_dimensions_after_side_rotation() {
        let mut config = default_config();
        config.rotation = "90".to_string();

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert_eq!(plan.width, 405);
        assert_eq!(plan.height, 720);
        assert_eq!(plan.frame_bytes, 405 * 720 * 4);
    }

    #[test]
    fn build_ffmpeg_preview_args_preserves_display_oriented_portrait_dimensions() {
        let mut options = default_options();
        options.source_width = Some(2160);
        options.source_height = Some(3840);

        let plan = build_ffmpeg_preview_args("iphone.mov", &default_config(), &options)
            .expect("display-oriented preview args");

        assert_eq!(
            (plan.width, plan.height, plan.frame_bytes),
            (405, 720, 405 * 720 * 4)
        );
    }

    #[test]
    fn build_ffmpeg_preview_args_uses_cropped_aspect_for_preview_dimensions() {
        let mut config = default_config();
        config.crop = Some(CropConfig {
            enabled: true,
            x: 420.0,
            y: 0.0,
            width: 1080.0,
            height: 1080.0,
            source_width: None,
            source_height: None,
            aspect_ratio: Some("1:1".to_string()),
        });

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert_eq!(plan.width, 720);
        assert_eq!(plan.height, 720);
    }

    #[test]
    fn build_ffmpeg_preview_audio_args_streams_selected_track_as_pcm() {
        let mut options = default_audio_options();
        options.selected_track = 2;
        let mut config = default_config();
        config.audio_volume = 50.0;

        let plan = build_ffmpeg_preview_audio_args("input.mp4", &config, &options)
            .expect("audio preview args");

        assert!(plan.args.windows(2).any(|args| args == ["-map", "0:2"]));
        assert!(plan.args.windows(2).any(|args| args == ["-f", "f32le"]));
        assert!(plan.args.windows(2).any(|args| args == ["-t", "2.500"]));
        assert!(
            plan.args
                .windows(2)
                .any(|args| args == ["-af", "volume=0.500"])
        );
        assert_eq!(plan.args.last(), Some(&"pipe:1".to_string()));
    }

    #[test]
    fn mixed_modes_preview_only_the_effects_enabled_for_each_stream() {
        let mut config = default_config();
        config.flip_horizontal = true;
        config.fps = "15".into();
        config.audio_volume = 50.0;
        for (video_copy, audio_copy) in [(false, true), (true, false)] {
            config.set_video_copy(video_copy);
            config.set_audio_copy(audio_copy);
            let video = build_ffmpeg_preview_args("in", &config, &default_options()).unwrap();
            assert_eq!(
                video.args.iter().any(|arg| arg.contains("hflip")),
                !video_copy
            );
            assert_eq!(video.fps, if video_copy { 30 } else { 15 });
            let audio =
                build_ffmpeg_preview_audio_args("in", &config, &default_audio_options()).unwrap();
            assert_eq!(
                audio.args.iter().any(|arg| arg == "volume=0.500"),
                !audio_copy
            );
        }
    }

    #[test]
    fn effective_preview_fps_caps_to_export_fps_when_lower() {
        let mut config = default_config();
        config.fps = "15".to_string();

        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert_eq!(plan.fps, 15);
    }

    #[test]
    fn preview_geometry_matches_odd_output_and_exact_crop_dimensions() {
        let mut options = default_options();
        options.source_width = Some(320);
        options.source_height = Some(180);
        for (container, fixed, height_only) in [
            ("mp4", (128, 130), (230, 130)),
            ("gif", (127, 129), (229, 129)),
            ("png", (127, 129), (229, 129)),
        ] {
            let mut config = default_config();
            config.container = container.to_string();
            config.resolution = "custom".to_string();
            config.custom_width = Some("127".to_string());
            config.custom_height = Some("129".to_string());
            let plan = build_ffmpeg_preview_args("input.mp4", &config, &options).unwrap();
            assert_eq!((plan.width, plan.height), fixed, "{container}");
            config.custom_width = Some("-1".to_string());
            let plan = build_ffmpeg_preview_args("input.mp4", &config, &options).unwrap();
            assert_eq!((plan.width, plan.height), height_only, "{container}");
        }

        let mut config = default_config();
        config.container = "png".to_string();
        config.crop = Some(CropConfig {
            enabled: true,
            x: 0.0,
            y: 0.0,
            width: 127.0,
            height: 129.0,
            source_width: None,
            source_height: None,
            aspect_ratio: None,
        });
        let plan = build_ffmpeg_preview_args("input.media", &config, &options).unwrap();
        assert_eq!((plan.width, plan.height), (127, 129));
        assert_eq!(plan.frame_bytes, 127 * 129 * 4);
    }

    #[test]
    fn copy_preview_ignores_dormant_export_transforms_and_overlay() {
        let mut config = default_config();
        config.processing_mode = "copy".to_string();
        config.rotation = "90".to_string();
        config.resolution = "custom".to_string();
        config.custom_width = Some("127".to_string());
        config.custom_height = Some("129".to_string());
        config.fps = "8".to_string();
        config.subtitle_burn_path = Some("/tmp/dormant.srt".to_string());
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/dormant.png".to_string(),
            x: 0.5,
            y: 0.5,
            width: 0.2,
            opacity: 1.0,
            anchor: "center".to_string(),
        });
        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options()).unwrap();
        assert_eq!((plan.width, plan.height, plan.fps), (1280, 720, 30));
        assert_eq!(plan.args.iter().filter(|arg| *arg == "-i").count(), 1);
        let graph = plan
            .args
            .windows(2)
            .find(|pair| pair[0] == "-filter_complex")
            .unwrap();
        for inactive in ["transpose", "overlay", "subtitles", "127", "pad="] {
            assert!(!graph[1].contains(inactive), "{inactive}");
        }
    }

    #[test]
    fn build_ffmpeg_preview_args_keeps_exact_raster_for_gif_output() {
        let mut config = default_config();
        config.container = "gif".to_string();
        let plan = build_ffmpeg_preview_args("input.mp4", &config, &default_options())
            .expect("preview args");

        assert!(!plan.args.iter().any(|arg| arg.contains("ceil(iw/2)*2")));
    }

    #[test]
    fn preview_applies_speed_and_fades_with_scaled_duration() {
        let mut config = default_config();
        config.start_time = Some("2".to_string());
        config.end_time = Some("6".to_string());
        config.speed = crate::types::FilterValue {
            enabled: true,
            value: 200,
        };
        config.video_filters.fade_in_tenths = crate::types::FilterValue {
            enabled: true,
            value: 5,
        };
        config.video_filters.fade_out_tenths = crate::types::FilterValue {
            enabled: true,
            value: 10,
        };
        config.audio_filters.fade_in_tenths = crate::types::FilterValue {
            enabled: true,
            value: 5,
        };
        config.audio_filters.fade_out_tenths = crate::types::FilterValue {
            enabled: true,
            value: 10,
        };

        let mut video_options = default_options();
        video_options.start_seconds = 2.0;
        video_options.end_seconds = Some(6.0);
        let video_plan = build_ffmpeg_preview_args("in.mp4", &config, &video_options).unwrap();
        assert!(video_plan.args.windows(2).any(|p| p == ["-t", "2.000"]));
        let graph = &video_plan
            .args
            .windows(2)
            .find(|p| p[0] == "-filter_complex")
            .unwrap()[1];
        assert!(graph.contains(
            "setpts=0.500000*PTS,fade=t=in:st=0:d=0.500,fade=t=out:st=1.000:d=1.000,fps=30,"
        ));

        let mut audio_options = default_audio_options();
        audio_options.start_seconds = 2.0;
        audio_options.end_seconds = Some(6.0);
        let audio_plan =
            build_ffmpeg_preview_audio_args("in.mp4", &config, &audio_options).unwrap();
        assert!(audio_plan.args.windows(2).any(|p| p == ["-t", "2.000"]));
        assert!(audio_plan.args.windows(2).any(|p| {
            p == [
                "-af",
                "atempo=2.000000,afade=t=in:st=0:d=0.500,afade=t=out:st=1.000:d=1.000",
            ]
        }));
    }

    #[test]
    fn preview_fades_account_for_untrimmed_seek_and_source_duration() {
        let mut config = default_config();
        config.video_filters.fade_in_tenths = crate::types::FilterValue {
            enabled: true,
            value: 10,
        };
        config.video_filters.fade_out_tenths = crate::types::FilterValue {
            enabled: true,
            value: 20,
        };
        config.audio_filters.fade_in_tenths = crate::types::FilterValue {
            enabled: true,
            value: 10,
        };
        config.audio_filters.fade_out_tenths = crate::types::FilterValue {
            enabled: true,
            value: 20,
        };

        // Untrimmed play from t=0 with known 10s source duration keeps both fades without -t.
        let mut start_video = default_options();
        start_video.start_seconds = 0.0;
        start_video.end_seconds = None;
        start_video.source_duration_seconds = Some(10.0);
        let start_plan = build_ffmpeg_preview_args("in.mp4", &config, &start_video).unwrap();
        assert!(!start_plan.args.iter().any(|arg| arg == "-t"));
        let start_graph = &start_plan
            .args
            .windows(2)
            .find(|p| p[0] == "-filter_complex")
            .unwrap()[1];
        assert!(start_graph.contains("fade=t=in:st=0:d=1.000,fade=t=out:st=8.000:d=2.000,fps=30"));

        // Seek partway into fade-in (t=0.4) keeps both fades and shifts PTS by 0.4s.
        let partial_seek = PreviewFfmpegOptions {
            start_seconds: 0.4,
            ..start_video
        };
        let partial_plan = build_ffmpeg_preview_args("in.mp4", &config, &partial_seek).unwrap();
        let partial_graph = &partial_plan
            .args
            .windows(2)
            .find(|p| p[0] == "-filter_complex")
            .unwrap()[1];
        assert!(partial_graph.contains(
            "setpts=PTS-STARTPTS+(0.400000)/TB,fade=t=in:st=0:d=1.000,fade=t=out:st=8.000:d=2.000,setpts=PTS-STARTPTS"
        ));

        // Seek past fade-in into fade-out tail (t=8.5) omits fade-in and shifts fade-out PTS by 8.5s.
        let tail_seek = PreviewFfmpegOptions {
            start_seconds: 8.5,
            ..start_video
        };
        let tail_plan = build_ffmpeg_preview_args("in.mp4", &config, &tail_seek).unwrap();
        let tail_graph = &tail_plan
            .args
            .windows(2)
            .find(|p| p[0] == "-filter_complex")
            .unwrap()[1];
        assert!(!tail_graph.contains("fade=t=in"));
        assert!(tail_graph.contains(
            "setpts=PTS-STARTPTS+(8.500000)/TB,fade=t=out:st=8.000:d=2.000,setpts=PTS-STARTPTS"
        ));

        let tail_audio = PreviewAudioFfmpegOptions {
            start_seconds: 8.5,
            end_seconds: None,
            source_duration_seconds: Some(10.0),
            ..default_audio_options()
        };
        let audio_plan = build_ffmpeg_preview_audio_args("in.mp4", &config, &tail_audio).unwrap();
        assert!(!audio_plan.args.iter().any(|arg| arg == "-t"));
        assert!(audio_plan.args.windows(2).any(|p| {
            p == [
                "-af",
                "asetpts=PTS-STARTPTS+(8.500000)/TB,afade=t=out:st=8.000:d=2.000,asetpts=PTS-STARTPTS",
            ]
        }));
    }
}
