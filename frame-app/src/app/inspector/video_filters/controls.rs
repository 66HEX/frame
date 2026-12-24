use crate::app::components::{
    FRAME_ICON_BUTTON_SM_SIZE, FRAME_ICON_SM_SIZE, FrameIconButtonSize, FrameIconButtonVariant,
    FrameOption, frame_checkbox_row, frame_icon_button, frame_icon_button_with_motion_key,
    frame_option_field, frame_text_button, frame_text_button_inner, frame_text_button_with_focus,
};
use crate::app::inspector::shared::{
    format_lens_coefficient, settings_filter_slider_row, settings_filter_subcontrols,
    settings_hint_text, settings_sub_label, settings_value_row,
};
use crate::app::inspector::state::SettingsDelogoPreviewState;
use crate::app::inspector::video_filters::range::{
    VideoFilterRangeTarget, settings_video_filter_range_slider,
};
use crate::app::inspector::video_filters::spec::{
    apply_video_filter_range, deinterlace_id, denoise_mode_available, denoise_mode_id,
    filter_strength_id, lut3d_interpolation_id, sharpen_mode_id, video_target_id,
};
use crate::app::layout::SETTINGS_CONTROL_HEIGHT;
use crate::app::primitives::{ButtonVariant, button_colors, color};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{
    ConversionConfig, DeinterlaceMode, DelogoConfig, DenoiseMode, FilterStrength,
    LensCorrectionConfig, Lut3dInterpolation, SharpenMode, apply_lut3d_enabled,
    apply_lut3d_interpolation, apply_lut3d_path, apply_video_deinterlace, apply_video_delogo,
    apply_video_denoise, apply_video_denoise_mode, apply_video_detelecine, apply_video_grayscale,
    apply_video_lens_correction, apply_video_sharpen_mode, apply_video_stabilization,
    lut3d_file_label, reset_video_filters,
};
use crate::{assets, theme};
use frame_core::capabilities::AvailableFilters;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, KeyDownEvent, Window, div};

pub(super) fn settings_video_stabilization_control(
    locale: Locale,
    checked: bool,
    available: bool,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let disabled = settings_disabled || (!available && !checked);
    let focus = window
        .use_keyed_state("settings-video-stabilization-focus", cx, |_, cx| {
            cx.focus_handle()
        })
        .read(cx)
        .clone()
        .tab_stop(!disabled);
    crate::app::components::frame_checkbox_row_with_focus(
        "settings-video-stabilization-toggle",
        locale.text(Message::FilterStabilize),
        "",
        checked,
        disabled,
        &focus,
        palette,
        window,
        cx,
        move |root, _event, _window, cx| {
            toggle_stabilization(root, checked, disabled, cx);
        },
    )
    .debug_selector(|| "settings-video-stabilization-toggle".into())
    .on_key_down(cx.listener(move |root, event: &KeyDownEvent, window, cx| {
        if focus.is_focused(window) && matches!(event.keystroke.key.as_str(), "space" | "enter") {
            cx.stop_propagation();
            toggle_stabilization(root, checked, disabled, cx);
        }
    }))
}

fn toggle_stabilization(
    root: &mut FrameRoot,
    checked: bool,
    disabled: bool,
    cx: &mut Context<FrameRoot>,
) {
    if disabled || (!checked && !root.available_filters.deshake) {
        return;
    }
    if root.update_selected_config(|config| apply_video_stabilization(config, !checked)) {
        cx.notify();
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "The control receives explicit localization, state, constraints and rendering context."
)]
pub(super) fn settings_video_filter_reset(
    locale: Locale,
    target: VideoFilterRangeTarget,
    default_value: i32,
    enabled_after_reset: bool,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_icon_button(
        format!("settings-video-filter-{}-reset", video_target_id(target)),
        assets::ICON_REFRESH,
        locale.text(Message::FilterReset),
        FrameIconButtonVariant::Ghost,
        !disabled,
        FrameIconButtonSize {
            button: FRAME_ICON_BUTTON_SM_SIZE,
            icon: FRAME_ICON_SM_SIZE,
        },
        palette,
        window,
        cx,
    )
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        if disabled {
            return;
        }
        if root.update_selected_config(|config| {
            apply_video_filter_range(config, target, enabled_after_reset, default_value)
        }) {
            cx.notify();
        }
    }))
}

