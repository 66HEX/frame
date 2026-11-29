//! `FFmpeg` media filter builders for user-facing video and audio effects.

use crate::{
    error::ConversionError,
    media_rules::{container_supports_audio, is_image_container},
    types::{
        AudioFiltersConfig, ConversionConfig, DeinterlaceMode, DenoiseMode, FilterStrength,
        FilterValue, SharpenMode, VideoFiltersConfig,
    },
};

/// Formats `FFmpeg` floating point values with deterministic precision.
#[must_use]
pub fn format_filter_float(value: f64) -> String {
    format!("{value:.3}")
}

/// Returns true when any video/image effect is active.
#[must_use]
pub const fn has_active_video_filters(filters: &VideoFiltersConfig) -> bool {
    let color = filters.color;
    color.brightness.enabled
        || color.contrast.enabled
        || color.saturation.enabled
        || color.gamma.enabled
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
        || !matches!(filters.deinterlace, DeinterlaceMode::Off)
        || filters.detelecine_enabled
        || filters.lens_correction.enabled
        || filters.delogo.enabled
        || filters.fade_in_tenths.enabled
        || filters.fade_out_tenths.enabled
}

/// Returns true when an external 3D LUT is enabled.
#[must_use]
pub fn has_active_lut3d(config: &ConversionConfig) -> bool {
    config.lut3d.as_ref().is_some_and(|lut| lut.enabled)
}

/// Returns true when playback speed adjustment is active (enabled and not 100%).
#[must_use]
pub const fn is_speed_active(config: &ConversionConfig) -> bool {
    config.speed.enabled && config.speed.value != 100
}

/// Returns the active speed multiplier (`1.0` when disabled, 100%, or invalid).
#[must_use]
pub fn active_speed_factor(config: &ConversionConfig) -> f64 {
    if is_speed_active(config) && (25..=400).contains(&config.speed.value) {
        f64::from(config.speed.value) / 100.0
    } else {
        1.0
    }
}

/// Returns true when any audio effect beyond legacy volume/normalize is active.
#[must_use]
pub const fn has_active_audio_effect_filters(filters: &AudioFiltersConfig) -> bool {
    filters.compressor_enabled
        || filters.dynamic_normalize_enabled
        || filters.silence_remove.enabled
        || filters.de_click.enabled
        || filters.fade_in_tenths.enabled
        || filters.fade_out_tenths.enabled
        || filters.limiter.enabled
        || filters.bass.enabled
        || filters.treble.enabled
        || filters.high_pass.enabled
        || filters.low_pass.enabled
        || filters.noise_reduction.enabled
        || filters.de_esser.enabled
        || filters.stereo_width.enabled
}

/// Returns true when any audio filter, including legacy volume/normalize, is active.
#[must_use]
pub fn has_active_audio_filters(config: &ConversionConfig) -> bool {
    config.audio_normalize
        || (config.audio_volume - 100.0).abs() > crate::types::VOLUME_EPSILON
        || has_active_audio_effect_filters(&config.audio_filters)
}

/// Builds radial lens distortion correction when enabled and non-neutral.
#[must_use]
pub fn build_lens_correction_filter(config: &VideoFiltersConfig) -> Option<String> {
    let lens = config.lens_correction;
    if !lens.enabled || (lens.k1 == 0 && lens.k2 == 0) {
        return None;
    }
    Some(format!(
        "lenscorrection=cx={}:cy={}:k1={}:k2={}:i=bilinear",
        format_filter_float(0.5),
        format_filter_float(0.5),
        format_filter_float(f64::from(lens.k1) / 100.0),
        format_filter_float(f64::from(lens.k2) / 100.0),
    ))
}

/// Builds a clamped `delogo` filter string within `frame_dimensions` (post-crop).
#[must_use]
pub fn build_delogo_filter(
    config: &ConversionConfig,
    frame_dimensions: Option<(u32, u32)>,
) -> Option<String> {
    let delogo = config.video_filters.delogo;
    if !delogo.enabled || delogo.width == 0 || delogo.height == 0 {
        return None;
    }
    let (x, y, w, h) = match frame_dimensions {
        Some((fw, fh)) => {
            if fw < 3 || fh < 3 {
                return None;
            }
            let x = delogo.x.clamp(1, fw - 2);
            let y = delogo.y.clamp(1, fh - 2);
            let w = delogo.width.clamp(1, fw - 1 - x);
            let h = delogo.height.clamp(1, fh - 1 - y);
            (x, y, w, h)
        }
        None => (
            delogo.x.max(1),
            delogo.y.max(1),
            delogo.width.max(1),
            delogo.height.max(1),
        ),
    };
    Some(format!("delogo=x={x}:y={y}:w={w}:h={h}"))
}

/// Builds a `lut3d` filter for an enabled external `.cube` LUT file.
#[must_use]
pub fn build_lut3d_filter(config: &ConversionConfig) -> Option<String> {
    let lut = config.lut3d.as_ref().filter(|lut| lut.enabled)?;
    let path = lut.path.trim();
    if path.is_empty() {
        return None;
    }
    let escaped = crate::filters::escape_filter_option_value(path);
    Some(format!(
        "lut3d=file={escaped}:interp={}",
        lut.interpolation.as_ffmpeg_str()
    ))
}

/// Builds filters that must run before resolution scaling.
#[must_use]
pub fn build_video_pre_scale_filters(config: &VideoFiltersConfig, is_image: bool) -> Vec<String> {
    build_video_pre_scale_filters_inner(config, None, is_image)
}

/// Builds pre-scale filters including any configured external 3D LUT.
#[must_use]
pub fn build_video_pre_scale_filters_for_config(
    config: &ConversionConfig,
    is_image: bool,
) -> Vec<String> {
    build_video_pre_scale_filters_inner(&config.video_filters, build_lut3d_filter(config), is_image)
}

fn build_video_pre_scale_filters_inner(
    config: &VideoFiltersConfig,
    lut3d_filter: Option<String>,
    is_image: bool,
) -> Vec<String> {
    let mut filters = Vec::new();

    if let Some(lut) = build_color_lut_filter(config) {
        filters.push(lut);
    }
    if config.hue.enabled {
        filters.push(format!("hue=h={}", config.hue.value));
    }
    if config.temperature.enabled {
        filters.push(format!(
            "colortemperature=temperature={}:mix={}:pl={}",
            config.temperature.value,
            format_filter_float(1.0),
            format_filter_float(1.0)
        ));
    }
    if let Some(lut3d) = lut3d_filter {
        filters.push(lut3d);
    }
    if config.denoise_enabled
        && let Some(denoise) =
            build_denoise_filter(config.denoise_mode, config.denoise_strength, is_image)
    {
        filters.push(denoise);
    }
    if config.detelecine_enabled && !is_image {
        filters.push("fieldmatch".to_string());
        filters.push("decimate".to_string());
    }
    if matches!(
        config.deinterlace,
        DeinterlaceMode::Auto | DeinterlaceMode::On
    ) && !is_image
    {
        let deint = match config.deinterlace {
            DeinterlaceMode::Auto => "interlaced",
            DeinterlaceMode::On => "all",
            DeinterlaceMode::Off => unreachable!("guarded by matches"),
        };
        filters.push(format!("bwdif=mode=send_frame:parity=auto:deint={deint}"));
    }

    if config.stabilization_enabled && !is_image {
        filters.push("deshake=rx=16:ry=16:edge=mirror".to_string());
    }
    if config.deblock.enabled {
        filters.push(build_deblock_filter(config.deblock.value));
    }

    filters
}

