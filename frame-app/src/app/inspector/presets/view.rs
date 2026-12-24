use crate::app::components::{
    FRAME_ICON_BUTTON_SM_SIZE, FRAME_ICON_SM_SIZE, FrameIconButtonSize, FrameIconButtonVariant,
    frame_icon_button, frame_list_item, frame_text_button,
};
use crate::app::input::{FrameTextInputKind, FrameTextInputSpec, frame_text_input_with_label};
use crate::app::primitives::{ButtonVariant, color};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{
    ConversionConfig, PresetDefinition, PresetOption, SourceMetadata, preset_options,
};
use crate::{assets, theme};
use gpui::prelude::{FluentBuilder, ParentElement, Styled};
use gpui::{
    ClickEvent, Context, FocusHandle, InteractiveElement, StatefulInteractiveElement, Window, div,
};

#[derive(Clone, Copy)]
pub(in crate::app) struct SettingsPresetsTabState<'a> {
    pub(in crate::app) locale: Locale,
    pub(in crate::app) config: &'a ConversionConfig,
    pub(in crate::app) metadata: Option<&'a SourceMetadata>,
    pub(in crate::app) settings_disabled: bool,
    pub(in crate::app) preset_name: &'a str,
    pub(in crate::app) preset_name_focus: Option<&'a FocusHandle>,
    pub(in crate::app) presets: &'a [PresetDefinition],
    pub(in crate::app) applied_preset_id: Option<&'a str>,
    pub(in crate::app) palette: &'static theme::ThemePalette,
}

pub(in crate::app) fn settings_presets_tab(
    state: SettingsPresetsTabState<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let palette = state.palette;
    let mut list = crate::app::components::frame_list_group();
    for mut option in preset_options(state.config, state.presets, state.metadata) {
        if !option.is_selected
            && option.is_compatible
            && state.applied_preset_id == Some(option.preset.id.as_str())
        {
            option.status = Some("Modified");
        }
        list = list.child(settings_preset_row(
            state.locale,
            option,
            state.settings_disabled,
            palette,
            window,
            cx,
        ));
    }

    crate::app::components::frame_field_group()
        .child(settings_presets_save_row(
            state.locale,
            state.preset_name,
            state.settings_disabled,
            state.preset_name_focus,
            palette,
            window,
            cx,
        ))
        .child(list)
}

fn settings_presets_save_row(
    locale: Locale,
    preset_name: &str,
    settings_disabled: bool,
    preset_name_focus: Option<&FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let save_enabled = !settings_disabled && !preset_name.trim().is_empty();
    div()
        .flex()
        .gap_2()
        .child(div().flex_1().child(frame_text_input_with_label(
            FrameTextInputSpec {
                id: "settings-preset-name-field",
                value: preset_name,
                placeholder: &locale.text(Message::PresetNameLabel),
                disabled: settings_disabled,
                focus: preset_name_focus,
                kind: FrameTextInputKind::PresetName,
            },
            &locale.text(Message::PresetNameA11y),
            palette,
            window,
            cx,
        )))
        .child(settings_save_preset_button(
            locale,
            save_enabled,
            palette,
            window,
            cx,
        ))
}

fn settings_save_preset_button(
    locale: Locale,
    enabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_text_button(
        "settings-save-preset",
        locale.text(Message::PresetSave),
        if palette.is_light() {
            ButtonVariant::Accent
        } else {
            ButtonVariant::Secondary
        },
        false,
        enabled,
        palette,
        window,
        cx,
    )
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        cx.stop_propagation();
        if enabled && root.save_preset_from_draft() {
            cx.notify();
        }
    }))
}

