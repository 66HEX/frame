use crate::app::inspector::shared::{format_lens_coefficient, format_tenths_seconds};
use crate::app::inspector::video_filters::range::VideoFilterRangeTarget;
use crate::settings::{
    ConversionConfig, DeinterlaceMode, DenoiseMode, FilterStrength, Lut3dInterpolation,
    SharpenMode, VideoScalarFilter, apply_speed, apply_video_lens_correction,
    apply_video_scalar_filter,
};
use frame_core::capabilities::AvailableFilters;

pub(super) struct VideoFilterRangeSpec {
    pub(super) target: VideoFilterRangeTarget,
    pub(super) label: &'static str,
    pub(super) value_label: String,
    pub(super) enabled: bool,
    pub(super) available: bool,
    pub(super) value: i32,
    pub(super) default_value: i32,
    pub(super) min: i32,
    pub(super) max: i32,
}

pub(super) fn video_filter_spec(
    target: VideoFilterRangeTarget,
    enabled: bool,
    value: i32,
    available_filters: &AvailableFilters,
) -> VideoFilterRangeSpec {
    let available = video_filter_available(target, available_filters);
    match target {
        VideoFilterRangeTarget::Brightness => video_spec(
            target,
            "Brightness",
            enabled,
            available,
            value,
            0,
            -100,
            100,
            "%",
        ),
        VideoFilterRangeTarget::Contrast => video_spec(
            target, "Contrast", enabled, available, value, 100, 0, 200, "%",
        ),
        VideoFilterRangeTarget::Saturation => video_spec(
            target,
            "Saturation",
            enabled,
            available,
            value,
            100,
            0,
            300,
            "%",
        ),
        VideoFilterRangeTarget::Gamma => video_spec(
            target, "Gamma", enabled, available, value, 100, 10, 300, "%",
        ),
        VideoFilterRangeTarget::Hue => video_spec(
            target, "Hue", enabled, available, value, 0, -180, 180, " deg",
        ),
        VideoFilterRangeTarget::Temperature => video_spec(
            target,
            "Temperature",
            enabled,
            available,
            value,
            6500,
            2000,
            12_000,
            " K",
        ),
        VideoFilterRangeTarget::Sharpen => video_spec(
            target, "Sharpen", enabled, available, value, 25, 0, 100, "%",
        ),
        VideoFilterRangeTarget::GaussianBlur => video_spec(
            target,
            "Gaussian Blur",
            enabled,
            available,
            value,
            20,
            0,
            100,
            "%",
        ),
        VideoFilterRangeTarget::Deband => {
            video_spec(target, "Deband", enabled, available, value, 25, 0, 100, "%")
        }
        VideoFilterRangeTarget::Deblock => video_spec(
            target, "Deblock", enabled, available, value, 25, 0, 100, "%",
        ),
        VideoFilterRangeTarget::Vignette => video_spec(
            target, "Vignette", enabled, available, value, 35, 0, 100, "%",
        ),
        VideoFilterRangeTarget::LensK1 => lens_axis_spec(target, "k1", enabled, available, value),
        VideoFilterRangeTarget::LensK2 => lens_axis_spec(target, "k2", enabled, available, value),
        VideoFilterRangeTarget::Speed => video_spec(
            target, "Speed", enabled, available, value, 100, 25, 400, "%",
        ),
        VideoFilterRangeTarget::FadeIn => {
            tenths_range_spec(target, "Fade in", enabled, available, value)
        }
        VideoFilterRangeTarget::FadeOut => {
            tenths_range_spec(target, "Fade out", enabled, available, value)
        }
    }
}

fn lens_axis_spec(
    target: VideoFilterRangeTarget,
    label: &'static str,
    enabled: bool,
    available: bool,
    value: i32,
) -> VideoFilterRangeSpec {
    VideoFilterRangeSpec {
        target,
        label,
        value_label: format_lens_coefficient(value),
        enabled,
        available,
        value,
        default_value: 0,
        min: -100,
        max: 100,
    }
}