/// Builds filters that must run after resolution scaling.
#[must_use]
pub fn build_video_post_scale_filters(config: &VideoFiltersConfig) -> Vec<String> {
    let mut filters = Vec::new();

    if config.sharpen.enabled {
        match config.sharpen_mode {
            SharpenMode::Standard => {
                filters.push(format!(
                    "unsharp=luma_msize_x=5:luma_msize_y=5:luma_amount={}:chroma_amount={}",
                    format_filter_float(f64::from(config.sharpen.value) / 40.0),
                    format_filter_float(0.0)
                ));
            }
            SharpenMode::Adaptive => {
                // FFmpeg's `cas` interpolates its weight divisor linearly toward the pole at 4.01
                // (`1 / (1 - 4 / 4.01)` ~= 401x gain at strength=1.0), amplifying minor 8-bit
                // compression differences into rainbow contours. Scaling 0..=100% into 0.0..=0.75
                // keeps peak adaptive gain well below the distortion threshold.
                filters.push(format!(
                    "cas=strength={}",
                    format_filter_float(f64::from(config.sharpen.value) * 0.0075)
                ));
            }
        }
    }
    if config.gaussian_blur.enabled {
        filters.push(format!(
            "gblur=sigma={}:steps=1",
            format_filter_float(f64::from(config.gaussian_blur.value).mul_add(0.199, 0.1))
        ));
    }
    if config.deband.enabled {
        let threshold =
            format_filter_float(f64::from(config.deband.value).mul_add(0.000_78, 0.002));
        filters.push(format!(
            "deband=1thr={threshold}:2thr={threshold}:3thr={threshold}:4thr={threshold}:range=16:blur=1:coupling=0"
        ));
    }
    if config.vignette.enabled {
        let denominator = 8.0_f64.mul_add(-(f64::from(config.vignette.value) / 100.0), 12.0);
        filters.push(format!(
            "vignette=angle=PI/{}:mode=forward:dither=1",
            format_filter_float(denominator)
        ));
    }
    if config.grayscale {
        filters.push("hue=s=0".to_string());
    }

    filters
}

/// Appends video `fade` transitions when active.
pub fn append_video_fade_filters(
    chain: &mut Vec<String>,
    filters: &VideoFiltersConfig,
    output_duration_seconds: Option<f64>,
) {
    append_video_fade_filters_with_seek(chain, filters, output_duration_seconds, None);
}

/// Appends video `fade` transitions adjusted for a preview seek offset inside the output clip.
pub fn append_video_fade_filters_with_seek(
    chain: &mut Vec<String>,
    filters: &VideoFiltersConfig,
    output_duration_seconds: Option<f64>,
    seek_offset_seconds: Option<f64>,
) {
    append_fade_filters_with_seek(
        chain,
        "fade",
        "setpts",
        filters.fade_in_tenths,
        filters.fade_out_tenths,
        output_duration_seconds,
        seek_offset_seconds,
    );
}

/// Builds the audio effects chain in the approved order.
#[must_use]
pub fn build_audio_effect_filters(config: &ConversionConfig) -> Vec<String> {
    build_audio_effect_filters_with_duration(config, None)
}

/// Builds the audio effects chain with an optional output duration for fade-out.
#[must_use]
pub fn build_audio_effect_filters_with_duration(
    config: &ConversionConfig,
    output_duration_seconds: Option<f64>,
) -> Vec<String> {
    build_audio_effect_filters_with_timing(config, output_duration_seconds, None)
}

/// Builds the audio effects chain with an optional output duration and preview seek offset.
#[must_use]
pub fn build_audio_effect_filters_with_timing(
    config: &ConversionConfig,
    output_duration_seconds: Option<f64>,
    seek_offset_seconds: Option<f64>,
) -> Vec<String> {
    let filters = &config.audio_filters;
    let mut chain = Vec::new();

    append_audio_repair_filters(&mut chain, filters);
    append_audio_spectral_filters(&mut chain, filters);
    if filters.compressor_enabled {
        chain.push(build_compressor_filter(filters.compressor_strength));
    }
    if filters.dynamic_normalize_enabled {
        chain.push(build_dynaudnorm_filter(filters.dynamic_normalize_strength).to_string());
    }
    if config.audio_normalize {
        chain.push(format!(
            "loudnorm=I={}:TP=-1.5:LRA=11",
            filters.loudnorm_preset.lufs()
        ));
    }
    if (config.audio_volume - 100.0).abs() > crate::types::VOLUME_EPSILON {
        chain.push(format!(
            "volume={}",
            format_filter_float(config.audio_volume / 100.0)
        ));
    }
    if is_speed_active(config) && (25..=400).contains(&config.speed.value) {
        push_atempo_filters(&mut chain, config.speed.value);
    }
    append_fade_filters_with_seek(
        &mut chain,
        "afade",
        "asetpts",
        filters.fade_in_tenths,
        filters.fade_out_tenths,
        output_duration_seconds,
        seek_offset_seconds,
    );
    if filters.stereo_width.enabled && filters.stereo_width.value != 100 {
        let side_level = (f64::from(filters.stereo_width.value) / 100.0).clamp(0.015_625, 2.0);
        chain.push(format!(
            "stereotools=mode=lr>ms:slev={}:mlev={}",
            format_filter_float(side_level),
            format_filter_float(1.0)
        ));
        chain.push("stereotools=mode=ms>lr".to_string());
    }
    if filters.limiter.enabled {
        let limit = 10_f64.powf(f64::from(filters.limiter.value) / 20.0);
        chain.push(format!(
            "alimiter=limit={}:attack={}:release={}:level=0:latency=1",
            format_filter_float(limit),
            format_filter_float(5.0),
            format_filter_float(50.0)
        ));
    }

    chain
}

fn append_audio_repair_filters(chain: &mut Vec<String>, filters: &AudioFiltersConfig) {
    if filters.silence_remove.enabled {
        let db = filters.silence_remove.value;
        chain.push(format!(
            "silenceremove=start_periods=1:start_duration=0.020:start_threshold={db}dB:stop_periods=-1:stop_duration=0.250:stop_threshold={db}dB:stop_silence=0.050:detection=rms"
        ));
    }
    if filters.de_click.enabled {
        let threshold = f64::from(filters.de_click.value).mul_add(-0.09, 10.0);
        chain.push(format!(
            "adeclick=window=55:overlap=75:threshold={}:burst=2",
            format_filter_float(threshold)
        ));
    }
}

