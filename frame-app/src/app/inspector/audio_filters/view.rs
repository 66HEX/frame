use crate::app::inspector::audio_filters::controls::{
    settings_audio_compressor_control, settings_audio_dynamic_normalize_control,
    settings_audio_filters_reset_all, settings_audio_normalize_control,
};
use crate::app::inspector::audio_filters::range::{
    AudioFilterRangeTarget, settings_audio_filter_range_field,
};
use crate::app::inspector::audio_filters::spec::audio_filter_spec;
use crate::app::inspector::shared::{
    settings_filter_group, settings_filter_subcontrols, settings_hint_text,
};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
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
#[expect(
    clippy::too_many_arguments,
    reason = "This localized renderer keeps the existing control and diagnostic logic together."
)]
pub(in crate::app) fn settings_audio_filters_tab(
    locale: Locale,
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
    let mut stereo_block =
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(settings_audio_filter_range_field(
                locale,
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
        stereo_block = stereo_block.child(settings_filter_subcontrols().child(settings_hint_text(
            &locale.text(Message::AudioFilterStereoHint),
            palette,
        )));
    }

    let mut timing_items = Vec::new();
    if show_audio_speed {
        timing_items.push(
            settings_audio_filter_range_field(
                locale,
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
            )
            .into_any_element(),
        );
    }
    timing_items.push(
        settings_audio_filter_range_field(
            locale,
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
        )
        .into_any_element(),
    );
    timing_items.push(
        settings_audio_filter_range_field(
            locale,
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
        )
        .into_any_element(),
    );

    crate::app::components::frame_field_group()
        .gap(theme::ui_rem(
            theme::metrics::GROUP_GAP + theme::metrics::FIELD_GAP,
        ))
        .child(settings_audio_filters_reset_all(
            locale,
            controls_disabled,
            palette,
            window,
            cx,
        ))
        .child(settings_filter_group(
            &locale.text(Message::AudioFilterLevels),
            [
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_normalize_control(
                    locale,
                    config.audio_normalize,
                    filters.loudnorm_preset,
                    available_filters.loudnorm,
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_compressor_control(
                    locale,
                    filters.compressor_enabled,
                    filters.compressor_strength,
                    available_filters.acompressor,
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_audio_dynamic_normalize_control(
                    locale,
                    filters.dynamic_normalize_enabled,
                    filters.dynamic_normalize_strength,
                    available_filters.dynaudnorm,
                    controls_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::AudioFilterTone),
            [
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                stereo_block.into_any_element(),
            ],
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::AudioFilterCleanup),
            [
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
                settings_audio_filter_range_field(
                    locale,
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
                )
                .into_any_element(),
            ],
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::FilterTiming),
            timing_items,
            palette,
        ))
}
