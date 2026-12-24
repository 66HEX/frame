use super::file_button::settings_subtitle_file_button;
use crate::app::components::{FrameOption, frame_option_field};
use crate::app::inspector::panel::settings_field;
use crate::app::inspector::shared::{settings_hint_text, settings_warning_text};
use crate::app::inspector::subtitles::burn_in::{
    settings_subtitle_burn_file_row, settings_subtitle_style_controls,
};
use crate::app::inspector::subtitles::state::{
    SettingsSubtitleColorInputFocuses, SettingsSubtitleColorPopoverFocuses,
    SettingsSubtitleColorTarget, SettingsSubtitleFocuses, SettingsSubtitleHsv,
    SettingsSubtitleMode, SettingsSubtitlePopover, SettingsSubtitleSelectFocuses,
};
use crate::app::inspector::subtitles::tracks::{
    settings_external_subtitles_section, settings_subtitle_track_button,
};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{ConversionConfig, SourceMetadata, subtitle_track_options};
use crate::theme;
use gpui::prelude::*;
use gpui::{Context, FocusHandle, ScrollHandle, Window};

#[derive(Clone, Copy)]
pub(in crate::app) struct SettingsSubtitlesTabState<'a> {
    pub(in crate::app) locale: Locale,
    pub(in crate::app) config: &'a ConversionConfig,
    pub(in crate::app) metadata: Option<&'a SourceMetadata>,
    pub(in crate::app) settings_disabled: bool,
    pub(in crate::app) available_filters: &'a frame_core::capabilities::AvailableFilters,
    pub(in crate::app) available_encoders: &'a frame_core::capabilities::AvailableEncoders,
    pub(in crate::app) subtitle_fonts: &'a [String],
    pub(in crate::app) focuses: SettingsSubtitleFocuses<'a>,
    pub(in crate::app) external_language_focus: Option<&'a FocusHandle>,
    pub(in crate::app) external_title_focus: Option<&'a FocusHandle>,
    pub(in crate::app) external_track_index: Option<usize>,
    pub(in crate::app) mode: SettingsSubtitleMode,
    pub(in crate::app) color_focuses: SettingsSubtitleColorInputFocuses<'a>,
    pub(in crate::app) active_popover: Option<SettingsSubtitlePopover>,
    pub(in crate::app) rendered_popover: Option<SettingsSubtitlePopover>,
    pub(in crate::app) font_select_scroll_handle: &'a ScrollHandle,
    pub(in crate::app) font_size_select_scroll_handle: &'a ScrollHandle,
    pub(in crate::app) font_color_draft: &'a str,
    pub(in crate::app) outline_color_draft: &'a str,
    pub(in crate::app) font_color_hsv_draft: SettingsSubtitleHsv,
    pub(in crate::app) outline_color_hsv_draft: SettingsSubtitleHsv,
    pub(in crate::app) palette: &'static theme::ThemePalette,
}

#[derive(Clone, Copy)]
pub(super) struct SettingsSubtitleStyleState<'a> {
    pub(super) config: &'a ConversionConfig,
    pub(super) disabled: bool,
    pub(super) subtitle_fonts: &'a [String],
    pub(super) focuses: SettingsSubtitleFocuses<'a>,
    pub(super) color_focuses: SettingsSubtitleColorInputFocuses<'a>,
    pub(super) active_popover: Option<SettingsSubtitlePopover>,
    pub(super) rendered_popover: Option<SettingsSubtitlePopover>,
    pub(super) font_select_scroll_handle: &'a ScrollHandle,
    pub(super) font_size_select_scroll_handle: &'a ScrollHandle,
    pub(super) font_color_draft: &'a str,
    pub(super) outline_color_draft: &'a str,
    pub(super) font_color_hsv_draft: SettingsSubtitleHsv,
    pub(super) outline_color_hsv_draft: SettingsSubtitleHsv,
    pub(super) palette: &'static theme::ThemePalette,
}