fn settings_preset_row(
    locale: Locale,
    option: PresetOption,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let preset = option.preset;
    let preset_id = preset.id.clone();
    let apply_all_id = preset.id.clone();
    let delete_id = preset.id.clone();
    let is_enabled = !settings_disabled && option.is_compatible;
    let selected = option.is_selected;
    let status = option.status;
    let name = localized_preset_name(locale, &preset);
    let status_id = format!(
        "preset-{}-{}",
        status.unwrap_or_default().to_lowercase(),
        preset.id
    );

    let status = status.map(|value| localized_preset_status(locale, value));
    frame_list_item(
        format!("preset-{}", preset.id),
        name.clone(),
        selected,
        is_enabled,
        palette,
        window,
        cx,
    )
    .when_some(
        status.clone(),
        gpui::StatefulInteractiveElement::aria_description,
    )
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        cx.stop_propagation();
        if is_enabled && root.apply_preset_to_selected(&preset_id) {
            cx.notify();
        }
    }))
    .child(div().min_w_0().flex_1().truncate().child(name))
    .child(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .when_some(status, |this, status| {
                this.child(
                    div()
                        .id(status_id.clone())
                        .debug_selector(move || status_id)
                        .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                        .font_weight(theme::TEXT_WEIGHT_REGULAR)
                        .text_color(color(if selected && option.is_compatible {
                            palette.success
                        } else {
                            palette.text_muted
                        }))
                        .child(theme::ui_text(&status)),
                )
            })
            .when(option.is_compatible, |this| {
                this.child(settings_preset_icon_button(
                    format!("settings-preset-apply-all-{apply_all_id}"),
                    assets::ICON_LIST_CHECKS,
                    locale.text(Message::PresetApplyFiles),
                    FrameIconButtonVariant::Ghost,
                    !settings_disabled,
                    palette,
                    move |root, window, cx| {
                        root.confirm_apply_preset_to_all(&apply_all_id, window, cx);
                    },
                    window,
                    cx,
                ))
            })
            .when(!preset.built_in, |this| {
                this.child(settings_preset_icon_button(
                    format!("settings-preset-delete-{delete_id}"),
                    assets::ICON_TRASH,
                    locale.text(Message::PresetDelete),
                    FrameIconButtonVariant::DestructiveGhost,
                    !settings_disabled,
                    palette,
                    move |root, _window, cx| {
                        if root.delete_preset(&delete_id) {
                            cx.notify();
                        }
                    },
                    window,
                    cx,
                ))
            }),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Preset icon actions need explicit a11y labels plus the existing visual button contract."
)]
fn settings_preset_icon_button(
    id: String,
    icon: &'static str,
    label: String,
    variant: FrameIconButtonVariant,
    enabled: bool,
    palette: &'static theme::ThemePalette,
    action: impl Fn(&mut FrameRoot, &mut Window, &mut Context<FrameRoot>) + 'static,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_icon_button(
        id,
        icon,
        label,
        variant,
        enabled,
        FrameIconButtonSize {
            button: FRAME_ICON_BUTTON_SM_SIZE,
            icon: FRAME_ICON_SM_SIZE,
        },
        palette,
        window,
        cx,
    )
    .on_click(cx.listener(move |root, _: &ClickEvent, window, cx| {
        cx.stop_propagation();
        if enabled {
            action(root, window, cx);
        }
    }))
}

pub(in crate::app::inspector) fn localized_preset_name(
    locale: Locale,
    preset: &PresetDefinition,
) -> String {
    if !preset.built_in {
        return preset.name.clone();
    }
    locale.text(match preset.id.as_str() {
        "balanced-mp4" => Message::PresetBalancedMp4,
        "broadcast-m2t" => Message::PresetBroadcastM2t,
        "m2ts-h264" => Message::PresetM2tsH264,
        "archive-hq" => Message::PresetArchiveHq,
        "web-share" => Message::PresetWebShare,
        "gif-web-small" => Message::PresetGifWebSmall,
        "gif-quality" => Message::PresetGifQuality,
        "audio-only" => Message::PresetAudioOnly,
        "audio-flac" => Message::PresetAudioFlac,
        "audio-alac" => Message::PresetAudioAlac,
        "audio-wav" => Message::PresetAudioWav,
        "social-tiktok" => Message::PresetSocialTiktok,
        "yt-1080p" => Message::PresetYt1080p,
        "yt-4k" => Message::PresetYt4k,
        "x-landscape" => Message::PresetXLandscape,
        "x-portrait" => Message::PresetXPortrait,
        "discord" => Message::PresetDiscord,
        _ => return preset.name.clone(),
    })
}
pub(in crate::app::inspector) fn localized_preset_status(locale: Locale, status: &str) -> String {
    locale.text(match status {
        "Applied" => Message::PresetApplied,
        "Modified" => Message::PresetModified,
        "Incompatible container" => Message::OutputIncompatibleContainer,
        "No source audio" => Message::PresetNoAudio,
        "Source track unavailable" => Message::PresetTrackUnavailable,
        "Incompatible audio for copying" => Message::PresetAudioIncompatible,
        _ => return status.to_owned(),
    })
}
