use crate::{
    dimensions::{FilterGeometry, filter_geometry, rotated_source_dimensions},
    media_filters::{
        append_video_fade_filters_with_seek, build_audio_effect_filters_with_timing,
        build_delogo_filter, build_lens_correction_filter, build_video_post_scale_filters,
        build_video_pre_scale_filters_for_config, is_speed_active,
    },
    media_rules::is_image_container,
    types::ConversionConfig,
    utils::format_ffmpeg_seconds,
};

mod overlay;
pub use overlay::high_depth_image_overlay;

pub const EVEN_DIMENSIONS_FILTER: &str = "pad=ceil(iw/2)*2:ceil(ih/2)*2:0:0";
pub const PREVIEW_OUTPUT_LABEL: &str = "preview_v";
pub const VIDEO_OUTPUT_LABEL: &str = "vout";
const TIFF_OUTPUT_FORMAT: &str =
    "format=pix_fmts=rgb24|rgb48le|rgba|rgba64le|gray|ya8|gray16le|ya16le|monob|monow";
const TIFF_PALETTE_INPUT_FORMAT: &str = "format=pix_fmts=rgba|rgba64le";

/// Source facts needed to preserve pixels through geometry and image conversion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisualFilterContext {
    pub source_dimensions: Option<(u32, u32)>,
    pub source_is_palette: bool,
    pub source_clock: crate::source_timing::ResolvedSourceClock,
    pub preview_burn_clock: Option<crate::source_timing::PreviewBurnClock>,
    pub source_frame_rate: Option<f64>,
    pub output_duration_seconds: Option<f64>,
    pub preview_fade_seek_offset_seconds: Option<f64>,
}