pub(super) fn settings_video_lut3d_control(
    locale: Locale,
    config: &ConversionConfig,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let lut_available = available_filters.lut3d;
    let has_path = config
        .lut3d
        .as_ref()
        .is_some_and(|lut| !lut.path.trim().is_empty());
    let lut_enabled = has_path && config.lut3d.as_ref().is_some_and(|lut| lut.enabled);
    let toggle_disabled = settings_disabled || !has_path || (!lut_available && !lut_enabled);
    let choose_enabled = !settings_disabled && lut_available;
    let choose_focus = window
        .use_keyed_state("settings-video-lut3d-choose-focus", cx, |_, cx| {
            cx.focus_handle()
        })
        .read(cx)
        .clone()
        .tab_stop(choose_enabled);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-video-lut3d-toggle",
            locale.text(Message::FilterLutEnable),
            if lut_available {
                String::new()
            } else {
                locale.text(Message::FilterLutUnavailable)
            },
            lut_enabled,
            toggle_disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if toggle_disabled {
                    return;
                }
                if root.update_selected_config(|config| apply_lut3d_enabled(config, !lut_enabled)) {
                    cx.notify();
                }
            },
        ))
        .child(
            settings_filter_subcontrols()
                .child(settings_video_lut3d_file_row(
                    locale,
                    config,
                    !settings_disabled && has_path,
                    has_path,
                    palette,
                    window,
                    cx,
                ))
                .child(
                    frame_text_button_with_focus(
                        "settings-video-lut3d-choose",
                        locale.text(Message::FilterLutChoose),
                        if palette.is_light() {
                            ButtonVariant::Accent
                        } else {
                            ButtonVariant::Outline
                        },
                        false,
                        choose_enabled,
                        &choose_focus,
                        palette,
                        window,
                        cx,
                    )
                    .w_full()
                    .on_click(cx.listener(
                        move |root, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if choose_enabled {
                                root.prompt_lut3d_file(window, cx);
                            }
                        },
                    )),
                )
                .child(settings_video_lut3d_interpolation_field(
                    locale,
                    config,
                    !settings_disabled && lut_available,
                    palette,
                    window,
                    cx,
                )),
        )
}

fn settings_video_lut3d_file_row(
    locale: Locale,
    config: &ConversionConfig,
    clear_enabled: bool,
    has_path: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let clear_focus = window
        .use_keyed_state("settings-video-lut3d-clear-focus", cx, |_, cx| {
            cx.focus_handle()
        })
        .read(cx)
        .clone()
        .tab_stop(clear_enabled);
    let file_label = if has_path {
        lut3d_file_label(config)
    } else {
        locale.text(Message::FilterLutSelect)
    };
    let pill_colors = button_colors(ButtonVariant::Secondary, false, has_path, palette);

    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .id("settings-video-lut3d-filename")
                .debug_selector(|| "settings-video-lut3d-filename".to_string())
                .h(theme::ui_rem(SETTINGS_CONTROL_HEIGHT))
                .min_w_0()
                .flex_1()
                .flex()
                .items_center()
                .rounded(theme::ui_rem(theme::RADIUS_MD))
                .px(theme::ui_rem(theme::metrics::CONTROL_PADDING_X))
                .bg(color(pill_colors.background))
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .font_weight(theme::TEXT_WEIGHT_MEDIUM)
                .text_color(color(pill_colors.foreground))
                .opacity(pill_colors.opacity)
                .child(div().min_w_0().truncate().child(file_label)),
        )
        .child(
            frame_icon_button_with_motion_key(
                "settings-video-lut3d-clear",
                "settings-video-lut3d-clear",
                assets::ICON_TRASH,
                locale.text(Message::FilterLutClear),
                FrameIconButtonVariant::DestructiveGhost,
                clear_enabled,
                FrameIconButtonSize {
                    button: SETTINGS_CONTROL_HEIGHT,
                    icon: FRAME_ICON_SM_SIZE,
                },
                Some(&clear_focus),
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
                cx.stop_propagation();
                if !clear_enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_lut3d_path(config, None)) {
                    cx.notify();
                }
            })),
        )
}