fn append_audio_spectral_filters(chain: &mut Vec<String>, filters: &AudioFiltersConfig) {
    if filters.high_pass.enabled {
        chain.push(format!(
            "highpass=frequency={}:poles=2:width_type=q:width={}",
            format_filter_float(f64::from(filters.high_pass.value)),
            format_filter_float(0.707)
        ));
    }
    if filters.low_pass.enabled {
        chain.push(format!(
            "lowpass=frequency={}:poles=2:width_type=q:width={}",
            format_filter_float(f64::from(filters.low_pass.value)),
            format_filter_float(0.707)
        ));
    }
    if filters.noise_reduction.enabled {
        chain.push(format!(
            "afftdn=noise_reduction={}:noise_floor={}:residual_floor={}:noise_type=white:track_noise=0",
            format_filter_float(f64::from(filters.noise_reduction.value)),
            format_filter_float(-50.0),
            format_filter_float(-38.0)
        ));
    }
    if filters.de_esser.enabled {
        chain.push(format!(
            "deesser=i={}:m={}:f={}:s=o",
            format_filter_float(f64::from(filters.de_esser.value) / 100.0),
            format_filter_float(0.5),
            format_filter_float(0.5)
        ));
    }
    if filters.bass.enabled {
        chain.push(format!(
            "bass=gain={}:frequency={}:width_type=q:width={}",
            format_filter_float(f64::from(filters.bass.value)),
            format_filter_float(100.0),
            format_filter_float(0.5)
        ));
    }
    if filters.treble.enabled {
        chain.push(format!(
            "treble=gain={}:frequency={}:width_type=q:width={}",
            format_filter_float(f64::from(filters.treble.value)),
            format_filter_float(3000.0),
            format_filter_float(0.5)
        ));
    }
}

const fn build_dynaudnorm_filter(strength: FilterStrength) -> &'static str {
    match strength {
        FilterStrength::Low => {
            "dynaudnorm=framelen=500:gausssize=31:maxgain=5.0:peak=0.950:altboundary=1"
        }
        FilterStrength::Medium => {
            "dynaudnorm=framelen=300:gausssize=21:maxgain=10.0:peak=0.950:altboundary=1"
        }
        FilterStrength::High => {
            "dynaudnorm=framelen=150:gausssize=15:maxgain=15.0:peak=0.950:altboundary=1"
        }
    }
}

/// Validates playback speed constraints against container, stream copy, and subtitles.
///
/// # Errors
///
/// Returns [`ConversionError`] when speed is out of range (`25..=400`) or
/// incompatible with still images, copied streams, or selectable subtitles.
pub fn validate_speed_constraints(config: &ConversionConfig) -> Result<(), ConversionError> {
    validate_u32(config.speed, 25, 400, "Speed")?;
    if !is_speed_active(config) {
        return Ok(());
    }
    let is_audio_only = crate::utils::is_audio_only_container(&config.container);
    let is_image = is_image_container(&config.container);
    if is_image {
        return Err(ConversionError::InvalidInput(
            "Speed control cannot be used for image output".to_string(),
        ));
    }
    if is_audio_only {
        if config.copies_audio() {
            return Err(ConversionError::InvalidInput(
                "Speed control requires audio re-encoding".to_string(),
            ));
        }
    } else {
        if config.copies_video()
            || (config.copies_audio() && !config.selected_audio_tracks.is_empty())
        {
            return Err(ConversionError::InvalidInput(
                "Speed control requires re-encoding video and selected audio tracks".to_string(),
            ));
        }
        if !config.selected_subtitle_tracks.is_empty()
            || !config.external_subtitle_tracks.is_empty()
        {
            return Err(ConversionError::InvalidInput(
                "Speed control cannot be used with selectable subtitle tracks".to_string(),
            ));
        }
    }
    Ok(())
}

/// Validates active media filters against UI ranges and output constraints.
///
/// # Errors
///
/// Returns [`ConversionError`] when a filter is active for an incompatible
/// output mode or when a value is outside the accepted UI range.
pub fn validate_media_filters(config: &ConversionConfig) -> Result<(), ConversionError> {
    let is_audio_only = crate::utils::is_audio_only_container(&config.container);
    let is_image = is_image_container(&config.container);
    let supports_audio = container_supports_audio(&config.container);

    let has_visual_filters =
        has_active_video_filters(&config.video_filters) || has_active_lut3d(config);
    if (config.copies_video() && has_visual_filters)
        || (config.copies_audio() && has_active_audio_filters(config))
    {
        return Err(ConversionError::InvalidInput(
            "Media filters require re-encode mode; disable filters before stream copy".to_string(),
        ));
    }
    if is_audio_only && has_visual_filters {
        return Err(ConversionError::InvalidInput(
            "Video filters cannot be used with audio-only output".to_string(),
        ));
    }
    if !supports_audio && has_active_audio_filters(config) {
        return Err(ConversionError::InvalidInput(
            "Audio filters cannot be used with an output that has no audio stream".to_string(),
        ));
    }
    if is_image && config.video_filters.deinterlace != DeinterlaceMode::Off {
        return Err(ConversionError::InvalidInput(
            "Deinterlace cannot be used for image output".to_string(),
        ));
    }
    if is_image && config.video_filters.detelecine_enabled {
        return Err(ConversionError::InvalidInput(
            "Detelecine requires video output".to_string(),
        ));
    }
    if config.video_filters.detelecine_enabled
        && config.video_filters.deinterlace == DeinterlaceMode::On
    {
        return Err(ConversionError::InvalidInput(
            "Detelecine cannot be combined with forced Deinterlace On".to_string(),
        ));
    }
    if is_image
        && config.video_filters.denoise_enabled
        && config.video_filters.denoise_mode == DenoiseMode::Temporal
    {
        return Err(ConversionError::InvalidInput(
            "Temporal denoise requires video output".to_string(),
        ));
    }

    if is_image && config.video_filters.stabilization_enabled {
        return Err(ConversionError::InvalidInput(
            "Stabilization requires video output".to_string(),
        ));
    }
    if is_image
        && (config.video_filters.fade_in_tenths.enabled
            || config.video_filters.fade_out_tenths.enabled)
    {
        return Err(ConversionError::InvalidInput(
            "Fade transitions require video output".to_string(),
        ));
    }
    if let Some(lut) = &config.lut3d
        && lut.enabled
        && lut.path.trim().is_empty()
    {
        return Err(ConversionError::InvalidInput(
            "3D LUT file path cannot be empty".to_string(),
        ));
    }

    validate_speed_constraints(config)?;
    validate_video_filters(&config.video_filters)?;
    validate_audio_filters(&config.audio_filters)
}

fn push_atempo_filters(chain: &mut Vec<String>, speed_percent: u32) {
    if !(25..=400).contains(&speed_percent) {
        return;
    }
    let mut remaining_percent = speed_percent;
    while remaining_percent < 50 {
        chain.push("atempo=0.500000".to_string());
        remaining_percent *= 2;
    }
    let tempo = f64::from(remaining_percent) / 100.0;
    chain.push(format!("atempo={tempo:.6}"));
}

fn append_fade_filters_with_seek(
    chain: &mut Vec<String>,
    filter_name: &str,
    pts_filter: &str,
    fade_in: FilterValue<u32>,
    fade_out: FilterValue<u32>,
    output_duration_seconds: Option<f64>,
    seek_offset_seconds: Option<f64>,
) {
    let offset = seek_offset_seconds.filter(|seconds| seconds.is_finite() && *seconds > 0.0);
    let mut fades = Vec::new();
    if fade_in.enabled && fade_in.value > 0 {
        let duration = f64::from(fade_in.value) / 10.0;
        if offset.is_none_or(|seconds| seconds < duration) {
            fades.push(format!(
                "{filter_name}=t=in:st=0:d={}",
                format_filter_float(duration)
            ));
        }
    }
    if fade_out.enabled
        && fade_out.value > 0
        && let Some(total) =
            output_duration_seconds.filter(|total| total.is_finite() && *total > 0.0)
    {
        let requested = f64::from(fade_out.value) / 10.0;
        let duration = requested.min(total);
        let start = (total - duration).max(0.0);
        fades.push(format!(
            "{filter_name}=t=out:st={}:d={}",
            format_filter_float(start),
            format_filter_float(duration)
        ));
    }
    if fades.is_empty() {
        return;
    }
    if let Some(offset_seconds) = offset {
        chain.push(format!(
            "{pts_filter}=PTS-STARTPTS+({offset_seconds:.6})/TB"
        ));
        chain.extend(fades);
        chain.push(format!("{pts_filter}=PTS-STARTPTS"));
    } else {
        chain.extend(fades);
    }
}