impl VisualFilterContext {
    #[must_use]
    pub fn new(width: Option<u32>, height: Option<u32>) -> Self {
        Self {
            source_dimensions: width.zip(height).filter(|&(w, h)| w > 0 && h > 0),
            source_is_palette: false,
            source_clock: crate::source_timing::ResolvedSourceClock::Unknown,
            preview_burn_clock: None,
            source_frame_rate: None,
            output_duration_seconds: None,
            preview_fade_seek_offset_seconds: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VisualFilterBase {
    Source,
    Video,
    Image,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FrameRateEofAction {
    #[default]
    Round,
    Pass,
}

impl FrameRateEofAction {
    #[must_use]
    pub fn filter(self, rate: &str) -> String {
        match self {
            Self::Round => format!("fps={rate}"),
            Self::Pass => format!("fps={rate}:eof_action=pass"),
        }
    }
}

/// Preview pacing applies only to continuous playback. A snapshot must release
/// the first processed frame without waiting for a subsequent frame or EOF.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PreviewFramePolicy {
    Stream,
    Snapshot,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VisualFilterProfile {
    ExportVideo,
    ExportImage,
    PreviewLowRes {
        base: VisualFilterBase,
        width: u32,
        height: u32,
        fps: u32,
        source_time_seconds: f64,
    },
}

/// Converts a CSS hex color (`#RRGGBB`) to an ASS/SSA color string (`&H00BBGGRR`).
fn hex_to_ass_color(hex: &str) -> Option<String> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(format!("&H00{b:02X}{g:02X}{r:02X}"))
}

fn rounded_i32(value: f64, min_value: f64) -> i32 {
    let clamped = value
        .max(min_value)
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "value is rounded and clamped into i32 range first"
    )]
    let converted = clamped as i32;
    converted
}

/// Builds filters without source metadata.
///
/// For exact custom padding, use
/// [`build_visual_filter_chain_with_context`]; unknown geometry retains the
/// legacy dynamic padding expression. Without timestamp metadata, subtitle burn
/// clocks use symmetric current-time-base rounding as a best effort.
#[must_use]
pub fn build_video_filters(config: &ConversionConfig, include_scale: bool) -> Vec<String> {
    build_video_filters_at_time(
        config,
        include_scale,
        export_subtitle_time(config),
        VisualFilterContext::default(),
        false,
    )
}

#[derive(Clone, Copy, Debug)]
enum SubtitleClock {
    SourceMicroseconds(i64),
    NumericPreview(f64),
}

fn export_subtitle_time(config: &ConversionConfig) -> SubtitleClock {
    SubtitleClock::SourceMicroseconds(
        config
            .start_time
            .as_deref()
            .and_then(crate::trim::RawFfmpegTime::parse)
            .map_or(0, |time| time.microseconds),
    )
}

fn build_video_filters_at_time(
    config: &ConversionConfig,
    include_scale: bool,
    source_time_seconds: SubtitleClock,
    context: VisualFilterContext,
    emit_speed_fps: bool,
) -> Vec<String> {
    build_video_filters_with_fade_control(
        config,
        include_scale,
        source_time_seconds,
        context,
        emit_speed_fps,
        true,
    )
}

fn build_video_filters_with_fade_control(
    config: &ConversionConfig,
    include_scale: bool,
    source_time_seconds: SubtitleClock,
    context: VisualFilterContext,
    emit_speed_fps: bool,
    include_fades: bool,
) -> Vec<String> {
    let mut filters = Vec::new();
    let is_image = is_image_container(&config.container);

    if config.container.eq_ignore_ascii_case("tiff") && context.source_is_palette {
        // Expand palette alpha before effects negotiate an opaque YUV format.
        // Keep 16-bit eligible for streams whose later frames change format.
        filters.push(TIFF_PALETTE_INPUT_FORMAT.to_string());
    }

    if config.flip_horizontal {
        filters.push("hflip".to_string());
    }
    if config.flip_vertical {
        filters.push("vflip".to_string());
    }

    match config.rotation.as_str() {
        "90" => filters.push("transpose=1".to_string()),
        "180" => filters.push("transpose=1,transpose=1".to_string()),
        "270" => filters.push("transpose=2".to_string()),
        _ => {}
    }

    if let Some(lens) = build_lens_correction_filter(&config.video_filters) {
        filters.push(lens);
    }

    if let Some(crop) = &config.crop
        && crop.enabled
    {
        let crop_width = rounded_i32(crop.width, 1.0);
        let crop_height = rounded_i32(crop.height, 1.0);
        let crop_x = rounded_i32(crop.x, 0.0);
        let crop_y = rounded_i32(crop.y, 0.0);
        let source_width = rotated_source_dimensions(config, context.source_dimensions)
            .map(|dimensions| dimensions.0);
        filters.push(exact_crop_filter(
            crop_width,
            crop_height,
            crop_x,
            crop_y,
            source_width,
        ));
    }

    let delogo_dimensions =
        filter_geometry(config, context.source_dimensions, false).map(|g| g.pre_scale);
    if let Some(delogo) = build_delogo_filter(config, delogo_dimensions) {
        filters.push(delogo);
    }

    filters.extend(build_video_pre_scale_filters_for_config(config, is_image));

    if include_scale && (config.resolution != "original" || config.resolution == "custom") {
        filters.push(build_resolution_scale_filter(config, context));
    }

    filters.extend(build_video_post_scale_filters(&config.video_filters));
    append_subtitle_burn_filter(&mut filters, config);

    apply_subtitle_timebase(
        &mut filters,
        source_time_seconds,
        context.source_clock,
        context.preview_burn_clock,
    );
    if !is_image {
        append_speed_and_fade_filters(&mut filters, config, context, emit_speed_fps, include_fades);
    }
    filters
}

fn append_subtitle_burn_filter(filters: &mut Vec<String>, config: &ConversionConfig) {
    let Some(burn_path) = config
        .subtitle_burn_path
        .as_deref()
        .filter(|path| !path.is_empty())
    else {
        return;
    };
    let escaped_path = escape_filter_option_value(burn_path);
    let mut style_parts: Vec<String> = Vec::new();

    if let Some(font) = &config.subtitle_font_name
        && !font.trim().is_empty()
    {
        style_parts.push(format!("FontName={}", font.trim()));
    }

    if let Some(font_size) = &config.subtitle_font_size
        && let Ok(parsed) = font_size.trim().parse::<u16>()
        && (8..=120).contains(&parsed)
    {
        style_parts.push(format!("Fontsize={parsed}"));
    }

    if let Some(color) = &config.subtitle_font_color
        && let Some(ass) = hex_to_ass_color(color)
    {
        style_parts.push(format!("PrimaryColour={ass}"));
    }

    if let Some(color) = &config.subtitle_outline_color
        && let Some(ass) = hex_to_ass_color(color)
    {
        style_parts.push(format!("OutlineColour={ass}"));
    }

    if let Some(pos) = &config.subtitle_position {
        // FFmpeg's subtitles filter interprets force_style Alignment using
        // legacy SSA-style values in this context:
        // - bottom center: 2
        // - top center: 6
        // - middle center: 10
        let alignment = match pos.as_str() {
            "top" => "6",
            "middle" => "10",
            _ => "2",
        };
        style_parts.push(format!("Alignment={alignment}"));
    }

    if style_parts.is_empty() {
        filters.push(format!("subtitles=filename={escaped_path}"));
    } else {
        let style = escape_filter_option_value(&style_parts.join(","));
        filters.push(format!(
            "subtitles=filename={escaped_path}:force_style={style}"
        ));
    }
}

fn append_speed_and_fade_filters(
    filters: &mut Vec<String>,
    config: &ConversionConfig,
    context: VisualFilterContext,
    emit_speed_fps: bool,
    include_fades: bool,
) {
    if is_speed_active(config) && (25..=400).contains(&config.speed.value) {
        let inv_factor = 100.0 / f64::from(config.speed.value);
        filters.push(format!("setpts={inv_factor:.6}*PTS"));
        if emit_speed_fps {
            filters.push(format!(
                "fps={}",
                resolve_speed_fps(config, context.source_frame_rate)
            ));
        }
    }
    if include_fades {
        append_video_fade_filters_with_seek(
            filters,
            &config.video_filters,
            context.output_duration_seconds,
            context.preview_fade_seek_offset_seconds,
        );
    }
}

fn resolve_speed_fps(config: &ConversionConfig, source_frame_rate: Option<f64>) -> String {
    let requested = config.fps.trim();
    if !requested.is_empty() && requested != "original" {
        return requested.to_string();
    }
    if let Some(fps) = source_frame_rate.filter(|fps| fps.is_finite() && *fps > 0.0) {
        let formatted = if fps >= 1.0 {
            format!("{fps:.3}")
        } else {
            format!("{fps:.6}")
        };
        let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
        if !trimmed.is_empty() && trimmed != "0" {
            return trimmed.to_string();
        }
    }
    "30".to_string()
}

// FFmpeg 8.1.2 crop computes chroma byte offsets before dividing by hsub.
// An unaligned x therefore splits 16-bit samples. Keep exact luma/alpha from
// the requested crop and copy only chroma from a safely aligned second crop.
fn exact_crop_filter(width: i32, height: i32, x: i32, y: i32, source_width: Option<u32>) -> String {
    let crop = format!("crop={width}:{height}:{x}:{y}:exact=1");
    let effective_x =
        source_width.map(|source| i64::from(x).min((i64::from(source) - i64::from(width)).max(0)));
    if x == 0 || effective_x.is_some_and(|value| value % 4 == 0) {
        return crop;
    }
    // Clamp before aligning: crop may clamp an out-of-bounds requested x to an
    // unaligned iw-ow, even if the requested position itself was aligned.
    format!(
        "split[frame_crop_exact_src][frame_crop_chroma_src];[frame_crop_exact_src]{crop}[frame_crop_exact];[frame_crop_chroma_src]crop={width}:{height}:'floor(min({x},iw-ow)/hsub)*hsub':{y}:exact=1[frame_crop_chroma];[frame_crop_exact][frame_crop_chroma]blend=all_mode=normal:c1_opacity=0:c2_opacity=0"
    )
}

// Filter options pass through two parsers: the filtergraph, then AVOption.
// Escape each layer separately; Command passes these arguments without a shell.
pub(crate) fn escape_filter_option_value(value: &str) -> String {
    let escape = |value: &str, separators: &[char]| {
        let mut escaped = String::with_capacity(value.len());
        for character in value.chars() {
            if character.is_whitespace() || separators.contains(&character) {
                escaped.push('\\');
            }
            escaped.push(character);
        }
        escaped
    };
    let option = escape(value, &['\\', '\'', ':']);
    escape(&option, &['\\', '\'', '[', ']', ',', ';'])
}

fn build_resolution_scale_filter(
    config: &ConversionConfig,
    context: VisualFilterContext,
) -> String {
    let algorithm = match config.scaling_algorithm.as_str() {
        "lanczos" => ":flags=lanczos",
        "bilinear" => ":flags=bilinear",
        "nearest" => ":flags=neighbor",
        "bicubic" => ":flags=bicubic",
        _ => "",
    };

    if config.resolution == "custom" {
        let width = config.custom_width.as_deref().unwrap_or("-1");
        let height = config.custom_height.as_deref().unwrap_or("-1");
        return custom_resolution_scale_filter(
            width,
            height,
            algorithm,
            filter_geometry(config, context.source_dimensions, true),
        );
    }

    match config.resolution.as_str() {
        "1080p" => format!("scale=-2:1080{algorithm}"),
        "720p" => format!("scale=-2:720{algorithm}"),
        "480p" => format!("scale=-2:480{algorithm}"),
        _ => "scale=-1:-1".to_string(),
    }
}

fn custom_resolution_scale_filter(
    width: &str,
    height: &str,
    algorithm: &str,
    geometry: Option<FilterGeometry>,
) -> String {
    if width != "-1" && height != "-1" {
        let scale =
            format!("scale={width}:{height}:force_original_aspect_ratio=decrease{algorithm}");
        if let Some(geometry) = geometry {
            if geometry.scaled == geometry.canvas {
                return scale;
            }
            let (w, h) = geometry.canvas;
            let x = (w - geometry.scaled.0) / 2;
            let y = (h - geometry.scaled.1) / 2;
            // pad rounds dimensions and placement to chroma boundaries. Keep
            // its simple path only when every boundary is aligned, including
            // the inner aspect-fit raster and the requested center offset.
            if [w, h, geometry.scaled.0, geometry.scaled.1, x, y]
                .iter()
                .any(|value| value % 4 != 0)
            {
                return format!("{scale},{}", exact_padding_filter(w, h, x, y, "custom"));
            }
        }
        format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease{algorithm},pad=ceil({width}/hsub)*hsub:ceil({height}/vsub)*vsub:(ow-iw)/2:(oh-ih)/2,crop={width}:{height}:0:0:exact=1"
        )
    } else if width == "-1" && height == "-1" {
        "scale=-1:-1".to_string()
    } else {
        format!("scale={width}:{height}{algorithm}")
    }
}

