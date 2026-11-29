use crate::app::inspector::audio_filters::controls::{
    settings_audio_compressor_control, settings_audio_dynamic_normalize_control,
    settings_audio_filters_reset_all, settings_audio_normalize_control,
};
use crate::app::inspector::audio_filters::range::{
    AudioFilterRangeTarget, settings_audio_filter_range_field,
};
use crate::app::inspector::audio_filters::spec::audio_filter_spec;
use crate::app::inspector::panel::settings_field;
use crate::app::inspector::shared::settings_hint_text;
use crate::app::root::FrameRoot;
use crate::settings::{
    ConversionConfig, SourceKind, SourceMetadata, is_audio_only_container, source_kind_for,
    stereo_width_available,
};
use crate::theme;
use frame_core::capabilities::AvailableFilters;
use gpui::prelude::*;
use gpui::{Context, Window, div};

#[expect(
    clippy::too_many_lines,
    reason = "The tab render function keeps the approved filter section order visible."
)]
pub(in crate::app) fn settings_audio_filters_tab(
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    available_filters: &AvailableFilters,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let filters = config.audio_filters;
    let controls_disabled = settings_disabled || config.processing_mode.copies_audio();
    let width_available = stereo_width_available(config, metadata);
    let show_audio_speed = source_kind_for(metadata) == SourceKind::Audio
        || is_audio_only_container(&config.container);
    let mut stereo = settings_field("Stereo", palette).child(settings_audio_filter_range_field(
        audio_filter_spec(
            AudioFilterRangeTarget::StereoWidth,
            filters.stereo_width.enabled,
            i32::try_from(filters.stereo_width.value).unwrap_or(100),
            available_filters,
        ),
        controls_disabled || !width_available,
        palette,
        window,
        cx,
    ));
    if !width_available {
        stereo = stereo.child(settings_hint_text(
            "Stereo width needs stereo audio. Select stereo tracks or choose Stereo in Channels.",
            palette,
        ));
    }

    let mut timing_and_transitions = settings_field("Timing & Transitions", palette);
    if show_audio_speed {
        timing_and_transitions = timing_and_transitions.child(settings_audio_filter_range_field(
            audio_filter_spec(
                AudioFilterRangeTarget::Speed,
                config.speed.enabled,
                i32::try_from(config.speed.value).unwrap_or(100),
                available_filters,
            ),
            controls_disabled,
            palette,
            window,
            cx,
        ));
    }
    timing_and_transitions = timing_and_transitions
        .child(settings_audio_filter_range_field(
            audio_filter_spec(
                AudioFilterRangeTarget::FadeIn,
                filters.fade_in_tenths.enabled,
                i32::try_from(filters.fade_in_tenths.value).unwrap_or(10),
                available_filters,
            ),
            controls_disabled,
            palette,
            window,
            cx,
        ))
        .child(settings_audio_filter_range_field(
            audio_filter_spec(
                AudioFilterRangeTarget::FadeOut,
                filters.fade_out_tenths.enabled,
                i32::try_from(filters.fade_out_tenths.value).unwrap_or(10),
                available_filters,
            ),
            controls_disabled,
            palette,
            window,
            cx,
        ));

    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(settings_audio_filters_reset_all(
            controls_disabled,
            palette,
            window,
            cx,
        ))
        .child(
            settings_field("Level", palette)
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::Volume,
                        true,
                        i32::try_from(config.audio_volume).unwrap_or(200),
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_normalize_control(
                    config.audio_normalize,
                    filters.loudnorm_preset,
                    available_filters.loudnorm,
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::Limiter,
                        filters.limiter.enabled,
                        filters.limiter.value,
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )),
        )
        .child(
            settings_field("Dynamics", palette)
                .child(settings_audio_compressor_control(
                    filters.compressor_enabled,
                    filters.compressor_strength,
                    available_filters.acompressor,
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_dynamic_normalize_control(
                    filters.dynamic_normalize_enabled,
                    filters.dynamic_normalize_strength,
                    available_filters.dynaudnorm,
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )),
        )
        .child(
            settings_field("Tone", palette)
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::Bass,
                        filters.bass.enabled,
                        filters.bass.value,
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::Treble,
                        filters.treble.enabled,
                        filters.treble.value,
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::HighPass,
                        filters.high_pass.enabled,
                        i32::try_from(filters.high_pass.value).unwrap_or(80),
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::LowPass,
                        filters.low_pass.enabled,
                        i32::try_from(filters.low_pass.value).unwrap_or(16_000),
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )),
        )
        .child(
            settings_field("Cleanup", palette)
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::NoiseReduction,
                        filters.noise_reduction.enabled,
                        i32::try_from(filters.noise_reduction.value).unwrap_or(12),
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::DeEsser,
                        filters.de_esser.enabled,
                        i32::try_from(filters.de_esser.value).unwrap_or(35),
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::SilenceRemove,
                        filters.silence_remove.enabled,
                        filters.silence_remove.value,
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_audio_filter_range_field(
                    audio_filter_spec(
                        AudioFilterRangeTarget::DeClick,
                        filters.de_click.enabled,
                        i32::try_from(filters.de_click.value).unwrap_or(50),
                        available_filters,
                    ),
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )),
        )
        .child(stereo)
        .child(timing_and_transitions)
}