pub(super) struct SettingsSubtitleColorFieldSpec<'a> {
    pub(super) label: &'a str,
    pub(super) id: &'static str,
    pub(super) value: String,
    pub(super) disabled: bool,
    pub(super) target: SettingsSubtitleColorTarget,
    pub(super) popover_focuses: SettingsSubtitleColorPopoverFocuses<'a>,
    pub(super) focus: Option<&'a FocusHandle>,
    pub(super) active_popover: Option<SettingsSubtitlePopover>,
    pub(super) rendered_popover: Option<SettingsSubtitlePopover>,
    pub(super) draft: &'a str,
    pub(super) hsv: SettingsSubtitleHsv,
    pub(super) palette: &'static theme::ThemePalette,
}

#[derive(Clone, Copy)]
pub(super) struct SettingsSubtitleFontSelectState<'a> {
    pub(super) config: &'a ConversionConfig,
    pub(super) disabled: bool,
    pub(super) subtitle_fonts: &'a [String],
    pub(super) active_popover: Option<SettingsSubtitlePopover>,
    pub(super) rendered_popover: Option<SettingsSubtitlePopover>,
    pub(super) popover: SettingsSubtitlePopover,
    pub(super) scroll_handle: &'a ScrollHandle,
    pub(super) focuses: SettingsSubtitleSelectFocuses<'a>,
    pub(super) palette: &'static theme::ThemePalette,
}

#[derive(Clone, Copy)]
pub(super) struct SettingsSubtitleFontSizeSelectState<'a> {
    pub(super) config: &'a ConversionConfig,
    pub(super) disabled: bool,
    pub(super) active_popover: Option<SettingsSubtitlePopover>,
    pub(super) rendered_popover: Option<SettingsSubtitlePopover>,
    pub(super) popover: SettingsSubtitlePopover,
    pub(super) scroll_handle: &'a ScrollHandle,
    pub(super) focuses: SettingsSubtitleSelectFocuses<'a>,
    pub(super) palette: &'static theme::ThemePalette,
}

#[expect(
    clippy::large_types_passed_by_value,
    reason = "Tab render state is a short-lived bundle of references and copyable focus handles consumed during render."
)]
pub(in crate::app) fn settings_subtitles_tab(
    state: SettingsSubtitlesTabState<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let palette = state.palette;
    let locale = state.locale;
    let content = crate::app::components::frame_field_group().child(
        settings_field(&locale.text(Message::SubtitleType), palette).child(
            settings_subtitle_mode_grid(locale, state.mode, palette, window, cx),
        ),
    );

    match state.mode {
        SettingsSubtitleMode::Selectable => {
            content.child(settings_selectable_subtitles_content(&state, window, cx))
        }
        SettingsSubtitleMode::BurnIn => {
            content.child(settings_burn_in_subtitles_content(&state, window, cx))
        }
    }
}

pub(super) fn settings_subtitle_mode_grid(
    locale: Locale,
    mode: SettingsSubtitleMode,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let choices = [
        (
            SettingsSubtitleMode::Selectable,
            Message::SubtitleSelectable,
            "settings-subtitle-mode-selectable",
        ),
        (
            SettingsSubtitleMode::BurnIn,
            Message::SubtitleBurnIn,
            "settings-subtitle-mode-burn-in",
        ),
    ]
    .into_iter()
    .map(|(candidate, label, id)| {
        FrameOption::new(
            id,
            locale.text(label),
            mode == candidate,
            true,
            move |root, _, cx| {
                if root.select_subtitle_mode(candidate) {
                    cx.notify();
                }
            },
        )
    })
    .collect();
    frame_option_field(
        "subtitle-type",
        locale.text(Message::SubtitleType),
        choices,
        palette,
        window,
        cx,
    )
}