fn settings_video_lut3d_interpolation_field(
    locale: Locale,
    config: &ConversionConfig,
    interp_enabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let interpolation = config
        .lut3d
        .as_ref()
        .map_or_else(Lut3dInterpolation::default, |lut| lut.interpolation);
    let mut interp_choices = Vec::new();
    for (candidate, label) in [
        (Lut3dInterpolation::Nearest, "Nearest"),
        (Lut3dInterpolation::Trilinear, "Trilinear"),
        (Lut3dInterpolation::Tetrahedral, "Tetrahedral"),
        (Lut3dInterpolation::Pyramid, "Pyramid"),
        (Lut3dInterpolation::Prism, "Prism"),
    ] {
        interp_choices.push(FrameOption::new(
            format!(
                "settings-video-lut3d-interp-{}",
                lut3d_interpolation_id(candidate)
            ),
            localize_filter_text(locale, label),
            interpolation == candidate,
            interp_enabled,
            move |root, _window, cx| {
                if !interp_enabled {
                    return;
                }
                if root
                    .update_selected_config(|config| apply_lut3d_interpolation(config, candidate))
                {
                    cx.notify();
                }
            },
        ));
    }
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(settings_sub_label(
            &locale.text(Message::FilterInterpolation),
            palette,
        ))
        .child(frame_option_field(
            "video-lut3d-interpolation-select",
            locale.text(Message::FilterLutInterpolation),
            interp_choices,
            palette,
            window,
            cx,
        ))
}

pub(super) fn settings_video_sharpen_mode_control(
    locale: Locale,
    mode: SharpenMode,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut choices = Vec::new();
    for (candidate, label, available) in [
        (SharpenMode::Standard, "Standard", available_filters.unsharp),
        (SharpenMode::Adaptive, "Adaptive", available_filters.cas),
    ] {
        let enabled = !settings_disabled && available;
        choices.push(FrameOption::new(
            format!("settings-video-sharpen-mode-{}", sharpen_mode_id(candidate)),
            localize_filter_text(locale, label),
            mode == candidate,
            enabled,
            move |root, _window, cx| {
                if !enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_video_sharpen_mode(config, candidate))
                {
                    cx.notify();
                }
            },
        ));
    }
    settings_filter_subcontrols().child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(settings_sub_label(
                &locale.text(Message::FilterMode),
                palette,
            ))
            .child(frame_option_field(
                "video-sharpen-mode-select",
                locale.text(Message::FilterSharpenMode),
                choices,
                palette,
                window,
                cx,
            )),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Denoise controls render toggle, mode, and strength with capability gating."
)]
pub(super) fn settings_video_denoise_control(
    locale: Locale,
    enabled: bool,
    mode: DenoiseMode,
    strength: FilterStrength,
    is_image_source: bool,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mode_available = denoise_mode_available(mode, is_image_source, available_filters);
    let toggle_disabled = settings_disabled || (!mode_available && !enabled);
    let strength_disabled = settings_disabled || !mode_available;
    let mode_choices = denoise_mode_options(
        locale,
        mode,
        is_image_source,
        available_filters,
        settings_disabled,
    );
    let strength_choices = denoise_strength_options(locale, strength, strength_disabled);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-video-denoise-toggle",
            locale.text(Message::FilterDenoise),
            if mode_available {
                String::new()
            } else {
                locale.text(Message::FilterDenoiseUnavailable)
            },
            enabled,
            toggle_disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if toggle_disabled {
                    return;
                }
                if root.update_selected_config(|config| {
                    apply_video_denoise(config, !enabled, strength)
                }) {
                    cx.notify();
                }
            },
        ))
        .child(
            settings_filter_subcontrols()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(settings_sub_label(
                            &locale.text(Message::FilterMode),
                            palette,
                        ))
                        .child(frame_option_field(
                            "video-denoise-mode-select",
                            locale.text(Message::FilterDenoiseMode),
                            mode_choices,
                            palette,
                            window,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(settings_sub_label(
                            &locale.text(Message::FilterStrength),
                            palette,
                        ))
                        .child(frame_option_field(
                            "video-denoise-control-select",
                            locale.text(Message::FilterDenoiseControl),
                            strength_choices,
                            palette,
                            window,
                            cx,
                        )),
                ),
        )
}