fn tenths_range_spec(
    target: VideoFilterRangeTarget,
    label: &'static str,
    enabled: bool,
    available: bool,
    value: i32,
) -> VideoFilterRangeSpec {
    VideoFilterRangeSpec {
        target,
        label,
        value_label: format_tenths_seconds(value),
        enabled,
        available,
        value,
        default_value: 10,
        min: 1,
        max: 300,
    }
}

pub(super) fn video_sharpen_spec(
    enabled: bool,
    value: i32,
    sharpen_mode: SharpenMode,
    available_filters: &AvailableFilters,
) -> VideoFilterRangeSpec {
    let mut spec = video_filter_spec(
        VideoFilterRangeTarget::Sharpen,
        enabled,
        value,
        available_filters,
    );
    spec.available = sharpen_mode_available(sharpen_mode, available_filters);
    spec
}

pub(super) const fn sharpen_mode_available(
    mode: SharpenMode,
    available_filters: &AvailableFilters,
) -> bool {
    match mode {
        SharpenMode::Standard => available_filters.unsharp,
        SharpenMode::Adaptive => available_filters.cas,
    }
}

pub(super) const fn denoise_mode_available(
    mode: DenoiseMode,
    is_image_source: bool,
    available_filters: &AvailableFilters,
) -> bool {
    match mode {
        DenoiseMode::Standard => available_filters.hqdn3d,
        DenoiseMode::Temporal => !is_image_source && available_filters.atadenoise,
        DenoiseMode::HighQuality => available_filters.nlmeans,
    }
}

pub(super) const fn video_filter_available(
    target: VideoFilterRangeTarget,
    available_filters: &AvailableFilters,
) -> bool {
    match target {
        VideoFilterRangeTarget::Brightness
        | VideoFilterRangeTarget::Contrast
        | VideoFilterRangeTarget::Saturation
        | VideoFilterRangeTarget::Gamma => available_filters.lutyuv,
        VideoFilterRangeTarget::Hue => available_filters.hue,
        VideoFilterRangeTarget::Temperature => available_filters.colortemperature,
        VideoFilterRangeTarget::Sharpen => available_filters.unsharp,
        VideoFilterRangeTarget::GaussianBlur => available_filters.gblur,
        VideoFilterRangeTarget::Deband => available_filters.deband,
        VideoFilterRangeTarget::Deblock => available_filters.deblock,
        VideoFilterRangeTarget::Vignette => available_filters.vignette,
        VideoFilterRangeTarget::LensK1 | VideoFilterRangeTarget::LensK2 => {
            available_filters.lenscorrection
        }
        VideoFilterRangeTarget::Speed => available_filters.setpts,
        VideoFilterRangeTarget::FadeIn | VideoFilterRangeTarget::FadeOut => available_filters.fade,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Filter specs are compact data literals for the settings UI."
)]
pub(super) fn video_spec(
    target: VideoFilterRangeTarget,
    label: &'static str,
    enabled: bool,
    available: bool,
    value: i32,
    default_value: i32,
    min: i32,
    max: i32,
    suffix: &'static str,
) -> VideoFilterRangeSpec {
    VideoFilterRangeSpec {
        target,
        label,
        value_label: format!("{value}{suffix}"),
        enabled,
        available,
        value,
        default_value,
        min,
        max,
    }
}