fn build_color_lut_filter(config: &VideoFiltersConfig) -> Option<String> {
    // maxval can be the limited-range white level. Recover the format's full
    // code-value maximum without narrowing 10/12/16-bit planes to eight bits.
    const MAXIMUM: &str = "st(0,pow(2,ceil(log(maxval+1)/log(2)))-1)";
    let color = config.color;
    let brightness = if color.brightness.enabled {
        color.brightness.value
    } else {
        0
    };
    let contrast = if color.contrast.enabled {
        color.contrast.value
    } else {
        100
    };
    let gamma = if color.gamma.enabled {
        color.gamma.value
    } else {
        100
    };
    let saturation = if color.saturation.enabled {
        color.saturation.value
    } else {
        100
    };
    if (brightness, contrast, gamma, saturation) == (0, 100, 100, 100) {
        // Even an identity LUT can negotiate an RGB/YUV conversion. Bypass the
        // entire filter when the effective controls leave the image unchanged.
        return None;
    }

    let y = if (brightness, contrast, gamma) == (0, 100, 100) {
        "val".to_string()
    } else {
        let b = format_filter_float(f64::from(brightness) / 100.0);
        let c = format_filter_float(f64::from(contrast) / 100.0);
        let linear = format!("val*{c}+ld(0)*({b}+0.5*(1-{c}))");
        if gamma == 100 {
            format!("{MAXIMUM};clip(round({linear}),0,ld(0))")
        } else {
            let g = format_filter_float(f64::from(gamma) / 100.0);
            format!("{MAXIMUM};clip(round(ld(0)*pow(clip(({linear})/ld(0),0,1),1/{g})),0,ld(0))")
        }
    };
    let chroma = if saturation == 100 {
        "val".to_string()
    } else {
        let s = format_filter_float(f64::from(saturation) / 100.0);
        format!("{MAXIMUM};clip(round((val-(ld(0)+1)/2)*{s}+(ld(0)+1)/2),0,ld(0))")
    };
    Some(format!("lutyuv=y='{y}':u='{chroma}':v='{chroma}':a=val"))
}

fn build_denoise_filter(
    mode: DenoiseMode,
    strength: FilterStrength,
    is_image: bool,
) -> Option<String> {
    match mode {
        DenoiseMode::Standard => Some(build_hqdn3d_filter(strength, is_image)),
        DenoiseMode::Temporal => (!is_image).then(|| build_atadenoise_filter(strength).to_string()),
        DenoiseMode::HighQuality => Some(build_nlmeans_filter(strength)),
    }
}

fn build_hqdn3d_filter(strength: FilterStrength, is_image: bool) -> String {
    let (luma_spatial, chroma_spatial, luma_tmp, chroma_tmp) = match strength {
        FilterStrength::Low => (1.5, 1.0, 3.0, 2.0),
        FilterStrength::Medium => (3.0, 2.25, 6.0, 4.5),
        FilterStrength::High => (6.0, 4.5, 9.0, 6.75),
    };
    let (luma_tmp, chroma_tmp) = if is_image {
        (0.0, 0.0)
    } else {
        (luma_tmp, chroma_tmp)
    };

    format!(
        "hqdn3d={}:{}:{}:{}",
        format_filter_float(luma_spatial),
        format_filter_float(chroma_spatial),
        format_filter_float(luma_tmp),
        format_filter_float(chroma_tmp)
    )
}

const fn build_atadenoise_filter(strength: FilterStrength) -> &'static str {
    match strength {
        FilterStrength::Low => {
            "atadenoise=0a=0.010:0b=0.020:1a=0.010:1b=0.020:2a=0.010:2b=0.020:s=5"
        }
        FilterStrength::Medium => {
            "atadenoise=0a=0.020:0b=0.040:1a=0.020:1b=0.040:2a=0.020:2b=0.040:s=9"
        }
        FilterStrength::High => {
            "atadenoise=0a=0.040:0b=0.080:1a=0.040:1b=0.080:2a=0.040:2b=0.080:s=11"
        }
    }
}

fn build_nlmeans_filter(strength: FilterStrength) -> String {
    let s = match strength {
        FilterStrength::Low => 1.5,
        FilterStrength::Medium => 3.0,
        FilterStrength::High => 6.0,
    };
    format!("nlmeans=s={}:p=7:r=11", format_filter_float(s))
}

fn build_deblock_filter(strength: u32) -> String {
    let filter_type = if strength <= 50 { "weak" } else { "strong" };
    let ratio = f64::from(strength) / 100.0;
    let alpha = format_filter_float(ratio.mul_add(0.160, 0.040));
    let beta = format_filter_float(ratio.mul_add(0.080, 0.020));
    format!(
        "deblock=filter={filter_type}:block=8:alpha={alpha}:beta={beta}:gamma={beta}:delta={beta}"
    )
}

fn build_compressor_filter(strength: FilterStrength) -> String {
    let (threshold, ratio, attack, release, makeup) = match strength {
        FilterStrength::Low => (0.250, 2.0, 20.0, 250.0, 1.0),
        FilterStrength::Medium => (0.125, 4.0, 10.0, 200.0, 1.5),
        FilterStrength::High => (0.0625, 8.0, 5.0, 150.0, 2.0),
    };

    format!(
        "acompressor=mode=downward:threshold={}:ratio={}:attack={}:release={}:makeup={}:knee={}:link=average:detection=rms:mix={}",
        format_filter_float(threshold),
        format_filter_float(ratio),
        format_filter_float(attack),
        format_filter_float(release),
        format_filter_float(makeup),
        format_filter_float(2.828),
        format_filter_float(1.0)
    )
}

fn validate_video_filters(filters: &VideoFiltersConfig) -> Result<(), ConversionError> {
    validate_i32(filters.color.brightness, -100, 100, "Brightness")?;
    validate_u32(filters.color.contrast, 0, 200, "Contrast")?;
    validate_u32(filters.color.saturation, 0, 300, "Saturation")?;
    validate_u32(filters.color.gamma, 10, 300, "Gamma")?;
    validate_i32(filters.hue, -180, 180, "Hue")?;
    validate_u32(filters.temperature, 2000, 12_000, "Temperature")?;
    validate_u32(filters.sharpen, 0, 100, "Sharpen")?;
    validate_u32(filters.gaussian_blur, 0, 100, "Gaussian blur")?;
    validate_u32(filters.deband, 0, 100, "Deband")?;
    validate_u32(filters.deblock, 0, 100, "Deblock")?;
    validate_u32(filters.vignette, 0, 100, "Vignette")?;
    if filters.lens_correction.enabled {
        if !(-100..=100).contains(&filters.lens_correction.k1) {
            return Err(ConversionError::InvalidInput(
                "Lens correction k1 must be between -100 and 100".to_string(),
            ));
        }
        if !(-100..=100).contains(&filters.lens_correction.k2) {
            return Err(ConversionError::InvalidInput(
                "Lens correction k2 must be between -100 and 100".to_string(),
            ));
        }
    }
    if filters.delogo.enabled && (filters.delogo.width == 0 || filters.delogo.height == 0) {
        return Err(ConversionError::InvalidInput(
            "Delogo width and height must be at least 1".to_string(),
        ));
    }
    validate_u32(filters.fade_in_tenths, 1, 300, "Video fade-in")?;
    validate_u32(filters.fade_out_tenths, 1, 300, "Video fade-out")
}