fn denoise_mode_options(
    locale: Locale,
    mode: DenoiseMode,
    is_image_source: bool,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
) -> Vec<FrameOption> {
    let mut choices = Vec::new();
    for (candidate, label, option_available) in [
        (DenoiseMode::Standard, "Standard", available_filters.hqdn3d),
        (
            DenoiseMode::Temporal,
            "Temporal",
            available_filters.atadenoise,
        ),
        (
            DenoiseMode::HighQuality,
            "High Quality",
            available_filters.nlmeans,
        ),
    ] {
        if candidate == DenoiseMode::Temporal && is_image_source {
            continue;
        }
        let option_enabled = !settings_disabled && option_available;
        choices.push(FrameOption::new(
            format!("settings-video-denoise-mode-{}", denoise_mode_id(candidate)),
            localize_filter_text(locale, label),
            mode == candidate,
            option_enabled,
            move |root, _window, cx| {
                if !option_enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_video_denoise_mode(config, candidate))
                {
                    cx.notify();
                }
            },
        ));
    }
    choices
}

fn denoise_strength_options(
    locale: Locale,
    strength: FilterStrength,
    disabled: bool,
) -> Vec<FrameOption> {
    [
        (FilterStrength::Low, "Low"),
        (FilterStrength::Medium, "Medium"),
        (FilterStrength::High, "High"),
    ]
    .into_iter()
    .map(|(candidate, label)| {
        FrameOption::new(
            format!("settings-video-denoise-{}", filter_strength_id(candidate)),
            localize_filter_text(locale, label),
            strength == candidate,
            !disabled,
            move |root, _window, cx| {
                if disabled {
                    return;
                }
                if root
                    .update_selected_config(|config| apply_video_denoise(config, true, candidate))
                {
                    cx.notify();
                }
            },
        )
    })
    .collect()
}

pub(super) fn settings_video_detelecine_control(
    locale: Locale,
    checked: bool,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let available = available_filters.fieldmatch && available_filters.decimate;
    let disabled = settings_disabled || (!available && !checked);
    let hint = if available {
        String::new()
    } else {
        locale.text(Message::FilterDetelecineRequired)
    };
    frame_checkbox_row(
        "settings-video-detelecine-toggle",
        locale.text(Message::FilterDetelecine),
        hint,
        checked,
        disabled,
        palette,
        window,
        cx,
        move |root, _event, _window, cx| {
            if disabled {
                return;
            }
            if root.update_selected_config(|config| apply_video_detelecine(config, !checked)) {
                cx.notify();
            }
        },
    )
}