// xstack copies the entire raster, including the final subsampled row/column.
// A separate pad branch donates frame properties that xstack does not preserve.
// blend at zero top opacity copies bottom pixels while retaining top properties.
fn exact_padding_filter(width: u32, height: u32, x: u32, y: u32, stage: &str) -> String {
    let p = format!("frame_pad_{stage}");
    let dummy_x = u64::from(width) + 4;
    let dummy_y = u64::from(height) + 4;
    format!(
        "split=3[{p}_main][{p}_dummy][{p}_props];[{p}_dummy]scale=4:4:flags=neighbor[{p}_corner];[{p}_main][{p}_corner]xstack=inputs=2:layout={x}_{y}|{dummy_x}_{dummy_y}:fill=black,crop={width}:{height}:0:0:exact=1[{p}_pixels];[{p}_props]pad=ceil({width}/4)*4:ceil({height}/4)*4:0:0,crop={width}:{height}:0:0:exact=1[{p}_meta];[{p}_meta][{p}_pixels]blend=all_mode=normal:all_opacity=0"
    )
}

#[must_use]
pub fn build_encode_video_filters(config: &ConversionConfig, include_scale: bool) -> Vec<String> {
    let mut filters = build_encode_video_filters_at_time(
        config,
        include_scale,
        export_subtitle_time(config),
        VisualFilterContext::default(),
        true,
    );
    filters.extend(video_output_filter(config).map(str::to_owned));
    filters
}

fn build_encode_video_filters_at_time(
    config: &ConversionConfig,
    include_scale: bool,
    source_time_seconds: SubtitleClock,
    context: VisualFilterContext,
    emit_speed_fps: bool,
) -> Vec<String> {
    build_encode_video_filters_with_fade_control(
        config,
        include_scale,
        source_time_seconds,
        context,
        emit_speed_fps,
        true,
    )
}

fn build_encode_video_filters_with_fade_control(
    config: &ConversionConfig,
    include_scale: bool,
    source_time_seconds: SubtitleClock,
    context: VisualFilterContext,
    emit_speed_fps: bool,
    include_fades: bool,
) -> Vec<String> {
    let mut filters = build_video_filters_with_fade_control(
        config,
        include_scale,
        source_time_seconds,
        context,
        emit_speed_fps,
        include_fades,
    );
    let geometry = filter_geometry(config, context.source_dimensions, include_scale);
    if let Some(geometry) = geometry
        && (geometry.canvas.0 % 2 != 0 || geometry.canvas.1 % 2 != 0)
        && let (Some(width), Some(height)) = (
            geometry.canvas.0.checked_add(geometry.canvas.0 % 2),
            geometry.canvas.1.checked_add(geometry.canvas.1 % 2),
        )
    {
        filters.push(exact_padding_filter(width, height, 0, 0, "even"));
    } else if geometry.is_none() {
        // Metadata-free callers retain the legacy dynamic guard. Known even
        // rasters need no pad, which also avoids rounding four-pixel chroma.
        filters.push(EVEN_DIMENSIONS_FILTER.to_string());
    }
    filters
}

#[must_use]
pub fn build_visual_filter_chain(
    config: &ConversionConfig,
    profile: VisualFilterProfile,
) -> Vec<String> {
    build_visual_filter_chain_with_context(config, profile, VisualFilterContext::default())
}

/// Builds visual filters using source geometry for exact aspect-fit padding.
///
/// Callers requiring timestamp error reporting should use the export/preview
/// argument builders, which validate known clocks before constructing filters.
#[must_use]
pub fn build_visual_filter_chain_with_context(
    config: &ConversionConfig,
    profile: VisualFilterProfile,
    context: VisualFilterContext,
) -> Vec<String> {
    match profile {
        VisualFilterProfile::ExportVideo => {
            let mut filters = build_encode_video_filters_at_time(
                config,
                true,
                export_subtitle_time(config),
                context,
                true,
            );
            filters.extend(video_output_filter(config).map(str::to_owned));
            filters
        }
        VisualFilterProfile::ExportImage => {
            let mut filters = build_video_filters_at_time(
                config,
                true,
                export_subtitle_time(config),
                context,
                false,
            );
            filters.extend(image_output_format(config).map(str::to_owned));
            filters
        }
        VisualFilterProfile::PreviewLowRes {
            base,
            width,
            height,
            fps,
            source_time_seconds,
        } => {
            let source_time_seconds = SubtitleClock::NumericPreview(source_time_seconds);
            let mut filters = match base {
                VisualFilterBase::Source => Vec::new(),
                VisualFilterBase::Video => build_encode_video_filters_at_time(
                    config,
                    true,
                    source_time_seconds,
                    context,
                    false,
                ),
                VisualFilterBase::Image => {
                    let mut filters = build_video_filters_at_time(
                        config,
                        true,
                        source_time_seconds,
                        context,
                        false,
                    );
                    filters.extend(image_output_format(config).map(str::to_owned));
                    filters
                }
            };
            filters.extend(preview_low_res_filters(
                width,
                height,
                fps,
                PreviewFramePolicy::Stream,
            ));
            filters
        }
    }
}

#[must_use]
pub fn build_visual_filter_complex(
    config: &ConversionConfig,
    profile: VisualFilterProfile,
) -> String {
    build_visual_filter_complex_with_context(config, profile, VisualFilterContext::default())
}

/// Builds a visual graph with the same exact padding geometry as export.
#[must_use]
pub fn build_visual_filter_complex_with_context(
    config: &ConversionConfig,
    profile: VisualFilterProfile,
    context: VisualFilterContext,
) -> String {
    build_visual_filter_complex_with_preview_policy(
        config,
        profile,
        context,
        PreviewFramePolicy::Stream,
    )
}

pub(crate) fn build_visual_filter_complex_with_preview_policy(
    config: &ConversionConfig,
    profile: VisualFilterProfile,
    context: VisualFilterContext,
    frame_policy: PreviewFramePolicy,
) -> String {
    match profile {
        VisualFilterProfile::ExportVideo => {
            build_video_filter_complex_with_output_filter(config, |output_label| {
                if has_overlay(config) {
                    let filters = build_encode_video_filters_with_fade_control(
                        config,
                        true,
                        export_subtitle_time(config),
                        context,
                        true,
                        false,
                    );
                    let fade_filters = video_fade_filters(config, context);
                    build_overlay_with_fades(config, &filters, &fade_filters, output_label)
                } else {
                    let filters = build_encode_video_filters_at_time(
                        config,
                        true,
                        export_subtitle_time(config),
                        context,
                        true,
                    );
                    labeled_filter_chain(&filters, output_label)
                }
            })
        }
        VisualFilterProfile::ExportImage => {
            let filters = build_video_filters_at_time(
                config,
                true,
                export_subtitle_time(config),
                context,
                false,
            );
            image_output_format(config).map_or_else(
                || build_export_filter_complex(config, &filters, VIDEO_OUTPUT_LABEL),
                |format| {
                    // The TIFF storage policy must apply after composition too.
                    let graph = build_export_filter_complex(config, &filters, "image_composed");
                    format!("{graph};[image_composed]{format}[{VIDEO_OUTPUT_LABEL}]")
                },
            )
        }
        VisualFilterProfile::PreviewLowRes {
            base,
            width,
            height,
            fps,
            source_time_seconds,
        } => build_preview_filter_complex(
            config,
            base,
            width,
            height,
            fps,
            source_time_seconds,
            context,
            frame_policy,
        ),
    }
}