fn validate_audio_filters(filters: &AudioFiltersConfig) -> Result<(), ConversionError> {
    validate_i32(filters.limiter, -12, 0, "Limiter")?;
    validate_i32(filters.bass, -20, 20, "Bass")?;
    validate_i32(filters.treble, -20, 20, "Treble")?;
    validate_u32(filters.high_pass, 20, 2000, "High-pass")?;
    validate_u32(filters.low_pass, 1000, 20_000, "Low-pass")?;
    if filters.high_pass.enabled
        && filters.low_pass.enabled
        && filters.high_pass.value + 100 > filters.low_pass.value
    {
        return Err(ConversionError::InvalidInput(
            "High-pass and low-pass filters require at least 100 Hz of separation".to_string(),
        ));
    }
    validate_u32(filters.noise_reduction, 1, 30, "Noise reduction")?;
    validate_u32(filters.de_esser, 0, 100, "De-esser")?;
    validate_u32(filters.stereo_width, 0, 200, "Stereo width")?;
    validate_i32(
        filters.silence_remove,
        -80,
        -10,
        "Silence removal threshold",
    )?;
    validate_u32(filters.de_click, 0, 100, "De-click sensitivity")?;
    validate_u32(filters.fade_in_tenths, 1, 300, "Audio fade-in")?;
    validate_u32(filters.fade_out_tenths, 1, 300, "Audio fade-out")
}

fn validate_i32(
    filter: FilterValue<i32>,
    min: i32,
    max: i32,
    label: &str,
) -> Result<(), ConversionError> {
    if filter.enabled && !(min..=max).contains(&filter.value) {
        return Err(ConversionError::InvalidInput(format!(
            "{label} must be between {min} and {max}"
        )));
    }
    Ok(())
}