pub(super) fn settings_video_lens_correction_control(
    locale: Locale,
    lens_correction: LensCorrectionConfig,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let available = available_filters.lenscorrection;
    let toggle_disabled = settings_disabled || (!available && !lens_correction.enabled);
    let slider_disabled = settings_disabled || !available || !lens_correction.enabled;

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-video-lens-correction-toggle",
            locale.text(Message::FilterLensCorrection),
            if available {
                String::new()
            } else {
                locale.text(Message::FilterLensUnavailable)
            },
            lens_correction.enabled,
            toggle_disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if toggle_disabled {
                    return;
                }
                if root.update_selected_config(|config| {
                    apply_video_lens_correction(
                        config,
                        !lens_correction.enabled,
                        lens_correction.k1,
                        lens_correction.k2,
                    )
                }) {
                    cx.notify();
                }
            },
        ))
        .child(
            settings_filter_subcontrols()
                .child(settings_video_lens_axis_row(
                    locale,
                    VideoFilterRangeTarget::LensK1,
                    "k1",
                    lens_correction.k1,
                    lens_correction.enabled,
                    toggle_disabled,
                    slider_disabled,
                    palette,
                    window,
                    cx,
                ))
                .child(settings_video_lens_axis_row(
                    locale,
                    VideoFilterRangeTarget::LensK2,
                    "k2",
                    lens_correction.k2,
                    lens_correction.enabled,
                    toggle_disabled,
                    slider_disabled,
                    palette,
                    window,
                    cx,
                )),
        )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Lens distortion slider row shares slider rendering and reset logic across k1 and k2."
)]
fn settings_video_lens_axis_row(
    locale: Locale,
    target: VideoFilterRangeTarget,
    axis_label: &'static str,
    value: i32,
    enabled: bool,
    reset_disabled: bool,
    slider_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let slider = settings_video_filter_range_slider(
        locale,
        value,
        -100,
        100,
        slider_disabled,
        target,
        palette,
        window,
        cx,
    );
    let reset = settings_video_filter_reset(
        locale,
        target,
        0,
        enabled,
        reset_disabled,
        palette,
        window,
        cx,
    );
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(settings_sub_label(axis_label, palette))
        .child(settings_filter_slider_row(
            slider,
            format_lens_coefficient(value),
            reset,
            palette,
        ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "The control receives explicit localization, state, constraints and rendering context."
)]
pub(super) fn settings_video_delogo_control(
    locale: Locale,
    delogo: DelogoConfig,
    preview: SettingsDelogoPreviewState<'_>,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let available = available_filters.delogo;
    let toggle_disabled = settings_disabled || (!available && !delogo.enabled);

    let edit_button = frame_text_button_inner(
        "settings-video-delogo-edit",
        if preview.editing_in_preview {
            locale.text(Message::FilterEditingPreview)
        } else {
            locale.text(Message::FilterEditPreview)
        },
        if preview.editing_in_preview {
            ButtonVariant::Primary
        } else if palette.is_light() {
            ButtonVariant::Accent
        } else {
            ButtonVariant::Outline
        },
        preview.editing_in_preview,
        preview.preview_edit_enabled,
        preview.edit_focus,
        palette,
        window,
        cx,
    )
    .w_full()
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        cx.stop_propagation();
        if preview.preview_edit_enabled && root.toggle_selected_delogo_mode() {
            cx.notify();
        }
    }));

    let active = preview
        .draft
        .filter(|_| preview.editing_in_preview)
        .unwrap_or(delogo);
    let subcontrols = settings_filter_subcontrols().child(
        div()
            .id("settings-video-delogo-region")
            .debug_selector(|| "settings-video-delogo-region".into())
            .font_features(assets::frame_tabular_number_font_features())
            .child(settings_value_row(
                &locale.text(Message::FilterRegion),
                format!(
                    "{}×{} ({}, {})",
                    active.width, active.height, active.x, active.y
                ),
                palette,
            )),
    );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-video-delogo-toggle",
            locale.text(Message::FilterRemoveLogo),
            if available {
                String::new()
            } else {
                locale.text(Message::FilterDelogoUnavailable)
            },
            delogo.enabled,
            toggle_disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if toggle_disabled {
                    return;
                }
                if root.update_selected_config_with_metadata(|config, metadata| {
                    apply_video_delogo(
                        config,
                        DelogoConfig {
                            enabled: !delogo.enabled,
                            ..delogo
                        },
                        metadata,
                    )
                }) {
                    cx.notify();
                }
            },
        ))
        .child(subcontrols.child(edit_button))
}