fn video_output_filter(config: &ConversionConfig) -> Option<&'static str> {
    // FFmpeg 8.1.2 / x265 4.0 can crash on decoder-backed frames, including
    // after vflip. Copy after composition provides a fresh buffer without
    // changing pixels, geometry or timestamps.
    config
        .video_codec
        .eq_ignore_ascii_case("libx265")
        .then_some("copy")
}

fn build_video_filter_complex_with_output_filter(
    config: &ConversionConfig,
    compose: impl FnOnce(&str) -> String,
) -> String {
    if let Some(filter) = video_output_filter(config) {
        let graph = compose("video_composed");
        format!("{graph};[video_composed]{filter}[{VIDEO_OUTPUT_LABEL}]")
    } else {
        compose(VIDEO_OUTPUT_LABEL)
    }
}

fn image_output_format(config: &ConversionConfig) -> Option<&'static str> {
    config
        .container
        .eq_ignore_ascii_case("tiff")
        .then_some(TIFF_OUTPUT_FORMAT)
}

#[must_use]
pub fn has_overlay(config: &ConversionConfig) -> bool {
    config
        .overlay
        .as_ref()
        .is_some_and(|overlay| overlay.enabled && !overlay.path.trim().is_empty())
}

#[must_use]
pub fn build_overlay_filter_complex(config: &ConversionConfig) -> String {
    let filters = build_video_filters(config, true);
    build_overlay_filter_complex_with_filters(config, &filters, VIDEO_OUTPUT_LABEL)
}

#[must_use]
pub fn build_encode_overlay_filter_complex(config: &ConversionConfig) -> String {
    let context = VisualFilterContext::default();
    build_video_filter_complex_with_output_filter(config, |output_label| {
        let filters = build_encode_video_filters_with_fade_control(
            config,
            true,
            export_subtitle_time(config),
            context,
            true,
            false,
        );
        let fade_filters = video_fade_filters(config, context);
        build_overlay_with_fades(config, &filters, &fade_filters, output_label)
    })
}

fn video_fade_filters(config: &ConversionConfig, context: VisualFilterContext) -> Vec<String> {
    let mut filters = Vec::new();
    append_video_fade_filters_with_seek(
        &mut filters,
        &config.video_filters,
        context.output_duration_seconds,
        context.preview_fade_seek_offset_seconds,
    );
    filters
}

fn build_overlay_with_fades(
    config: &ConversionConfig,
    base_filters: &[String],
    fade_filters: &[String],
    output_label: &str,
) -> String {
    if fade_filters.is_empty() {
        build_overlay_filter_complex_with_filters(config, base_filters, output_label)
    } else {
        let graph =
            build_overlay_filter_complex_with_filters(config, base_filters, "overlay_composed");
        format!(
            "{graph};[overlay_composed]{}[{output_label}]",
            fade_filters.join(",")
        )
    }
}

fn build_overlay_filter_complex_with_filters(
    config: &ConversionConfig,
    filters: &[String],
    output_label: &str,
) -> String {
    let Some(overlay) = &config.overlay else {
        return labeled_filter_chain(filters, output_label);
    };

    let x = overlay.x.clamp(0.0, 1.0);
    let y = overlay.y.clamp(0.0, 1.0);
    let width = overlay.width.clamp(0.03, 0.8);
    let opacity = overlay.opacity.clamp(0.0, 1.0);
    let opacity_thousandths = overlay::opacity_thousandths(opacity);
    if opacity_thousandths == Some(0) {
        return labeled_filter_chain(filters, output_label);
    }
    let base_chain = labeled_filter_chain(filters, "base");
    if high_depth_image_overlay(&config.container, &config.pixel_format, opacity)
        && let Some(opacity_thousandths) = opacity_thousandths
    {
        return overlay::build_high_depth_overlay(
            base_chain,
            x,
            y,
            width,
            opacity_thousandths,
            output_label,
        );
    }

    format!(
        "{base_chain};[base]split[base_ref][base_out];[1:v:0]format=rgba,colorchannelmixer=aa={opacity:.3}[overlay_src];[overlay_src][base_ref]scale=w='min(rw*{width:.6},rh*iw/ih)':h=-1[overlay_scaled];[base_out][overlay_scaled]overlay=x='min(max(main_w*{x:.6}-overlay_w/2,0),main_w-overlay_w)':y='min(max(main_h*{y:.6}-overlay_h/2,0),main_h-overlay_h)':format=auto[{output_label}]"
    )
}

fn build_export_filter_complex(
    config: &ConversionConfig,
    filters: &[String],
    output_label: &str,
) -> String {
    if has_overlay(config) {
        build_overlay_filter_complex_with_filters(config, filters, output_label)
    } else {
        labeled_filter_chain(filters, output_label)
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Preview profile geometry, clock and frame selection policy are explicit independent inputs."
)]
fn build_preview_filter_complex(
    config: &ConversionConfig,
    base: VisualFilterBase,
    width: u32,
    height: u32,
    fps: u32,
    source_time_seconds: f64,
    context: VisualFilterContext,
    frame_policy: PreviewFramePolicy,
) -> String {
    let source_time_seconds = SubtitleClock::NumericPreview(source_time_seconds);
    let include_fades = !has_overlay(config);
    let mut base_filters = match base {
        VisualFilterBase::Source => Vec::new(),
        VisualFilterBase::Video => build_encode_video_filters_with_fade_control(
            config,
            true,
            source_time_seconds,
            context,
            false,
            include_fades,
        ),
        VisualFilterBase::Image => {
            build_video_filters_at_time(config, true, source_time_seconds, context, false)
        }
    };
    if frame_policy == PreviewFramePolicy::Snapshot
        && let Some(index) = base_filters
            .iter()
            .position(|filter| filter.starts_with("bwdif="))
    {
        // Supply a same-frame temporal neighbour before another decoded frame
        // can reinitialize the graph. loop retains the selected frame's PTS.
        base_filters.insert(index, "loop=loop=1:size=1:start=0".to_string());
    }
    let mut preview_filters = Vec::new();
    if base == VisualFilterBase::Video && !include_fades {
        // Apply video fades after overlay composition so watermarks/logos fade
        // in and out together with the base video.
        preview_filters.extend(video_fade_filters(config, context));
    }
    if base == VisualFilterBase::Image {
        preview_filters.extend(image_output_format(config).map(str::to_owned));
    }
    preview_filters.extend(preview_low_res_filters(width, height, fps, frame_policy));
    let preview_chain = preview_filters.join(",");

    if base != VisualFilterBase::Source && has_overlay(config) {
        let graph =
            build_overlay_filter_complex_with_filters(config, &base_filters, "preview_export");
        format!("{graph};[preview_export]{preview_chain}[{PREVIEW_OUTPUT_LABEL}]")
    } else {
        let mut filters = base_filters;
        filters.extend(preview_filters);
        labeled_filter_chain(&filters, PREVIEW_OUTPUT_LABEL)
    }
}

pub(crate) fn has_subtitle_burn(config: &ConversionConfig) -> bool {
    config
        .subtitle_burn_path
        .as_deref()
        .is_some_and(|path| !path.is_empty())
}

pub(crate) fn validate_subtitle_clock(
    config: &ConversionConfig,
    source: crate::source_timing::ResolvedSourceClock,
    seek_microseconds: i64,
) -> Result<(), crate::error::ConversionError> {
    let doubles = !is_image_container(&config.container)
        && config.video_filters.deinterlace != crate::types::DeinterlaceMode::Off;
    source.shift_expression_for_filter(seek_microseconds, doubles)?;
    Ok(())
}

