use crate::app::components::{
    FRAME_ICON_BUTTON_SM_SIZE, FRAME_ICON_SM_SIZE, FrameIconButtonSize, FrameIconButtonVariant,
    FrameOption, frame_checkbox_row, frame_icon_button, frame_icon_button_with_motion_key,
    frame_option_field, frame_text_button, frame_text_button_inner, frame_text_button_with_focus,
};
use crate::app::input::{FrameTextInputKind, FrameTextInputSpec, frame_text_input};
use crate::app::inspector::shared::{
    format_lens_coefficient, settings_field_label, settings_hint_text, settings_value_badge,
};
use crate::app::inspector::state::SettingsDelogoInputs;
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
        "Stabilize video",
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

pub(super) fn settings_video_filter_reset(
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
        "Reset filter",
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
            "Enable 3D LUT",
            if lut_available {
                ""
            } else {
                "This FFmpeg runtime does not provide the lut3d filter."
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
        .child(settings_video_lut3d_file_row(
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
                "Choose .cube file",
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
            .on_click(cx.listener(move |root, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if choose_enabled {
                    root.prompt_lut3d_file(window, cx);
                }
            })),
        )
        .child(settings_video_lut3d_interpolation_field(
            config,
            !settings_disabled && lut_available,
            palette,
            window,
            cx,
        ))
}

fn settings_video_lut3d_file_row(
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
    let file_label = lut3d_file_label(config);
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
                "Clear LUT file",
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
            label,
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
        .child(settings_field_label("Interpolation", palette))
        .child(frame_option_field(
            "video-lut3d-interpolation-select",
            "LUT interpolation",
            interp_choices,
            palette,
            window,
            cx,
        ))
}

pub(super) fn settings_video_sharpen_mode_control(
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
            label,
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
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(settings_field_label("Sharpen mode", palette))
        .child(frame_option_field(
            "video-sharpen-mode-select",
            "Sharpen mode",
            choices,
            palette,
            window,
            cx,
        ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Denoise controls render toggle, mode, and strength with capability gating."
)]
pub(super) fn settings_video_denoise_control(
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
    let mode_choices =
        denoise_mode_options(mode, is_image_source, available_filters, settings_disabled);
    let strength_choices = denoise_strength_options(strength, strength_disabled);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-video-denoise-toggle",
            "Denoise",
            if mode_available {
                ""
            } else {
                "This FFmpeg runtime does not provide the selected denoise filter."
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
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(settings_field_label("Mode", palette))
                .child(frame_option_field(
                    "video-denoise-mode-select",
                    "Denoise mode",
                    mode_choices,
                    palette,
                    window,
                    cx,
                )),
        )
        .child(frame_option_field(
            "video-denoise-control-select",
            "Video denoise control",
            strength_choices,
            palette,
            window,
            cx,
        ))
}

fn denoise_mode_options(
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
            label,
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

fn denoise_strength_options(strength: FilterStrength, disabled: bool) -> Vec<FrameOption> {
    [
        (FilterStrength::Low, "Low"),
        (FilterStrength::Medium, "Medium"),
        (FilterStrength::High, "High"),
    ]
    .into_iter()
    .map(|(candidate, label)| {
        FrameOption::new(
            format!("settings-video-denoise-{}", filter_strength_id(candidate)),
            label,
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
    checked: bool,
    deinterlace: DeinterlaceMode,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let available = available_filters.fieldmatch && available_filters.decimate;
    let disabled = settings_disabled || (!available && !checked);
    let hint = if !available {
        "Requires FFmpeg fieldmatch and decimate filters."
    } else if deinterlace == DeinterlaceMode::On {
        "Enabling detelecine turns off forced Deinterlace (On)."
    } else {
        ""
    };
    frame_checkbox_row(
        "settings-video-detelecine-toggle",
        "Detelecine (3:2 Pulldown)",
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
            "Lens Correction",
            if available {
                ""
            } else {
                "This FFmpeg runtime does not provide the lenscorrection filter."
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
        .child(settings_video_lens_axis_row(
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
            VideoFilterRangeTarget::LensK2,
            "k2",
            lens_correction.k2,
            lens_correction.enabled,
            toggle_disabled,
            slider_disabled,
            palette,
            window,
            cx,
        ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Lens distortion slider row shares slider rendering and reset logic across k1 and k2."
)]
fn settings_video_lens_axis_row(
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
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(settings_field_label(axis_label, palette))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(settings_value_badge(
                            format_lens_coefficient(value),
                            palette,
                        ))
                        .child(settings_video_filter_reset(
                            target,
                            0,
                            enabled,
                            reset_disabled,
                            palette,
                            window,
                            cx,
                        )),
                ),
        )
        .child(settings_video_filter_range_slider(
            value,
            -100,
            100,
            slider_disabled,
            target,
            palette,
            window,
            cx,
        ))
}

pub(super) fn settings_video_delogo_control(
    delogo: DelogoConfig,
    inputs: SettingsDelogoInputs<'_>,
    available_filters: &AvailableFilters,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let available = available_filters.delogo;
    let toggle_disabled = settings_disabled || (!available && !delogo.enabled);
    let input_disabled =
        settings_disabled || !available || !delogo.enabled || inputs.editing_in_preview;
    let grid = settings_video_delogo_grid(inputs, input_disabled, palette, window, cx);

    let edit_button = frame_text_button_inner(
        "settings-video-delogo-edit",
        if inputs.editing_in_preview {
            "Editing in Preview"
        } else {
            "Edit in Preview"
        },
        if inputs.editing_in_preview {
            ButtonVariant::Primary
        } else if palette.is_light() {
            ButtonVariant::Accent
        } else {
            ButtonVariant::Outline
        },
        inputs.editing_in_preview,
        inputs.preview_edit_enabled,
        inputs.edit_focus,
        palette,
        window,
        cx,
    )
    .w_full()
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        cx.stop_propagation();
        if inputs.preview_edit_enabled && root.toggle_selected_delogo_mode() {
            cx.notify();
        }
    }));

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-video-delogo-toggle",
            "Remove Logo",
            if available {
                ""
            } else {
                "This FFmpeg runtime does not provide the delogo filter."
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
                root.clear_delogo_input_drafts();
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
        .child(grid)
        .child(edit_button)
}

fn settings_video_delogo_grid(
    inputs: SettingsDelogoInputs<'_>,
    input_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &Window,
    cx: &Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = div().grid().grid_cols(2).gap_2();
    for (id, label, value, placeholder, focus, kind) in [
        (
            "settings-video-delogo-x-field",
            "X",
            inputs.x_value,
            "16",
            inputs.x_focus,
            FrameTextInputKind::DelogoX,
        ),
        (
            "settings-video-delogo-y-field",
            "Y",
            inputs.y_value,
            "16",
            inputs.y_focus,
            FrameTextInputKind::DelogoY,
        ),
        (
            "settings-video-delogo-width-field",
            "Width",
            inputs.width_value,
            "64",
            inputs.width_focus,
            FrameTextInputKind::DelogoWidth,
        ),
        (
            "settings-video-delogo-height-field",
            "Height",
            inputs.height_value,
            "32",
            inputs.height_focus,
            FrameTextInputKind::DelogoHeight,
        ),
    ] {
        grid = grid.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(settings_field_label(label, palette))
                .child(frame_text_input(
                    FrameTextInputSpec {
                        id,
                        value,
                        placeholder,
                        disabled: input_disabled,
                        focus,
                        kind,
                    },
                    palette,
                    window,
                    cx,
                )),
        );
    }
    grid
}

pub(super) fn settings_video_grayscale_control(
    checked: bool,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_checkbox_row(
        "settings-video-grayscale-toggle",
        "Grayscale",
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
    mode: DeinterlaceMode,
    detelecine_enabled: bool,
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
            label,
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
        "Video deinterlace control",
        grid,
        palette,
        window,
        cx,
    );
    let mut container = div().flex().flex_col().gap_1().child(selector);
    if detelecine_enabled {
        container = container.child(settings_hint_text(
            "Selecting On turns off Detelecine.",
            palette,
        ));
    }
    container
}

pub(super) fn settings_video_filters_reset_all(
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_text_button(
        "settings-video-filters-reset-all",
        "Reset video filters",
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
        root.clear_delogo_input_drafts();
        if root.update_selected_config(reset_video_filters) {
            cx.notify();
        }
    }))
}