pub(super) fn settings_video_grayscale_control(
    locale: Locale,
    checked: bool,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_checkbox_row(
        "settings-video-grayscale-toggle",
        locale.text(Message::FilterGrayscale),
        "",
        checked,
        disabled,
        palette,
        window,
        cx,
        move |root, _event, _window, cx| {
            if disabled {
                return;
            }
            if root.update_selected_config(|config| apply_video_grayscale(config, !checked)) {
                cx.notify();
            }
        },
    )
}

pub(super) fn settings_video_deinterlace_control(
    locale: Locale,
    mode: DeinterlaceMode,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = Vec::new();
    for (candidate, label) in [
        (DeinterlaceMode::Off, "Off"),
        (DeinterlaceMode::Auto, "Auto"),
        (DeinterlaceMode::On, "On"),
    ] {
        grid.push(FrameOption::new(
            format!("settings-video-deinterlace-{}", deinterlace_id(candidate)),
            localize_filter_text(locale, label),
            mode == candidate,
            !disabled,
            move |root, _window, cx| {
                if disabled {
                    return;
                }
                if root.update_selected_config(|config| apply_video_deinterlace(config, candidate))
                {
                    cx.notify();
                }
            },
        ));
    }
    let selector = frame_option_field(
        "video-deinterlace-control-select",
        locale.text(Message::FilterDeinterlaceControl),
        grid,
        palette,
        window,
        cx,
    );
    crate::app::inspector::panel::settings_field(&locale.text(Message::FilterDeinterlace), palette)
        .child(selector)
        .child(settings_hint_text(
            &locale.text(Message::FilterMutuallyExclusive),
            palette,
        ))
}

pub(super) fn settings_video_filters_reset_all(
    locale: Locale,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_text_button(
        "settings-video-filters-reset-all",
        locale.text(Message::FilterResetAll),
        if palette.is_light() {
            ButtonVariant::Accent
        } else {
            ButtonVariant::Secondary
        },
        false,
        !disabled,
        palette,
        window,
        cx,
    )
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        if disabled {
            return;
        }
        if root.update_selected_config(reset_video_filters) {
            cx.notify();
        }
    }))
}

// Domain option labels remain stable; localize only their displayed/accessibility copy.
pub(super) fn localize_filter_text(locale: Locale, text: &str) -> String {
    locale.text(match text {
        "Brightness" => Message::FilterBrightness,
        "Contrast" => Message::FilterContrast,
        "Saturation" => Message::FilterSaturation,
        "Gamma" => Message::FilterGamma,
        "Hue" => Message::FilterHue,
        "Temperature" => Message::FilterTemperature,
        "Sharpen" => Message::FilterSharpen,
        "Gaussian Blur" => Message::FilterGaussianBlur,
        "Gaussian blur" => Message::FilterGaussianBlurA11y,
        "Deband" => Message::FilterDeband,
        "Deblock" => Message::FilterDeblock,
        "Vignette" => Message::FilterVignette,
        "Speed" => Message::FilterSpeed,
        "Fade in" => Message::FilterFadeIn,
        "Fade out" => Message::FilterFadeOut,
        "Lens distortion k1" => Message::FilterLensK1,
        "Lens distortion k2" => Message::FilterLensK2,
        "Nearest" => Message::FilterLutNearest,
        "Trilinear" => Message::FilterLutTrilinear,
        "Tetrahedral" => Message::FilterLutTetrahedral,
        "Pyramid" => Message::FilterLutPyramid,
        "Prism" => Message::FilterLutPrism,
        "Standard" => Message::FilterStandard,
        "Adaptive" => Message::FilterAdaptive,
        "Temporal" => Message::FilterTemporal,
        "High Quality" => Message::FilterHighQuality,
        "Low" => Message::FilterLow,
        "Medium" => Message::FilterMedium,
        "High" => Message::FilterHigh,
        "Off" => Message::FilterOff,
        "On" => Message::FilterOn,
        "Auto" => Message::VideoAuto,
        other => return other.to_owned(),
    })
}