pub(crate) fn validate_preview_subtitle_clock(
    config: &ConversionConfig,
    source: crate::source_timing::ResolvedSourceClock,
    preview: Option<crate::source_timing::PreviewBurnClock>,
    seek_microseconds: i64,
) -> Result<(), crate::error::ConversionError> {
    if let Some(preview) = preview {
        let doubles = !is_image_container(&config.container)
            && config.video_filters.deinterlace != crate::types::DeinterlaceMode::Off;
        preview.shift_expression_for_filter(seek_microseconds, doubles)?;
        Ok(())
    } else {
        validate_subtitle_clock(config, source, seek_microseconds)
    }
}

pub(crate) fn preview_seek_microseconds(seconds: f64) -> i64 {
    crate::trim::RawFfmpegTime::parse(&format_ffmpeg_seconds(seconds))
        .map_or(0, |time| time.microseconds)
}

fn apply_subtitle_timebase(
    filters: &mut Vec<String>,
    clock: SubtitleClock,
    source: crate::source_timing::ResolvedSourceClock,
    preview: Option<crate::source_timing::PreviewBurnClock>,
) {
    let Some(subtitle_index) = filters
        .iter()
        .position(|filter| filter.starts_with("subtitles="))
    else {
        return;
    };
    let microseconds = match clock {
        SubtitleClock::SourceMicroseconds(value) => value,
        SubtitleClock::NumericPreview(seconds) => preview_seek_microseconds(seconds),
    };
    // Legacy Vec-returning builders cannot report invalid metadata. Production
    // export/preview Result entry points validate the exact clock before calling
    // these builders; metadata-free callers retain a symmetric best effort.
    let expression = match (clock, preview) {
        (SubtitleClock::NumericPreview(_), Some(preview)) => preview.shift_expression(microseconds),
        _ => source.shift_expression(microseconds),
    }
    .unwrap_or_else(|_| {
        crate::source_timing::ResolvedSourceClock::Unknown
            .shift_expression(microseconds)
            .unwrap_or_default()
    });
    let Some(expression) = expression else {
        return;
    };
    filters.insert(subtitle_index, format!("setpts=PTS+({expression})"));
    filters.insert(subtitle_index + 2, format!("setpts=PTS-({expression})"));
}

fn labeled_filter_chain(filters: &[String], output_label: &str) -> String {
    if filters.is_empty() {
        format!("[0:v:0]null[{output_label}]")
    } else {
        format!("[0:v:0]{}[{output_label}]", filters.join(","))
    }
}

fn preview_low_res_filters(
    width: u32,
    height: u32,
    fps: u32,
    frame_policy: PreviewFramePolicy,
) -> Vec<String> {
    let mut filters = Vec::new();
    if frame_policy == PreviewFramePolicy::Stream {
        filters.push(format!("fps={fps}"));
    }
    filters.extend([
        format!("scale={width}:{height}"),
        "setsar=1".to_string(),
        "format=bgra".to_string(),
    ]);
    filters
}

#[must_use]
pub fn build_audio_filters(config: &ConversionConfig) -> Vec<String> {
    build_audio_filters_with_duration(config, None)
}

#[must_use]
pub fn build_audio_filters_with_duration(
    config: &ConversionConfig,
    output_duration_seconds: Option<f64>,
) -> Vec<String> {
    build_audio_filters_with_timing(config, output_duration_seconds, None)
}