fn validate_u32(
    filter: FilterValue<u32>,
    min: u32,
    max: u32,
    label: &str,
) -> Result<(), ConversionError> {
    if filter.enabled && !(min..=max).contains(&filter.value) {
        return Err(ConversionError::InvalidInput(format!(
            "{label} must be between {min} and {max}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{AudioFiltersConfig, VideoColorFiltersConfig};

    #[test]
    fn stabilization_emits_single_pass_filter_and_requires_video_reencode() {
        let filters: VideoFiltersConfig =
            serde_json::from_value(serde_json::json!({"stabilizationEnabled": true})).unwrap();
        assert_eq!(
            build_video_pre_scale_filters(&filters, false),
            ["deshake=rx=16:ry=16:edge=mirror"]
        );
        assert!(build_video_pre_scale_filters(&filters, true).is_empty());
        for (mode, container) in [("copy", "mp4"), ("reencode", "png"), ("reencode", "wav")] {
            let mut config = test_config();
            config.video_filters = filters;
            config.processing_mode = mode.into();
            config.container = container.into();
            assert!(
                validate_media_filters(&config).is_err(),
                "accepted {mode}/{container}"
            );
        }
    }

    #[test]
    fn default_video_filters_emit_empty_chains() {
        let config = VideoFiltersConfig::default();

        assert!(build_video_pre_scale_filters(&config, false).is_empty());
        assert!(build_video_post_scale_filters(&config).is_empty());
    }

    #[test]
    fn color_adjustments_are_combined_in_stable_order() {
        let config = VideoFiltersConfig {
            color: VideoColorFiltersConfig {
                brightness: FilterValue {
                    enabled: true,
                    value: 10,
                },
                contrast: FilterValue {
                    enabled: true,
                    value: 115,
                },
                saturation: FilterValue {
                    enabled: true,
                    value: 90,
                },
                gamma: FilterValue {
                    enabled: true,
                    value: 105,
                },
            },
            ..VideoFiltersConfig::default()
        };

        let filters = build_video_pre_scale_filters(&config, false);
        assert_eq!(filters.len(), 1);
        assert!(filters[0].starts_with("lutyuv=y="));
        assert!(filters[0].contains("val*1.150+ld(0)*(0.100+0.5*(1-1.150))"));
        assert!(filters[0].contains("1/1.050"));
        assert!(filters[0].contains("(val-(ld(0)+1)/2)*0.900"));
        assert!(filters[0].ends_with(":a=val"));
    }

    #[test]
    fn neutral_color_controls_and_disabled_drafts_do_not_build_a_filter() {
        let mut config = VideoFiltersConfig::default();
        config.color.brightness.enabled = true;
        config.color.contrast.enabled = true;
        config.color.gamma.enabled = true;
        config.color.saturation.enabled = true;
        assert!(build_video_pre_scale_filters(&config, false).is_empty());
        config.color.brightness = FilterValue {
            enabled: false,
            value: 90,
        };
        config.color.contrast = FilterValue {
            enabled: false,
            value: 250,
        };
        config.color.gamma = FilterValue {
            enabled: false,
            value: 10,
        };
        config.color.saturation = FilterValue {
            enabled: false,
            value: 0,
        };
        assert!(build_video_pre_scale_filters(&config, true).is_empty());
    }

    #[test]
    fn linear_luma_and_saturation_leave_other_planes_untouched() {
        let mut config = VideoFiltersConfig::default();
        config.color.brightness = FilterValue {
            enabled: true,
            value: 10,
        };
        let filter = build_video_pre_scale_filters(&config, false).join(",");
        assert!(filter.contains("clip(round(val*1.000+ld(0)*(0.100+0.5*(1-1.000))),0,ld(0))"));
        assert!(!filter.contains("pow(clip("));
        assert!(filter.ends_with(":u='val':v='val':a=val"));
        config.color.brightness.enabled = false;
        config.color.saturation = FilterValue {
            enabled: true,
            value: 120,
        };
        let filter = build_video_pre_scale_filters(&config, false).join(",");
        assert!(filter.starts_with("lutyuv=y='val':"));
    }

    #[test]
    fn image_denoise_zeroes_temporal_values() {
        let config = VideoFiltersConfig {
            denoise_enabled: true,
            denoise_strength: FilterStrength::Medium,
            ..VideoFiltersConfig::default()
        };

        assert_eq!(
            build_video_pre_scale_filters(&config, true),
            vec!["hqdn3d=3.000:2.250:0.000:0.000"]
        );
    }

    #[test]
    fn limiter_is_last_audio_filter() {
        let config = ConversionConfig {
            audio_filters: AudioFiltersConfig {
                bass: FilterValue {
                    enabled: true,
                    value: 6,
                },
                limiter: FilterValue {
                    enabled: true,
                    value: -1,
                },
                ..AudioFiltersConfig::default()
            },
            ..test_config()
        };

        let chain = build_audio_effect_filters(&config);

        assert_eq!(
            chain.last().map(String::as_str),
            Some("alimiter=limit=0.891:attack=5.000:release=50.000:level=0:latency=1")
        );
    }

    #[test]
    fn validation_rejects_invalid_brightness() {
        let config = ConversionConfig {
            video_filters: VideoFiltersConfig {
                color: VideoColorFiltersConfig {
                    brightness: FilterValue {
                        enabled: true,
                        value: 101,
                    },
                    ..VideoColorFiltersConfig::default()
                },
                ..VideoFiltersConfig::default()
            },
            ..test_config()
        };

        assert!(validate_media_filters(&config).is_err());
    }

    #[test]
    fn adaptive_sharpen_emits_cas_and_standard_keeps_unsharp() {
        let mut config = VideoFiltersConfig {
            sharpen: FilterValue {
                enabled: true,
                value: 65,
            },
            sharpen_mode: SharpenMode::Standard,
            ..VideoFiltersConfig::default()
        };
        assert_eq!(
            build_video_post_scale_filters(&config),
            vec!["unsharp=luma_msize_x=5:luma_msize_y=5:luma_amount=1.625:chroma_amount=0.000"]
        );

        config.sharpen_mode = SharpenMode::Adaptive;
        assert_eq!(
            build_video_post_scale_filters(&config),
            vec!["cas=strength=0.487"]
        );

        config.sharpen.value = 100;
        assert_eq!(
            build_video_post_scale_filters(&config),
            vec!["cas=strength=0.750"]
        );
    }

    #[test]
    fn denoise_modes_emit_expected_filters_and_validate_temporal_on_images() {
        for (strength, ata, nlm) in [
            (
                FilterStrength::Low,
                "atadenoise=0a=0.010:0b=0.020:1a=0.010:1b=0.020:2a=0.010:2b=0.020:s=5",
                "nlmeans=s=1.500:p=7:r=11",
            ),
            (
                FilterStrength::Medium,
                "atadenoise=0a=0.020:0b=0.040:1a=0.020:1b=0.040:2a=0.020:2b=0.040:s=9",
                "nlmeans=s=3.000:p=7:r=11",
            ),
            (
                FilterStrength::High,
                "atadenoise=0a=0.040:0b=0.080:1a=0.040:1b=0.080:2a=0.040:2b=0.080:s=11",
                "nlmeans=s=6.000:p=7:r=11",
            ),
        ] {
            let temporal = VideoFiltersConfig {
                denoise_enabled: true,
                denoise_mode: DenoiseMode::Temporal,
                denoise_strength: strength,
                ..VideoFiltersConfig::default()
            };
            assert_eq!(build_video_pre_scale_filters(&temporal, false), vec![ata]);
            assert!(build_video_pre_scale_filters(&temporal, true).is_empty());

            let hq = VideoFiltersConfig {
                denoise_enabled: true,
                denoise_mode: DenoiseMode::HighQuality,
                denoise_strength: strength,
                ..VideoFiltersConfig::default()
            };
            assert_eq!(build_video_pre_scale_filters(&hq, false), vec![nlm]);
            assert_eq!(build_video_pre_scale_filters(&hq, true), vec![nlm]);
        }

        let mut config = test_config();
        config.container = "png".to_string();
        config.video_codec = "png".to_string();
        config.video_filters.denoise_enabled = true;
        config.video_filters.denoise_mode = DenoiseMode::Temporal;
        assert!(validate_media_filters(&config).is_err());

        config.video_filters.denoise_enabled = false;
        assert!(validate_media_filters(&config).is_ok());

        config.video_filters.denoise_enabled = true;
        config.video_filters.denoise_mode = DenoiseMode::HighQuality;
        assert!(validate_media_filters(&config).is_ok());
    }

    #[test]
    fn deblock_emits_weak_and_strong_thresholds_and_validates_bounds() {
        let mut config = VideoFiltersConfig {
            deblock: FilterValue {
                enabled: true,
                value: 25,
            },
            ..VideoFiltersConfig::default()
        };
        assert_eq!(
            build_video_pre_scale_filters(&config, false),
            vec!["deblock=filter=weak:block=8:alpha=0.080:beta=0.040:gamma=0.040:delta=0.040"]
        );

        config.deblock.value = 50;
        assert_eq!(
            build_video_pre_scale_filters(&config, false),
            vec!["deblock=filter=weak:block=8:alpha=0.120:beta=0.060:gamma=0.060:delta=0.060"]
        );

        config.deblock.value = 51;
        assert!(
            build_video_pre_scale_filters(&config, false)[0]
                .starts_with("deblock=filter=strong:block=8:")
        );

        config.deblock.value = 100;
        assert_eq!(
            build_video_pre_scale_filters(&config, true),
            vec!["deblock=filter=strong:block=8:alpha=0.200:beta=0.100:gamma=0.100:delta=0.100"]
        );

        let mut task = test_config();
        task.video_filters.deblock = FilterValue {
            enabled: true,
            value: 101,
        };
        assert!(validate_media_filters(&task).is_err());
    }

    #[test]
    fn detelecine_emits_before_bwdif_and_rejects_forced_deinterlace_and_images() {
        let filters = VideoFiltersConfig {
            detelecine_enabled: true,
            deinterlace: DeinterlaceMode::Auto,
            ..VideoFiltersConfig::default()
        };
        assert_eq!(
            build_video_pre_scale_filters(&filters, false),
            vec![
                "fieldmatch",
                "decimate",
                "bwdif=mode=send_frame:parity=auto:deint=interlaced"
            ]
        );
        assert!(build_video_pre_scale_filters(&filters, true).is_empty());

        let mut config = test_config();
        config.video_filters = filters;
        assert!(validate_media_filters(&config).is_ok());

        config.video_filters.deinterlace = DeinterlaceMode::On;
        assert!(validate_media_filters(&config).is_err());

        config.video_filters.deinterlace = DeinterlaceMode::Off;
        config.container = "jpg".to_string();
        config.video_codec = "mjpeg".to_string();
        assert!(validate_media_filters(&config).is_err());
    }

    #[test]
    fn lens_correction_bypasses_neutral_zero_and_validates_bounds() {
        let mut filters = VideoFiltersConfig::default();
        filters.lens_correction.enabled = true;
        assert_eq!(build_lens_correction_filter(&filters), None);

        filters.lens_correction.k1 = -25;
        filters.lens_correction.k2 = 50;
        assert_eq!(
            build_lens_correction_filter(&filters),
            Some("lenscorrection=cx=0.500:cy=0.500:k1=-0.250:k2=0.500:i=bilinear".to_string())
        );

        for (k1, k2) in [(-101, 0), (101, 0), (0, -101), (0, 101)] {
            let mut config = test_config();
            config.video_filters.lens_correction = crate::types::LensCorrectionConfig {
                enabled: true,
                k1,
                k2,
            };
            assert!(validate_media_filters(&config).is_err());
        }
    }

    #[test]
    fn delogo_clamps_within_frame_dimensions_and_validates_nonzero_size() {
        let mut config = test_config();
        config.video_filters.delogo = crate::types::DelogoConfig {
            enabled: true,
            x: 0,
            y: 0,
            width: 500,
            height: 400,
        };
        assert_eq!(
            build_delogo_filter(&config, Some((100, 80))),
            Some("delogo=x=1:y=1:w=98:h=78".to_string())
        );

        config.video_filters.delogo.x = 200;
        config.video_filters.delogo.y = 200;
        assert_eq!(
            build_delogo_filter(&config, Some((100, 80))),
            Some("delogo=x=98:y=78:w=1:h=1".to_string())
        );
        assert_eq!(
            build_delogo_filter(&config, None),
            Some("delogo=x=200:y=200:w=500:h=400".to_string())
        );
        assert_eq!(build_delogo_filter(&config, Some((2, 100))), None);
        assert_eq!(build_delogo_filter(&config, Some((100, 2))), None);

        config.video_filters.delogo.width = 0;
        assert!(validate_media_filters(&config).is_err());

        config.video_filters.delogo.width = 10;
        config.processing_mode = "copy".to_string();
        assert!(validate_media_filters(&config).is_err());

        config.processing_mode = "reencode".to_string();
        config.container = "wav".to_string();
        assert!(validate_media_filters(&config).is_err());
    }

    #[test]
    fn lut3d_builds_escaped_filter_and_validates_path_and_modes() {
        let mut config = test_config();
        config.lut3d = Some(crate::types::Lut3dConfig {
            enabled: true,
            path: "C:\\LUTs\\John's [film],v1.cube".to_string(),
            interpolation: crate::types::Lut3dInterpolation::Pyramid,
        });
        assert_eq!(
            build_lut3d_filter(&config),
            Some(
                r"lut3d=file=C\\:\\\\LUTs\\\\John\\\'s\\\ \[film\]\,v1.cube:interp=pyramid"
                    .to_string()
            )
        );
        assert!(has_active_lut3d(&config));
        assert!(validate_media_filters(&config).is_ok());

        config.processing_mode = "copyVideo".to_string();
        assert!(validate_media_filters(&config).is_err());

        config.processing_mode = "reencode".to_string();
        config.container = "mp3".to_string();
        assert!(validate_media_filters(&config).is_err());

        config.container = "mp4".to_string();
        config.lut3d.as_mut().unwrap().path = "   ".to_string();
        assert_eq!(build_lut3d_filter(&config), None);
        assert!(validate_media_filters(&config).is_err());
    }

    #[test]
    fn speed_validation_enforces_range_copy_subtitles_and_image_constraints() {
        let mut config = test_config();
        config.speed = FilterValue {
            enabled: true,
            value: 200,
        };
        assert!(validate_media_filters(&config).is_ok());

        for invalid in [0, 24, 401] {
            config.speed.value = invalid;
            assert!(validate_media_filters(&config).is_err(), "{invalid}");
        }

        config.speed.value = 150;
        config.container = "png".to_string();
        config.video_codec = "png".to_string();
        assert!(validate_media_filters(&config).is_err());

        config.container = "mp4".to_string();
        config.video_codec = "libx264".to_string();
        config.processing_mode = "copyVideo".to_string();
        assert!(validate_media_filters(&config).is_err());

        // Copy audio is only blocked when audio tracks are actually selected.
        config.processing_mode = "copyAudio".to_string();
        config.selected_audio_tracks = vec![];
        assert!(validate_media_filters(&config).is_ok());
        config.selected_audio_tracks = vec![1];
        assert!(validate_media_filters(&config).is_err());

        // Audio-only requires audio reencode.
        config.container = "mp3".to_string();
        config.audio_codec = "mp3".to_string();
        assert!(validate_media_filters(&config).is_err());
        config.processing_mode = "reencode".to_string();
        assert!(validate_media_filters(&config).is_ok());

        // Selectable subtitles cannot combine with speed, but burn-in can.
        config.container = "mkv".to_string();
        config.selected_subtitle_tracks = vec![2];
        assert!(validate_media_filters(&config).is_err());
        config.selected_subtitle_tracks.clear();
        config
            .external_subtitle_tracks
            .push(crate::types::ExternalSubtitleTrack {
                path: "sub.srt".to_string(),
                ..Default::default()
            });
        assert!(validate_media_filters(&config).is_err());
        config.external_subtitle_tracks.clear();
        config.subtitle_burn_path = Some("burn.srt".to_string());
        assert!(validate_media_filters(&config).is_ok());
    }

    #[test]
    fn audio_atempo_chains_and_afade_clamps_in_order() {
        let mut config = test_config();
        config.speed = FilterValue {
            enabled: true,
            value: 25,
        };
        assert_eq!(
            build_audio_effect_filters(&config),
            vec!["atempo=0.500000", "atempo=0.500000"]
        );

        config.speed.value = 30;
        assert_eq!(
            build_audio_effect_filters(&config),
            vec!["atempo=0.500000", "atempo=0.600000"]
        );

        config.speed.value = 150;
        config.audio_filters.fade_in_tenths = FilterValue {
            enabled: true,
            value: 10,
        };
        config.audio_filters.fade_out_tenths = FilterValue {
            enabled: true,
            value: 50,
        };
        config.audio_filters.limiter = FilterValue {
            enabled: true,
            value: -1,
        };
        let chain = build_audio_effect_filters_with_duration(&config, Some(3.0));
        assert_eq!(
            chain,
            vec![
                "atempo=1.500000",
                "afade=t=in:st=0:d=1.000",
                "afade=t=out:st=0.000:d=3.000",
                "alimiter=limit=0.891:attack=5.000:release=50.000:level=0:latency=1",
            ]
        );

        for bad in [0, 301] {
            let mut bad_cfg = test_config();
            bad_cfg.video_filters.fade_in_tenths = FilterValue {
                enabled: true,
                value: bad,
            };
            assert!(validate_media_filters(&bad_cfg).is_err());

            let mut bad_audio = test_config();
            bad_audio.audio_filters.fade_out_tenths = FilterValue {
                enabled: true,
                value: bad,
            };
            assert!(validate_media_filters(&bad_audio).is_err());
        }

        let mut img_fade = test_config();
        img_fade.container = "png".to_string();
        img_fade.video_codec = "png".to_string();
        img_fade.video_filters.fade_in_tenths.enabled = true;
        assert!(validate_media_filters(&img_fade).is_err());
    }

    #[test]
    fn loudnorm_presets_and_dynaudnorm_emit_expected_settings() {
        let mut config = test_config();
        config.audio_normalize = true;
        for (preset, expected) in [
            (
                crate::types::LoudnormPreset::Web14,
                "loudnorm=I=-14:TP=-1.5:LRA=11",
            ),
            (
                crate::types::LoudnormPreset::Standard16,
                "loudnorm=I=-16:TP=-1.5:LRA=11",
            ),
            (
                crate::types::LoudnormPreset::Broadcast23,
                "loudnorm=I=-23:TP=-1.5:LRA=11",
            ),
        ] {
            config.audio_filters.loudnorm_preset = preset;
            assert_eq!(build_audio_effect_filters(&config), vec![expected]);
        }

        config.audio_normalize = false;
        config.audio_filters.dynamic_normalize_enabled = true;
        for (strength, expected) in [
            (
                FilterStrength::Low,
                "dynaudnorm=framelen=500:gausssize=31:maxgain=5.0:peak=0.950:altboundary=1",
            ),
            (
                FilterStrength::Medium,
                "dynaudnorm=framelen=300:gausssize=21:maxgain=10.0:peak=0.950:altboundary=1",
            ),
            (
                FilterStrength::High,
                "dynaudnorm=framelen=150:gausssize=15:maxgain=15.0:peak=0.950:altboundary=1",
            ),
        ] {
            config.audio_filters.dynamic_normalize_strength = strength;
            assert_eq!(build_audio_effect_filters(&config), vec![expected]);
        }
    }

    #[test]
    fn silence_remove_and_declick_validate_bounds_and_modes() {
        let mut config = test_config();
        config.audio_filters.silence_remove = FilterValue {
            enabled: true,
            value: -50,
        };
        assert_eq!(
            build_audio_effect_filters(&config),
            vec![
                "silenceremove=start_periods=1:start_duration=0.020:start_threshold=-50dB:stop_periods=-1:stop_duration=0.250:stop_threshold=-50dB:stop_silence=0.050:detection=rms"
            ]
        );
        assert!(validate_media_filters(&config).is_ok());

        for bad in [-81, -9] {
            config.audio_filters.silence_remove.value = bad;
            assert!(validate_media_filters(&config).is_err(), "{bad}");
        }
        config.audio_filters.silence_remove.enabled = false;

        config.audio_filters.de_click.enabled = true;
        for (sensitivity, expected_threshold) in [(0, "10.000"), (50, "5.500"), (100, "1.000")] {
            config.audio_filters.de_click.value = sensitivity;
            assert_eq!(
                build_audio_effect_filters(&config),
                vec![format!(
                    "adeclick=window=55:overlap=75:threshold={expected_threshold}:burst=2"
                )]
            );
            assert!(validate_media_filters(&config).is_ok());
        }
        config.audio_filters.de_click.value = 101;
        assert!(validate_media_filters(&config).is_err());

        config.audio_filters.de_click.value = 50;
        config.processing_mode = "copyAudio".to_string();
        assert!(validate_media_filters(&config).is_err());

        config.processing_mode = "reencode".to_string();
        config.container = "gif".to_string();
        assert!(validate_media_filters(&config).is_err());
    }

    #[test]
    fn full_audio_filter_chain_preserves_canonical_stage_order() {
        let mut config = test_config();
        config.audio_normalize = true;
        config.audio_volume = 120.0;
        config.speed = FilterValue {
            enabled: true,
            value: 125,
        };
        config.audio_filters = AudioFiltersConfig {
            silence_remove: FilterValue {
                enabled: true,
                value: -45,
            },
            de_click: FilterValue {
                enabled: true,
                value: 50,
            },
            high_pass: FilterValue {
                enabled: true,
                value: 80,
            },
            low_pass: FilterValue {
                enabled: true,
                value: 16_000,
            },
            noise_reduction: FilterValue {
                enabled: true,
                value: 12,
            },
            de_esser: FilterValue {
                enabled: true,
                value: 35,
            },
            bass: FilterValue {
                enabled: true,
                value: 3,
            },
            treble: FilterValue {
                enabled: true,
                value: 2,
            },
            compressor_enabled: true,
            compressor_strength: FilterStrength::Medium,
            dynamic_normalize_enabled: true,
            dynamic_normalize_strength: FilterStrength::Medium,
            loudnorm_preset: crate::types::LoudnormPreset::Web14,
            fade_in_tenths: FilterValue {
                enabled: true,
                value: 5,
            },
            fade_out_tenths: FilterValue {
                enabled: true,
                value: 10,
            },
            stereo_width: FilterValue {
                enabled: true,
                value: 130,
            },
            limiter: FilterValue {
                enabled: true,
                value: -1,
            },
        };

        let chain = build_audio_effect_filters_with_duration(&config, Some(10.0));
        let expected_prefixes = [
            "silenceremove=",
            "adeclick=",
            "highpass=",
            "lowpass=",
            "afftdn=",
            "deesser=",
            "bass=",
            "treble=",
            "acompressor=",
            "dynaudnorm=",
            "loudnorm=I=-14:",
            "volume=",
            "atempo=1.250000",
            "afade=t=in:",
            "afade=t=out:",
            "stereotools=mode=lr>ms:",
            "stereotools=mode=ms>lr",
            "alimiter=",
        ];
        assert_eq!(chain.len(), expected_prefixes.len());
        for (actual, prefix) in chain.iter().zip(expected_prefixes) {
            assert!(
                actual.starts_with(prefix),
                "expected `{actual}` to start with `{prefix}`"
            );
        }
    }

    #[test]
    fn fade_seek_offset_skips_elapsed_fade_in_and_shifts_active_fades() {
        let mut config = test_config();
        config.video_filters.fade_in_tenths = FilterValue {
            enabled: true,
            value: 10,
        };
        config.video_filters.fade_out_tenths = FilterValue {
            enabled: true,
            value: 20,
        };
        config.audio_filters.fade_in_tenths = FilterValue {
            enabled: true,
            value: 10,
        };
        config.audio_filters.fade_out_tenths = FilterValue {
            enabled: true,
            value: 20,
        };

        let mut video_mid_fade_in = Vec::new();
        append_video_fade_filters_with_seek(
            &mut video_mid_fade_in,
            &config.video_filters,
            Some(5.0),
            Some(0.5),
        );
        assert_eq!(
            video_mid_fade_in,
            vec![
                "setpts=PTS-STARTPTS+(0.500000)/TB",
                "fade=t=in:st=0:d=1.000",
                "fade=t=out:st=3.000:d=2.000",
                "setpts=PTS-STARTPTS",
            ]
        );

        let mut video_past_fade_in = Vec::new();
        append_video_fade_filters_with_seek(
            &mut video_past_fade_in,
            &config.video_filters,
            Some(5.0),
            Some(2.0),
        );
        assert_eq!(
            video_past_fade_in,
            vec![
                "setpts=PTS-STARTPTS+(2.000000)/TB",
                "fade=t=out:st=3.000:d=2.000",
                "setpts=PTS-STARTPTS",
            ]
        );

        let mut video_past_fade_in_no_out = Vec::new();
        let mut fade_in_only = config.video_filters;
        fade_in_only.fade_out_tenths.enabled = false;
        append_video_fade_filters_with_seek(
            &mut video_past_fade_in_no_out,
            &fade_in_only,
            Some(5.0),
            Some(1.0),
        );
        assert!(video_past_fade_in_no_out.is_empty());

        let audio_seek = build_audio_effect_filters_with_timing(&config, Some(5.0), Some(2.5));
        assert_eq!(
            audio_seek,
            vec![
                "asetpts=PTS-STARTPTS+(2.500000)/TB",
                "afade=t=out:st=3.000:d=2.000",
                "asetpts=PTS-STARTPTS",
            ]
        );
    }

    fn test_config() -> ConversionConfig {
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
            video_filters: VideoFiltersConfig::default(),
            audio_filters: AudioFiltersConfig::default(),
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
            metadata: crate::types::MetadataConfig::default(),
            rotation: "0".to_string(),
            flip_horizontal: false,
            flip_vertical: false,
            crop: None,
            overlay: None,
            lut3d: None,
            speed: FilterValue {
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
}