pub(super) fn apply_video_filter_range(
    config: &mut ConversionConfig,
    target: VideoFilterRangeTarget,
    enabled: bool,
    value: i32,
) -> bool {
    let filter = match target {
        VideoFilterRangeTarget::Brightness => VideoScalarFilter::Brightness,
        VideoFilterRangeTarget::Contrast => VideoScalarFilter::Contrast,
        VideoFilterRangeTarget::Saturation => VideoScalarFilter::Saturation,
        VideoFilterRangeTarget::Gamma => VideoScalarFilter::Gamma,
        VideoFilterRangeTarget::Hue => VideoScalarFilter::Hue,
        VideoFilterRangeTarget::Temperature => VideoScalarFilter::Temperature,
        VideoFilterRangeTarget::Sharpen => VideoScalarFilter::Sharpen,
        VideoFilterRangeTarget::GaussianBlur => VideoScalarFilter::GaussianBlur,
        VideoFilterRangeTarget::Deband => VideoScalarFilter::Deband,
        VideoFilterRangeTarget::Deblock => VideoScalarFilter::Deblock,
        VideoFilterRangeTarget::Vignette => VideoScalarFilter::Vignette,
        VideoFilterRangeTarget::LensK1 => {
            return apply_video_lens_correction(
                config,
                enabled,
                value,
                config.video_filters.lens_correction.k2,
            );
        }
        VideoFilterRangeTarget::LensK2 => {
            return apply_video_lens_correction(
                config,
                enabled,
                config.video_filters.lens_correction.k1,
                value,
            );
        }
        VideoFilterRangeTarget::Speed => {
            let speed = u32::try_from(value.max(25)).unwrap_or(25);
            return apply_speed(config, enabled, speed);
        }
        VideoFilterRangeTarget::FadeIn => VideoScalarFilter::FadeInTenths,
        VideoFilterRangeTarget::FadeOut => VideoScalarFilter::FadeOutTenths,
    };
    apply_video_scalar_filter(config, filter, enabled, value)
}

pub(super) const fn video_target_id(target: VideoFilterRangeTarget) -> &'static str {
    match target {
        VideoFilterRangeTarget::Brightness => "brightness",
        VideoFilterRangeTarget::Contrast => "contrast",
        VideoFilterRangeTarget::Saturation => "saturation",
        VideoFilterRangeTarget::Gamma => "gamma",
        VideoFilterRangeTarget::Hue => "hue",
        VideoFilterRangeTarget::Temperature => "temperature",
        VideoFilterRangeTarget::Sharpen => "sharpen",
        VideoFilterRangeTarget::GaussianBlur => "gaussian-blur",
        VideoFilterRangeTarget::Deband => "deband",
        VideoFilterRangeTarget::Deblock => "deblock",
        VideoFilterRangeTarget::Vignette => "vignette",
        VideoFilterRangeTarget::LensK1 => "lens-k1",
        VideoFilterRangeTarget::LensK2 => "lens-k2",
        VideoFilterRangeTarget::Speed => "speed",
        VideoFilterRangeTarget::FadeIn => "fade-in",
        VideoFilterRangeTarget::FadeOut => "fade-out",
    }
}

pub(super) const fn video_slider_id(target: VideoFilterRangeTarget) -> &'static str {
    match target {
        VideoFilterRangeTarget::Brightness => "settings-video-filter-brightness-slider",
        VideoFilterRangeTarget::Contrast => "settings-video-filter-contrast-slider",
        VideoFilterRangeTarget::Saturation => "settings-video-filter-saturation-slider",
        VideoFilterRangeTarget::Gamma => "settings-video-filter-gamma-slider",
        VideoFilterRangeTarget::Hue => "settings-video-filter-hue-slider",
        VideoFilterRangeTarget::Temperature => "settings-video-filter-temperature-slider",
        VideoFilterRangeTarget::Sharpen => "settings-video-filter-sharpen-slider",
        VideoFilterRangeTarget::GaussianBlur => "settings-video-filter-gaussian-blur-slider",
        VideoFilterRangeTarget::Deband => "settings-video-filter-deband-slider",
        VideoFilterRangeTarget::Deblock => "settings-video-filter-deblock-slider",
        VideoFilterRangeTarget::Vignette => "settings-video-filter-vignette-slider",
        VideoFilterRangeTarget::LensK1 => "settings-video-filter-lens-k1-slider",
        VideoFilterRangeTarget::LensK2 => "settings-video-filter-lens-k2-slider",
        VideoFilterRangeTarget::Speed => "settings-video-filter-speed-slider",
        VideoFilterRangeTarget::FadeIn => "settings-video-filter-fade-in-slider",
        VideoFilterRangeTarget::FadeOut => "settings-video-filter-fade-out-slider",
    }
}