pub(super) fn settings_selectable_subtitles_content(
    state: &SettingsSubtitlesTabState<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let palette = state.palette;
    let locale = state.locale;
    let speed_active = state.config.speed.enabled && state.config.speed.value != 100;
    let has_selectable_subtitles = !state.config.selected_subtitle_tracks.is_empty()
        || !state.config.external_subtitle_tracks.is_empty();
    let mut content = crate::app::components::frame_field_group();
    if speed_active {
        let notice = if has_selectable_subtitles {
            settings_warning_text(
                &locale.text(Message::SubtitleSpeedWarning {
                    speed: state.config.speed.value.to_string(),
                }),
                palette,
            )
        } else {
            settings_hint_text(
                &locale.text(Message::SubtitleSpeedHint {
                    speed: state.config.speed.value.to_string(),
                }),
                palette,
            )
        };
        content = content.child(
            notice
                .id("settings-subtitle-speed-warning")
                .debug_selector(|| "settings-subtitle-speed-warning".into()),
        );
    }
    let content = content.child(settings_external_subtitles_section(state, window, cx));

    let track_options = subtitle_track_options(
        state.config,
        state.metadata,
        state.settings_disabled,
        state.available_encoders,
    );
    if track_options.is_empty() {
        return content.child(
            settings_field(&locale.text(Message::AudioSourceTracks), palette).child(
                settings_hint_text(&locale.text(Message::SubtitleNoSubtitles), palette),
            ),
        );
    }

    let mut list = crate::app::components::frame_list_group();
    for option in track_options {
        list = list.child(settings_subtitle_track_button(
            locale, option, palette, window, cx,
        ));
    }

    content.child(settings_field(&locale.text(Message::AudioSourceTracks), palette).child(list))
}

pub(super) fn settings_burn_in_subtitles_content(
    state: &SettingsSubtitlesTabState<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let config = state.config;
    let palette = state.palette;
    let locale = state.locale;
    let copy_mode = config.processing_mode.copies_video();
    let burn_in_disabled =
        state.settings_disabled || copy_mode || !state.available_filters.subtitles;
    let mut burn_in_section = settings_field(&locale.text(Message::SubtitleBurnFile), palette)
        .child(settings_subtitle_file_button(
            locale,
            SettingsSubtitleMode::BurnIn,
            !burn_in_disabled,
            state.focuses.burn_file,
            palette,
            window,
            cx,
        ))
        .child(settings_hint_text(
            &locale.text(if copy_mode {
                Message::SubtitleBurnCopyDisabled
            } else if !state.available_filters.subtitles {
                Message::SubtitleBurnUnavailable
            } else {
                Message::SubtitleBurnReencode
            }),
            palette,
        ));

    if config.subtitle_burn_path.is_some() {
        burn_in_section = burn_in_section.child(settings_subtitle_burn_file_row(
            locale,
            config,
            state.settings_disabled || copy_mode,
            palette,
            window,
            cx,
        ));
    }

    let content = crate::app::components::frame_field_group().child(burn_in_section);

    if copy_mode || !state.available_filters.subtitles {
        return content;
    }

    content.child(
        settings_field(&locale.text(Message::SubtitleStyle), palette).child(
            settings_subtitle_style_controls(
                locale,
                SettingsSubtitleStyleState {
                    config,
                    disabled: burn_in_disabled,
                    subtitle_fonts: state.subtitle_fonts,
                    focuses: state.focuses,
                    color_focuses: state.color_focuses,
                    active_popover: state.active_popover,
                    rendered_popover: state.rendered_popover,
                    font_select_scroll_handle: state.font_select_scroll_handle,
                    font_size_select_scroll_handle: state.font_size_select_scroll_handle,
                    font_color_draft: state.font_color_draft,
                    outline_color_draft: state.outline_color_draft,
                    font_color_hsv_draft: state.font_color_hsv_draft,
                    outline_color_hsv_draft: state.outline_color_hsv_draft,
                    palette,
                },
                window,
                cx,
            ),
        ),
    )
}