#[must_use]
pub fn build_audio_filters_with_timing(
    config: &ConversionConfig,
    output_duration_seconds: Option<f64>,
    seek_offset_seconds: Option<f64>,
) -> Vec<String> {
    if config.copies_audio() {
        return Vec::new();
    }
    build_audio_effect_filters_with_timing(config, output_duration_seconds, seek_offset_seconds)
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
    fn test_empty_video_filters() {
        let config = default_config();
        let filters = build_video_filters(&config, true);
        assert!(filters.is_empty());
    }

    #[test]
    fn encode_video_filters_add_even_dimensions_guard_for_original_resolution() {
        let config = default_config();
        let filters = build_encode_video_filters(&config, true);
        assert_eq!(filters, vec![EVEN_DIMENSIONS_FILTER]);
    }

    #[test]
    fn metadata_free_encode_helpers_copy_libx265_frames_at_the_output() {
        let mut config = default_config();
        config.video_codec = "libx265".into();
        config.flip_vertical = true;
        assert_eq!(
            build_encode_video_filters(&config, true),
            ["vflip", EVEN_DIMENSIONS_FILTER, "copy"]
        );

        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "overlay.png".into(),
            opacity: 1.0,
            ..OverlayConfig::default()
        });
        let graph = build_encode_overlay_filter_complex(&config);
        assert!(graph.contains(":format=auto[video_composed]"), "{graph}");
        assert!(graph.ends_with(";[video_composed]copy[vout]"), "{graph}");
        assert_eq!(graph.matches("copy").count(), 1, "{graph}");
    }

    #[test]
    fn test_flip_filters() {
        let mut config = default_config();
        config.flip_horizontal = true;
        config.flip_vertical = true;
        let filters = build_video_filters(&config, true);
        assert_eq!(filters, vec!["hflip", "vflip"]);
    }

    #[test]
    fn test_rotation_filter() {
        let mut config = default_config();
        config.rotation = "90".to_string();
        let filters = build_video_filters(&config, true);
        assert_eq!(filters, vec!["transpose=1"]);
    }

    #[test]
    fn test_crop_filter() {
        let mut config = default_config();
        config.crop = Some(CropConfig {
            enabled: true,
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 200.0,
            source_width: None,
            source_height: None,
            aspect_ratio: None,
        });
        let filters = build_video_filters(&config, true);
        assert_eq!(filters.len(), 1);
        assert!(filters[0].contains("crop=100:200:10:20:exact=1"));
        assert!(filters[0].contains("floor(min(10,iw-ow)/hsub)*hsub"));
    }

    #[test]
    fn encode_video_filters_append_even_dimensions_guard_after_user_filters() {
        let mut config = default_config();
        config.crop = Some(CropConfig {
            enabled: true,
            x: 10.0,
            y: 20.0,
            width: 101.0,
            height: 201.0,
            source_width: None,
            source_height: None,
            aspect_ratio: None,
        });

        let filters = build_encode_video_filters(&config, true);

        assert_eq!(filters.len(), 2);
        assert!(filters[0].contains("crop=101:201:10:20:exact=1"));
        assert!(filters[1].contains("crop=102:202:0:0:exact=1"));
        assert!(filters[1].ends_with("blend=all_mode=normal:all_opacity=0"));
    }

    #[test]
    fn exact_crop_repair_uses_effective_clamped_origin() {
        assert_eq!(
            exact_crop_filter(128, 100, 4, 5, Some(320)),
            "crop=128:100:4:5:exact=1"
        );
        let graph = exact_crop_filter(127, 100, 400, 5, Some(320));
        assert!(graph.contains("crop=127:100:400:5:exact=1"));
        assert!(graph.contains("floor(min(400,iw-ow)/hsub)*hsub"));
        assert!(graph.ends_with("blend=all_mode=normal:c1_opacity=0:c2_opacity=0"));
        assert!(exact_crop_filter(127, 100, 4, 5, None).contains("blend="));
        assert_eq!(
            exact_crop_filter(127, 100, 0, 5, None),
            "crop=127:100:0:5:exact=1"
        );
    }

    #[test]
    fn known_geometry_preserves_centering_without_changing_even_identity() {
        let mut config = default_config();
        let context = VisualFilterContext::new(Some(320), Some(178));
        assert!(
            build_visual_filter_chain_with_context(
                &config,
                VisualFilterProfile::ExportVideo,
                context,
            )
            .is_empty()
        );
        config.resolution = "custom".to_string();
        config.custom_width = Some("128".to_string());
        config.custom_height = Some("128".to_string());
        let graph = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            context,
        )
        .join(",");
        assert!(graph.contains("layout=0_28|132_132"));
        assert!(graph.contains("crop=128:128:0:0:exact=1"));
        assert_eq!(graph.matches("blend=").count(), 1);

        config.custom_width = Some("127".to_string());
        config.custom_height = Some("129".to_string());
        let graph = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            context,
        )
        .join(",");
        assert!(graph.contains("layout=0_29|131_133"));
        assert!(graph.contains("frame_pad_custom_main"));
        assert!(graph.contains("frame_pad_even_main"));

        // Legacy callers without source metadata cannot infer aspect-fit size.
        let legacy = build_video_filters(&config, true).join(",");
        assert!(!legacy.contains("xstack"));
        assert!(legacy.contains("pad=ceil(127/hsub)"));
    }

    #[test]
    fn tiff_palette_and_storage_formats_surround_effects_and_composition() {
        let mut config = default_config();
        config.container = "tiff".into();
        config.flip_horizontal = true;
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "overlay.png".into(),
            opacity: 1.0,
            ..OverlayConfig::default()
        });
        let context = VisualFilterContext {
            source_is_palette: true,
            source_clock: crate::source_timing::ResolvedSourceClock::Unknown,
            preview_burn_clock: None,
            ..VisualFilterContext::new(Some(32), Some(24))
        };
        let chain = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportImage,
            context,
        );
        assert_eq!(
            chain.first().map(String::as_str),
            Some(TIFF_PALETTE_INPUT_FORMAT)
        );
        assert_eq!(chain.last().map(String::as_str), Some(TIFF_OUTPUT_FORMAT));
        let graph = build_visual_filter_complex_with_context(
            &config,
            VisualFilterProfile::ExportImage,
            context,
        );
        assert!(graph.starts_with(&format!("[0:v:0]{TIFF_PALETTE_INPUT_FORMAT},hflip")));
        assert!(graph.ends_with(&format!(";[image_composed]{TIFF_OUTPUT_FORMAT}[vout]")));
        assert!(graph.find("overlay=x=").unwrap() < graph.find(TIFF_OUTPUT_FORMAT).unwrap());
        for container in ["png", "jpg", "webp", "gif", "mp4"] {
            config.container = container.into();
            let graph = build_visual_filter_complex_with_context(
                &config,
                VisualFilterProfile::ExportImage,
                context,
            );
            assert!(!graph.contains(TIFF_PALETTE_INPUT_FORMAT), "{container}");
            assert!(!graph.contains(TIFF_OUTPUT_FORMAT), "{container}");
        }
    }

    #[test]
    fn test_overlay_filter_complex() {
        let mut config = default_config();
        config.resolution = "720p".to_string();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".to_string(),
            x: 0.9,
            y: 0.85,
            width: 0.2,
            opacity: 0.75,
            anchor: "custom".to_string(),
        });

        let filter = build_overlay_filter_complex(&config);

        assert!(filter.contains("[0:v:0]scale=-2:720:flags=lanczos[base]"));
        assert!(filter.contains("[1:v:0]format=rgba,colorchannelmixer=aa=0.750"));
        assert!(filter.contains("[base]split[base_ref][base_out]"));
        assert!(filter.contains("[overlay_src][base_ref]scale=w='min(rw*0.200000,rh*iw/ih)':h=-1"));
        assert!(
            filter.contains(
                "overlay=x='min(max(main_w*0.900000-overlay_w/2,0),main_w-overlay_w)':y='min(max(main_h*0.850000-overlay_h/2,0),main_h-overlay_h)'"
            )
        );
        assert!(filter.ends_with("[vout]"));
    }

    #[test]
    fn high_depth_image_composition_is_shared_with_preview_and_scoped_to_explicit_formats() {
        let mut config = default_config();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".into(),
            x: 0.5,
            y: 0.5,
            width: 0.25,
            opacity: 0.145,
            anchor: "center".into(),
        });
        for container in ["png", "tiff", "mp4", "gif", "webp"] {
            config.container = container.into();
            for pixel_format in ["auto", "rgba", "rgb48le", "rgb48be", "rgba64le", "rgba64be"] {
                config.pixel_format = pixel_format.into();
                let expected =
                    matches!(container, "png" | "tiff") && !matches!(pixel_format, "auto" | "rgba");
                let export = build_visual_filter_complex(&config, VisualFilterProfile::ExportImage);
                let preview = build_visual_filter_complex(
                    &config,
                    VisualFilterProfile::PreviewLowRes {
                        base: VisualFilterBase::Image,
                        width: 8,
                        height: 4,
                        fps: 12,
                        source_time_seconds: 0.0,
                    },
                );
                for graph in [&export, &preview] {
                    assert_eq!(
                        graph.contains("[ov16_props]"),
                        expected,
                        "{container}/{pixel_format}"
                    );
                    if expected {
                        assert!(graph.contains("[1:v:0]format=rgba64le,format=gbrap16le"));
                        assert!(graph.contains("floor((lum(X,Y)*145+500)/1000)"));
                        assert_eq!(graph.matches("max(1,min(rw,").count(), 4);
                        assert!(graph.contains(
                            "[ov16_props][ov16_pixels]blend=all_mode=normal:all_opacity=0"
                        ));
                    }
                }
                let source = build_visual_filter_complex(
                    &config,
                    VisualFilterProfile::PreviewLowRes {
                        base: VisualFilterBase::Source,
                        width: 8,
                        height: 4,
                        fps: 12,
                        source_time_seconds: 0.0,
                    },
                );
                assert!(!source.contains("ov16"));
                assert!(!source.contains("[1:v:0]"));
            }
        }
    }

    #[test]
    fn effective_zero_overlay_opacity_bypasses_composition_without_changing_the_draft() {
        let mut config = default_config();
        config.container = "png".into();
        config.pixel_format = "rgba64be".into();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".into(),
            x: 0.5,
            y: 0.5,
            width: 0.25,
            opacity: 0.0004,
            anchor: "center".into(),
        });
        let expected = labeled_filter_chain(&["hflip".into()], "result");
        assert_eq!(
            build_overlay_filter_complex_with_filters(&config, &["hflip".into()], "result"),
            expected
        );
        assert_eq!(
            config.overlay.as_ref().unwrap().opacity.to_bits(),
            0.0004_f64.to_bits()
        );
        for value in [0.0, 0.0004, 0.0005, 0.145, 0.3335, 1.0] {
            let formatted = format!("{value:.3}");
            let expected: u16 = formatted.replace('.', "").parse().unwrap();
            assert_eq!(overlay::opacity_thousandths(value), Some(expected));
        }
        assert_eq!(overlay::opacity_thousandths(f64::NAN), None);
        assert_eq!(overlay::opacity_thousandths(-0.0), Some(0));
        assert!(high_depth_image_overlay("png", " rgb48le ", 1.0));
    }

    #[test]
    fn encode_overlay_filter_complex_pads_base_before_overlay() {
        let mut config = default_config();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".to_string(),
            x: 0.5,
            y: 0.5,
            width: 0.2,
            opacity: 1.0,
            anchor: "custom".to_string(),
        });

        let filter = build_encode_overlay_filter_complex(&config);

        assert!(filter.contains("[0:v:0]pad=ceil(iw/2)*2:ceil(ih/2)*2:0:0[base]"));
    }

    #[test]
    fn preview_low_res_filters_rebase_subtitle_timestamps_for_seeked_video() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());

        let filters = build_visual_filter_chain(
            &config,
            VisualFilterProfile::PreviewLowRes {
                base: VisualFilterBase::Video,
                width: 640,
                height: 360,
                fps: 24,
                source_time_seconds: 10.0,
            },
        );

        assert_eq!(
            filters,
            vec![
                "setpts=PTS+(round(10.000/TB))",
                "subtitles=filename=/tmp/sub.srt",
                "setpts=PTS-(round(10.000/TB))",
                EVEN_DIMENSIONS_FILTER,
                "fps=24",
                "scale=640:360",
                "setsar=1",
                "format=bgra",
            ]
        );
    }

    #[test]
    fn libx265_preview_does_not_copy_encoder_input_frames() {
        let mut config = default_config();
        config.video_codec = "libx265".into();
        config.flip_vertical = true;
        let context = VisualFilterContext::new(Some(48), Some(32));
        let profile = VisualFilterProfile::PreviewLowRes {
            base: VisualFilterBase::Video,
            width: 640,
            height: 360,
            fps: 24,
            source_time_seconds: 0.0,
        };

        assert_eq!(
            build_visual_filter_chain_with_context(&config, profile, context),
            [
                "vflip",
                "fps=24",
                "scale=640:360",
                "setsar=1",
                "format=bgra"
            ]
        );

        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "overlay.png".into(),
            opacity: 1.0,
            ..OverlayConfig::default()
        });
        let graph = build_visual_filter_complex_with_context(&config, profile, context);
        assert!(graph.contains("overlay=x="), "{graph}");
        assert!(!graph.contains("copy"), "{graph}");
    }

    #[test]
    fn preview_low_res_filter_complex_keeps_overlay_before_fps_and_scale() {
        let mut config = default_config();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".to_string(),
            x: 0.5,
            y: 0.5,
            width: 0.2,
            opacity: 1.0,
            anchor: "custom".to_string(),
        });

        let filter = build_visual_filter_complex(
            &config,
            VisualFilterProfile::PreviewLowRes {
                base: VisualFilterBase::Video,
                width: 640,
                height: 360,
                fps: 24,
                source_time_seconds: 0.0,
            },
        );

        assert!(filter.contains("[preview_export]fps=24,scale=640:360"));
    }

    #[test]
    fn preview_low_res_filters_keep_subtitle_timestamps_for_zero_start() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());

        let filters = build_visual_filter_chain(
            &config,
            VisualFilterProfile::PreviewLowRes {
                base: VisualFilterBase::Video,
                width: 640,
                height: 360,
                fps: 24,
                source_time_seconds: 0.0,
            },
        );

        assert!(!filters.iter().any(|filter| filter.starts_with("setpts=")));
    }

    #[test]
    fn test_audio_normalize_filter() {
        let mut config = default_config();
        config.audio_normalize = true;
        let filters = build_audio_filters(&config);
        assert_eq!(filters, vec!["loudnorm=I=-16:TP=-1.5:LRA=11"]);
    }

    #[test]
    fn test_audio_volume_filter() {
        let mut config = default_config();
        config.audio_volume = 150.0;
        let filters = build_audio_filters(&config);
        assert_eq!(filters, vec!["volume=1.500"]);
    }

    #[test]
    fn test_subtitle_burn_path_escaping() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("C:\\Media\\John's [cut],final.srt".to_string());

        let filters = build_video_filters(&config, true);

        assert_eq!(
            filters,
            vec![r"subtitles=filename=C\\:\\\\Media\\\\John\\\'s\\\ \[cut\]\,final.srt"]
        );
    }

    #[test]
    fn subtitle_clock_uses_export_trim_or_preview_seek_without_double_offset() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        config.start_time = Some("00:00:02.500".to_string());
        for profile in [
            VisualFilterProfile::ExportVideo,
            VisualFilterProfile::ExportImage,
        ] {
            let filters = build_visual_filter_chain(&config, profile).join(",");
            assert!(filters.contains(
                "setpts=PTS+(round(2.500/TB)),subtitles=filename=/tmp/sub.srt,setpts=PTS-(round(2.500/TB))"
            ));
        }
        for base in [VisualFilterBase::Video, VisualFilterBase::Image] {
            let profile = VisualFilterProfile::PreviewLowRes {
                base,
                width: 64,
                height: 48,
                fps: 10,
                source_time_seconds: 3.0,
            };
            let filters = build_visual_filter_chain(&config, profile).join(",");
            assert!(filters.contains(
                "setpts=PTS+(round(3.000/TB)),subtitles=filename=/tmp/sub.srt,setpts=PTS-(round(3.000/TB))"
            ));
            assert!(!filters.contains("2.500/TB"));
            let graph = build_visual_filter_complex(&config, profile);
            assert!(graph.contains("setpts=PTS+(round(3.000/TB))"));
            assert!(!graph.contains("2.500/TB"));
        }
    }

    #[test]
    fn export_subtitle_clock_uses_exact_signed_input_microseconds() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".into());
        for (start, offset) in [
            ("-.5", "-0.500"),
            ("-00:00:00.5", "-0.500"),
            ("-1:30", "-90.000"),
            ("-.123456789", "-0.123456"),
            (".123456789", "0.123456"),
            ("9223372036854.775807", "9223372036854.775807"),
        ] {
            config.start_time = Some(start.into());
            let filters = build_video_filters(&config, true).join(",");
            assert!(
                filters.contains(&format!(
                    "setpts=PTS+(round({offset}/TB)),subtitles=filename=/tmp/sub.srt,setpts=PTS-(round({offset}/TB))"
                )),
                "{start}: {filters}"
            );
        }
        config.start_time = Some("0.0000009".into());
        assert_eq!(
            build_video_filters(&config, true),
            ["subtitles=filename=/tmp/sub.srt"]
        );
        let profile = VisualFilterProfile::PreviewLowRes {
            base: VisualFilterBase::Video,
            width: 64,
            height: 48,
            fps: 10,
            source_time_seconds: 0.123_456_789,
        };
        assert!(
            build_visual_filter_chain(&config, profile)
                .join(",")
                .contains("setpts=PTS+(round(0.123457/TB))")
        );
    }

    #[test]
    fn test_subtitle_position_top_maps_to_alignment_6() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        config.subtitle_position = Some("top".to_string());

        let filters = build_video_filters(&config, true);

        assert_eq!(
            filters,
            vec!["subtitles=filename=/tmp/sub.srt:force_style=Alignment=6"]
        );
    }

    #[test]
    fn test_subtitle_position_middle_maps_to_alignment_10() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        config.subtitle_position = Some("middle".to_string());

        let filters = build_video_filters(&config, true);

        assert_eq!(
            filters,
            vec!["subtitles=filename=/tmp/sub.srt:force_style=Alignment=10"]
        );
    }

    #[test]
    fn test_subtitle_font_size_adds_force_style() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        config.subtitle_font_size = Some("28".to_string());

        let filters = build_video_filters(&config, true);

        assert_eq!(
            filters,
            vec!["subtitles=filename=/tmp/sub.srt:force_style=Fontsize=28"]
        );
    }

    #[test]
    fn lens_delogo_lut3d_and_restoration_filters_keep_expected_pipeline_order() {
        let mut config = default_config();
        config.rotation = "90".to_string();
        config.crop = Some(CropConfig {
            enabled: true,
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 80.0,
            source_width: None,
            source_height: None,
            aspect_ratio: None,
        });
        config.resolution = "480p".to_string();
        config.video_filters = crate::types::VideoFiltersConfig {
            temperature: crate::types::FilterValue {
                enabled: true,
                value: 5200,
            },
            denoise_enabled: true,
            denoise_mode: crate::types::DenoiseMode::HighQuality,
            denoise_strength: crate::types::FilterStrength::Low,
            detelecine_enabled: true,
            deinterlace: crate::types::DeinterlaceMode::Auto,
            stabilization_enabled: true,
            deblock: crate::types::FilterValue {
                enabled: true,
                value: 40,
            },
            sharpen: crate::types::FilterValue {
                enabled: true,
                value: 50,
            },
            sharpen_mode: crate::types::SharpenMode::Adaptive,
            lens_correction: crate::types::LensCorrectionConfig {
                enabled: true,
                k1: -20,
                k2: 10,
            },
            delogo: crate::types::DelogoConfig {
                enabled: true,
                x: 90,
                y: 70,
                width: 50,
                height: 40,
            },
            ..crate::types::VideoFiltersConfig::default()
        };
        config.lut3d = Some(crate::types::Lut3dConfig {
            enabled: true,
            path: "/tmp/look.cube".to_string(),
            interpolation: crate::types::Lut3dInterpolation::Tetrahedral,
        });

        let context = VisualFilterContext::new(Some(320), Some(240));
        let chain = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            context,
        );

        let pos = |prefix: &str| {
            chain
                .iter()
                .position(|item| item.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing filter {prefix} in {chain:?}"))
        };

        // Delogo uses post-crop dimensions (100x80): x=90 => max w=9, y=70 => max h=9.
        assert!(chain.contains(&"delogo=x=90:y=70:w=9:h=9".to_string()));
        assert!(pos("transpose=1") < pos("lenscorrection="));
        assert!(pos("lenscorrection=") < pos("split[frame_crop_exact_src]"));
        assert!(pos("split[frame_crop_exact_src]") < pos("delogo="));
        assert!(pos("delogo=") < pos("colortemperature="));
        assert!(pos("colortemperature=") < pos("lut3d="));
        assert!(pos("lut3d=") < pos("nlmeans="));
        assert!(pos("nlmeans=") < pos("fieldmatch"));
        assert!(pos("fieldmatch") < pos("decimate"));
        assert!(pos("decimate") < pos("bwdif="));
        assert!(pos("bwdif=") < pos("deshake="));
        assert!(pos("deshake=") < pos("deblock="));
        assert!(pos("deblock=") < pos("scale="));
        assert!(pos("scale=") < pos("cas="));
    }

    #[test]
    fn speed_and_fade_follow_subtitle_burn_and_emit_fps_only_for_export_video() {
        let mut config = default_config();
        config.subtitle_burn_path = Some("/tmp/sub.srt".to_string());
        config.start_time = Some("2.0".to_string());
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
        let context = VisualFilterContext {
            source_frame_rate: Some(30000.0 / 1001.0),
            output_duration_seconds: Some(4.0),
            ..VisualFilterContext::new(Some(640), Some(360))
        };

        let export_chain = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            context,
        );
        assert_eq!(
            export_chain,
            vec![
                "setpts=PTS+(round(2.000/TB))",
                "subtitles=filename=/tmp/sub.srt",
                "setpts=PTS-(round(2.000/TB))",
                "setpts=0.500000*PTS",
                "fps=29.97",
                "fade=t=in:st=0:d=0.500",
                "fade=t=out:st=3.000:d=1.000",
            ]
        );

        let preview_chain = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::PreviewLowRes {
                base: VisualFilterBase::Video,
                width: 320,
                height: 180,
                fps: 24,
                source_time_seconds: 2.0,
            },
            context,
        );
        assert_eq!(
            preview_chain,
            vec![
                "setpts=PTS+(round(2.000/TB))",
                "subtitles=filename=/tmp/sub.srt",
                "setpts=PTS-(round(2.000/TB))",
                "setpts=0.500000*PTS",
                "fade=t=in:st=0:d=0.500",
                "fade=t=out:st=3.000:d=1.000",
                "fps=24",
                "scale=320:180",
                "setsar=1",
                "format=bgra",
            ]
        );

        let fallback_fps_chain = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            VisualFilterContext {
                source_frame_rate: None,
                ..context
            },
        );
        assert!(fallback_fps_chain.contains(&"fps=30".to_string()));

        config.fps = "60".to_string();
        let explicit_fps_chain = build_visual_filter_chain_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            context,
        );
        assert!(explicit_fps_chain.contains(&"fps=60".to_string()));
    }

    #[test]
    fn overlay_composites_before_video_fades_in_export_and_preview() {
        let mut config = default_config();
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: "/tmp/logo.png".to_string(),
            x: 0.5,
            y: 0.5,
            width: 0.25,
            opacity: 1.0,
            anchor: "center".to_string(),
        });
        config.video_filters.fade_in_tenths = crate::types::FilterValue {
            enabled: true,
            value: 10,
        };
        config.video_filters.fade_out_tenths = crate::types::FilterValue {
            enabled: true,
            value: 15,
        };
        let context = VisualFilterContext {
            source_dimensions: Some((1280, 720)),
            source_frame_rate: Some(30.0),
            output_duration_seconds: Some(8.0),
            preview_fade_seek_offset_seconds: Some(0.5),
            ..VisualFilterContext::default()
        };

        let export_graph = build_visual_filter_complex_with_context(
            &config,
            VisualFilterProfile::ExportVideo,
            context,
        );
        let export_overlay_pos = export_graph
            .find("overlay=")
            .expect("export graph includes overlay");
        let export_fade_in_pos = export_graph
            .find("fade=t=in:st=0:d=1.000")
            .expect("export graph includes fade-in");
        let export_fade_out_pos = export_graph
            .find("fade=t=out:st=6.500:d=1.500")
            .expect("export graph includes fade-out");
        assert!(export_overlay_pos < export_fade_in_pos);
        assert!(export_overlay_pos < export_fade_out_pos);

        let encode_overlay_graph = build_encode_overlay_filter_complex(&config);
        let encode_overlay_pos = encode_overlay_graph
            .find("overlay=")
            .expect("encode overlay graph includes overlay");
        let encode_fade_in_pos = encode_overlay_graph
            .find("fade=t=in:st=0:d=1.000")
            .expect("encode overlay graph includes fade-in");
        assert!(encode_overlay_pos < encode_fade_in_pos);

        let preview_graph = build_visual_filter_complex_with_context(
            &config,
            VisualFilterProfile::PreviewLowRes {
                base: VisualFilterBase::Video,
                width: 320,
                height: 180,
                fps: 24,
                source_time_seconds: 0.5,
            },
            context,
        );
        let preview_overlay_pos = preview_graph
            .find("overlay=")
            .expect("preview graph includes overlay");
        let preview_fade_in_pos = preview_graph
            .find("setpts=PTS-STARTPTS+(0.500000)/TB,fade=t=in:st=0:d=1.000,fade=t=out:st=6.500:d=1.500,setpts=PTS-STARTPTS")
            .expect("preview graph wraps post-overlay fades with seek offset");
        assert!(preview_overlay_pos < preview_fade_in_pos);
    }
}