pub(super) const fn video_handle_id(target: VideoFilterRangeTarget) -> &'static str {
    match target {
        VideoFilterRangeTarget::Brightness => "settings-video-filter-brightness-handle",
        VideoFilterRangeTarget::Contrast => "settings-video-filter-contrast-handle",
        VideoFilterRangeTarget::Saturation => "settings-video-filter-saturation-handle",
        VideoFilterRangeTarget::Gamma => "settings-video-filter-gamma-handle",
        VideoFilterRangeTarget::Hue => "settings-video-filter-hue-handle",
        VideoFilterRangeTarget::Temperature => "settings-video-filter-temperature-handle",
        VideoFilterRangeTarget::Sharpen => "settings-video-filter-sharpen-handle",
        VideoFilterRangeTarget::GaussianBlur => "settings-video-filter-gaussian-blur-handle",
        VideoFilterRangeTarget::Deband => "settings-video-filter-deband-handle",
        VideoFilterRangeTarget::Deblock => "settings-video-filter-deblock-handle",
        VideoFilterRangeTarget::Vignette => "settings-video-filter-vignette-handle",
        VideoFilterRangeTarget::LensK1 => "settings-video-filter-lens-k1-handle",
        VideoFilterRangeTarget::LensK2 => "settings-video-filter-lens-k2-handle",
        VideoFilterRangeTarget::Speed => "settings-video-filter-speed-handle",
        VideoFilterRangeTarget::FadeIn => "settings-video-filter-fade-in-handle",
        VideoFilterRangeTarget::FadeOut => "settings-video-filter-fade-out-handle",
    }
}

pub(super) const fn video_slider_label(target: VideoFilterRangeTarget) -> &'static str {
    match target {
        VideoFilterRangeTarget::Brightness => "Brightness",
        VideoFilterRangeTarget::Contrast => "Contrast",
        VideoFilterRangeTarget::Saturation => "Saturation",
        VideoFilterRangeTarget::Gamma => "Gamma",
        VideoFilterRangeTarget::Hue => "Hue",
        VideoFilterRangeTarget::Temperature => "Temperature",
        VideoFilterRangeTarget::Sharpen => "Sharpen",
        VideoFilterRangeTarget::GaussianBlur => "Gaussian blur",
        VideoFilterRangeTarget::Deband => "Deband",
        VideoFilterRangeTarget::Deblock => "Deblock",
        VideoFilterRangeTarget::Vignette => "Vignette",
        VideoFilterRangeTarget::LensK1 => "Lens distortion k1",
        VideoFilterRangeTarget::LensK2 => "Lens distortion k2",
        VideoFilterRangeTarget::Speed => "Speed",
        VideoFilterRangeTarget::FadeIn => "Fade in",
        VideoFilterRangeTarget::FadeOut => "Fade out",
    }
}

pub(super) const fn filter_strength_id(strength: FilterStrength) -> &'static str {
    match strength {
        FilterStrength::Low => "low",
        FilterStrength::Medium => "medium",
        FilterStrength::High => "high",
    }
}

pub(super) const fn sharpen_mode_id(mode: SharpenMode) -> &'static str {
    match mode {
        SharpenMode::Standard => "standard",
        SharpenMode::Adaptive => "adaptive",
    }
}

pub(super) const fn denoise_mode_id(mode: DenoiseMode) -> &'static str {
    match mode {
        DenoiseMode::Standard => "standard",
        DenoiseMode::Temporal => "temporal",
        DenoiseMode::HighQuality => "high-quality",
    }
}

pub(super) const fn lut3d_interpolation_id(interpolation: Lut3dInterpolation) -> &'static str {
    match interpolation {
        Lut3dInterpolation::Nearest => "nearest",
        Lut3dInterpolation::Trilinear => "trilinear",
        Lut3dInterpolation::Tetrahedral => "tetrahedral",
        Lut3dInterpolation::Pyramid => "pyramid",
        Lut3dInterpolation::Prism => "prism",
    }
}

pub(super) const fn deinterlace_id(mode: DeinterlaceMode) -> &'static str {
    match mode {
        DeinterlaceMode::Off => "off",
        DeinterlaceMode::Auto => "auto",
        DeinterlaceMode::On => "on",
    }
}
