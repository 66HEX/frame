use crate::app::inspector::shared::{
    settings_filter_group, settings_filter_subcontrols, settings_hint_text, settings_warning_text,
};
use crate::app::inspector::state::SettingsDelogoPreviewState;
use crate::app::inspector::video_filters::controls::{
    settings_video_deinterlace_control, settings_video_delogo_control,
    settings_video_denoise_control, settings_video_detelecine_control,
    settings_video_filters_reset_all, settings_video_grayscale_control,
    settings_video_lens_correction_control, settings_video_lut3d_control,
    settings_video_sharpen_mode_control, settings_video_stabilization_control,
};
use crate::app::inspector::video_filters::range::{
    VideoFilterRangeTarget, settings_video_filter_range_field,
};
use crate::app::inspector::video_filters::spec::{video_filter_spec, video_sharpen_spec};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{ConversionConfig, SourceKind, SourceMetadata, source_kind_for};
use crate::theme;
use frame_core::capabilities::AvailableFilters;
use gpui::prelude::*;
use gpui::{Context, Window, div};

#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "The tab render function keeps the approved filter section order visible."
)]
pub(in crate::app) fn settings_video_filters_tab(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    available_filters: &AvailableFilters,
    delogo_preview: SettingsDelogoPreviewState<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let filters = config.video_filters;
    let is_image_source = source_kind_for(metadata) == SourceKind::Image;
    let has_audio = metadata.is_some_and(|meta| !meta.audio_tracks.is_empty());

    let restoration_items = [
        settings_video_denoise_control(
            locale,
            filters.denoise_enabled,
            filters.denoise_mode,
            filters.denoise_strength,
            is_image_source,
            available_filters,
            settings_disabled,
            palette,
            window,
            cx,
        )
        .into_any_element(),
        settings_video_filter_range_field(
            locale,
            video_filter_spec(
                VideoFilterRangeTarget::Deblock,
                filters.deblock.enabled,
                i32::try_from(filters.deblock.value).unwrap_or(25),
                available_filters,
            ),
            settings_disabled,
            palette,
            window,
            cx,
        )
        .into_any_element(),
        settings_video_filter_range_field(
            locale,
            video_filter_spec(
                VideoFilterRangeTarget::Deband,
                filters.deband.enabled,
                i32::try_from(filters.deband.value).unwrap_or(25),
                available_filters,
            ),
            settings_disabled,
            palette,
            window,
            cx,
        )
        .into_any_element(),
    ];

    let sharpen_block = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(settings_video_filter_range_field(
            locale,
            video_sharpen_spec(
                filters.sharpen.enabled,
                i32::try_from(filters.sharpen.value).unwrap_or(25),
                filters.sharpen_mode,
                available_filters,
            ),
            settings_disabled,
            palette,
            window,
            cx,
        ))
        .child(settings_video_sharpen_mode_control(
            locale,
            filters.sharpen_mode,
            available_filters,
            settings_disabled,
            palette,
            window,
            cx,
        ));

    let mut content = crate::app::components::frame_field_group()
        .gap(theme::ui_rem(
            theme::metrics::GROUP_GAP + theme::metrics::FIELD_GAP,
        ))
        .child(settings_video_filters_reset_all(
            locale,
            settings_disabled,
            palette,
            window,
            cx,
        ))
        .child(settings_filter_group(
            &locale.text(Message::FilterColor),
            [
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Brightness,
                        filters.color.brightness.enabled,
                        filters.color.brightness.value,
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Contrast,
                        filters.color.contrast.enabled,
                        i32::try_from(filters.color.contrast.value).unwrap_or(100),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Saturation,
                        filters.color.saturation.enabled,
                        i32::try_from(filters.color.saturation.value).unwrap_or(100),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Gamma,
                        filters.color.gamma.enabled,
                        i32::try_from(filters.color.gamma.value).unwrap_or(100),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Hue,
                        filters.hue.enabled,
                        filters.hue.value,
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Temperature,
                        filters.temperature.enabled,
                        i32::try_from(filters.temperature.value).unwrap_or(6500),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_lut3d_control(
                    locale,
                    config,
                    available_filters,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::FilterDetail),
            [
                sharpen_block.into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::GaussianBlur,
                        filters.gaussian_blur.enabled,
                        i32::try_from(filters.gaussian_blur.value).unwrap_or(20),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::FilterRestoration),
            restoration_items,
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::FilterStyle),
            [
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Vignette,
                        filters.vignette.enabled,
                        i32::try_from(filters.vignette.value).unwrap_or(35),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_grayscale_control(
                    locale,
                    filters.grayscale,
                    settings_disabled || !available_filters.hue,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ))
        .child(settings_filter_group(
            &locale.text(Message::FilterLensWatermark),
            [
                settings_video_lens_correction_control(
                    locale,
                    filters.lens_correction,
                    available_filters,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_delogo_control(
                    locale,
                    filters.delogo,
                    delogo_preview,
                    available_filters,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ));

    if !is_image_source {
        content = content.child(settings_filter_group(
            &locale.text(Message::FilterMotion),
            [
                settings_video_stabilization_control(
                    locale,
                    filters.stabilization_enabled,
                    available_filters.deshake,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_detelecine_control(
                    locale,
                    filters.detelecine_enabled,
                    available_filters,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_deinterlace_control(
                    locale,
                    filters.deinterlace,
                    settings_disabled || !available_filters.bwdif,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ));

        let has_selectable_subtitles = !config.selected_subtitle_tracks.is_empty()
            || !config.external_subtitle_tracks.is_empty();
        let speed_active = config.speed.enabled && config.speed.value != 100;
        let speed_disabled =
            settings_disabled || (has_selectable_subtitles && !config.speed.enabled);

        let mut speed_block =
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::Speed,
                        config.speed.enabled,
                        i32::try_from(config.speed.value).unwrap_or(100),
                        available_filters,
                    ),
                    speed_disabled,
                    palette,
                    window,
                    cx,
                ));
        if has_selectable_subtitles {
            let message = locale.text(Message::FilterSpeedSubtitleWarning);
            let notice = if speed_active {
                settings_warning_text(&message, palette)
            } else {
                settings_hint_text(&message, palette)
            };
            speed_block = speed_block.child(
                settings_filter_subcontrols().child(
                    notice
                        .id("settings-video-speed-subtitle-warning")
                        .debug_selector(|| "settings-video-speed-subtitle-warning".into()),
                ),
            );
        } else if has_audio {
            let speed_note = if config.processing_mode.copies_audio() {
                locale.text(Message::FilterSpeedCopiedAudio)
            } else if !available_filters.atempo {
                locale.text(Message::FilterSpeedAtempoMissing)
            } else {
                locale.text(Message::FilterSpeedAudioTempo)
            };
            speed_block = speed_block.child(
                settings_filter_subcontrols().child(settings_hint_text(&speed_note, palette)),
            );
        }
        content = content.child(settings_filter_group(
            &locale.text(Message::FilterTiming),
            [
                speed_block.into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::FadeIn,
                        filters.fade_in_tenths.enabled,
                        i32::try_from(filters.fade_in_tenths.value).unwrap_or(10),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
                settings_video_filter_range_field(
                    locale,
                    video_filter_spec(
                        VideoFilterRangeTarget::FadeOut,
                        filters.fade_out_tenths.enabled,
                        i32::try_from(filters.fade_out_tenths.value).unwrap_or(10),
                        available_filters,
                    ),
                    settings_disabled,
                    palette,
                    window,
                    cx,
                )
                .into_any_element(),
            ],
            palette,
        ));
    }

    content
}
