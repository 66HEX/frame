use crate::app::components::{
    FRAME_ICON_BUTTON_SM_SIZE, FRAME_ICON_SM_SIZE, FrameIconButtonSize, FrameIconButtonVariant,
    FrameOption, frame_checkbox_row, frame_icon_button, frame_option_field, frame_text_button,
};
use crate::app::inspector::audio_filters::range::AudioFilterRangeTarget;
use crate::app::inspector::audio_filters::spec::{
    apply_audio_filter_range, audio_target_id, filter_strength_id, loudnorm_preset_id,
};
use crate::app::inspector::shared::{settings_filter_subcontrols, settings_sub_label};
use crate::app::primitives::ButtonVariant;
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{
    ConversionConfig, FilterStrength, LoudnormPreset, apply_audio_compressor,
    apply_audio_dynamic_normalize, apply_audio_loudnorm_preset, apply_audio_normalize,
    reset_audio_filters,
};
use crate::{assets, theme};
use gpui::prelude::*;
use gpui::{ClickEvent, Context, Window, div};

pub(super) fn settings_audio_filter_reset(
    locale: Locale,
    target: AudioFilterRangeTarget,
    default_value: i32,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_icon_button(
        format!("settings-audio-filter-{}-reset", audio_target_id(target)),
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
            apply_audio_filter_range(config, target, false, default_value)
        }) {
            cx.notify();
        }
    }))
}

#[expect(
    clippy::too_many_arguments,
    reason = "This localized renderer keeps the existing control and diagnostic logic together."
)]
pub(super) fn settings_audio_normalize_control(
    locale: Locale,
    checked: bool,
    preset: LoudnormPreset,
    available: bool,
    controls_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let toggle_disabled = controls_disabled || (!available && !checked);
    let preset_disabled = controls_disabled || !available || !checked;

    let mut choices = Vec::new();
    for (candidate, label) in [
        (LoudnormPreset::Web14, "-14 Web"),
        (LoudnormPreset::Standard16, "-16 Standard"),
        (LoudnormPreset::Broadcast23, "-23 EBU R128"),
    ] {
        choices.push(FrameOption::new(
            format!("settings-audio-loudnorm-{}", loudnorm_preset_id(candidate)),
            localize_audio_filter_text(locale, label),
            preset == candidate,
            !preset_disabled,
            move |root, _window, cx| {
                if preset_disabled {
                    return;
                }
                if root
                    .update_selected_config(|config| apply_audio_loudnorm_preset(config, candidate))
                {
                    cx.notify();
                }
            },
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            "settings-audio-normalize-row",
            locale.text(Message::AudioFilterNormalize),
            if available {
                String::new()
            } else {
                locale.text(Message::AudioFilterLoudnormUnavailable)
            },
            checked,
            toggle_disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if toggle_disabled {
                    return;
                }
                if root.update_selected_config(|config| apply_audio_normalize(config, !checked)) {
                    cx.notify();
                }
            },
        ))
        .child(
            settings_filter_subcontrols().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(settings_sub_label(
                        &locale.text(Message::AudioFilterLoudnessTarget),
                        palette,
                    ))
                    .child(frame_option_field(
                        "audio-loudnorm-preset-select",
                        locale.text(Message::AudioFilterLoudnessTarget),
                        choices,
                        palette,
                        window,
                        cx,
                    )),
            ),
        )
}

#[expect(
    clippy::too_many_arguments,
    reason = "This localized renderer keeps the existing control and diagnostic logic together."
)]
pub(super) fn settings_audio_compressor_control(
    locale: Locale,
    enabled: bool,
    strength: FilterStrength,
    available: bool,
    controls_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    settings_audio_strength_control(
        locale,
        AudioStrengthControlSpec {
            toggle_id: "settings-audio-compressor-toggle",
            toggle_label: "Compressor",
            unavailable_hint: "This FFmpeg runtime does not provide the acompressor filter.",
            select_id: "audio-compressor-control-select",
            select_aria_label: "Audio compressor control",
            option_id_prefix: "settings-audio-compressor",
            option_labels: ["Gentle", "Balanced", "Strong"],
            enabled,
            strength,
            available,
            controls_disabled,
        },
        apply_audio_compressor,
        palette,
        window,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "This localized renderer keeps the existing control and diagnostic logic together."
)]
pub(super) fn settings_audio_dynamic_normalize_control(
    locale: Locale,
    enabled: bool,
    strength: FilterStrength,
    available: bool,
    controls_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    settings_audio_strength_control(
        locale,
        AudioStrengthControlSpec {
            toggle_id: "settings-audio-dynaudnorm-toggle",
            toggle_label: "Speech / Podcast Leveler",
            unavailable_hint: "This FFmpeg runtime does not provide the dynaudnorm filter.",
            select_id: "audio-dynaudnorm-control-select",
            select_aria_label: "Speech leveler strength",
            option_id_prefix: "settings-audio-dynaudnorm",
            option_labels: ["Low", "Medium", "High"],
            enabled,
            strength,
            available,
            controls_disabled,
        },
        apply_audio_dynamic_normalize,
        palette,
        window,
        cx,
    )
}

#[derive(Clone, Copy)]
struct AudioStrengthControlSpec {
    toggle_id: &'static str,
    toggle_label: &'static str,
    unavailable_hint: &'static str,
    select_id: &'static str,
    select_aria_label: &'static str,
    option_id_prefix: &'static str,
    option_labels: [&'static str; 3],
    enabled: bool,
    strength: FilterStrength,
    available: bool,
    controls_disabled: bool,
}

fn settings_audio_strength_control(
    locale: Locale,
    spec: AudioStrengthControlSpec,
    apply: fn(&mut ConversionConfig, bool, FilterStrength) -> bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let toggle_disabled = spec.controls_disabled || (!spec.available && !spec.enabled);
    let options_disabled = spec.controls_disabled || !spec.available;
    let enabled = spec.enabled;
    let strength = spec.strength;

    let mut grid = Vec::new();
    for (candidate, label) in [
        (FilterStrength::Low, spec.option_labels[0]),
        (FilterStrength::Medium, spec.option_labels[1]),
        (FilterStrength::High, spec.option_labels[2]),
    ] {
        grid.push(FrameOption::new(
            format!(
                "{}-{}",
                spec.option_id_prefix,
                filter_strength_id(candidate)
            ),
            localize_audio_filter_text(locale, label),
            strength == candidate,
            !options_disabled,
            move |root, _window, cx| {
                if options_disabled {
                    return;
                }
                if root.update_selected_config(|config| apply(config, true, candidate)) {
                    cx.notify();
                }
            },
        ));
    }
    let grid = frame_option_field(
        spec.select_id,
        localize_audio_filter_text(locale, spec.select_aria_label),
        grid,
        palette,
        window,
        cx,
    );

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(frame_checkbox_row(
            spec.toggle_id,
            localize_audio_filter_text(locale, spec.toggle_label),
            if spec.available {
                String::new()
            } else {
                localize_audio_filter_text(locale, spec.unavailable_hint)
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
                if root.update_selected_config(|config| apply(config, !enabled, strength)) {
                    cx.notify();
                }
            },
        ))
        .child(
            settings_filter_subcontrols().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(settings_sub_label(
                        &locale.text(Message::FilterStrength),
                        palette,
                    ))
                    .child(grid),
            ),
        )
}

pub(super) fn settings_audio_filters_reset_all(
    locale: Locale,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_text_button(
        "settings-audio-filters-reset-all",
        locale.text(Message::AudioFilterResetAll),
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
        if root.update_selected_config(reset_audio_filters) {
            cx.notify();
        }
    }))
}

// Localize only UI labels; preserve filter IDs, numeric values and presets.
pub(super) fn localize_audio_filter_text(locale: Locale, text: &str) -> String {
    locale.text(match text {
        "Levels and dynamics" => Message::AudioFilterLevels,
        "Tone and stereo" => Message::AudioFilterTone,
        "Cleanup" => Message::AudioFilterCleanup,
        "Stereo width needs stereo audio. Select stereo tracks or choose Stereo in Channels." => {
            Message::AudioFilterStereoHint
        }
        "Volume" => Message::AudioFilterVolume,
        "Limiter" => Message::AudioFilterLimiter,
        "Bass" => Message::AudioFilterBass,
        "Treble" => Message::AudioFilterTreble,
        "High-pass" => Message::AudioFilterHighPass,
        "Low-pass" => Message::AudioFilterLowPass,
        "Noise Reduction" => Message::AudioFilterNoiseReduction,
        "Noise reduction" => Message::AudioFilterNoiseReductionA11y,
        "De-click" => Message::AudioFilterDeclick,
        "De-esser" => Message::AudioFilterDeesser,
        "Trim silence" => Message::AudioFilterTrimSilence,
        "Stereo Width" => Message::AudioFilterStereoWidth,
        "Stereo width" => Message::AudioFilterStereoWidthA11y,
        "Normalize audio" => Message::AudioFilterNormalize,
        "This FFmpeg runtime does not provide the loudnorm filter." => {
            Message::AudioFilterLoudnormUnavailable
        }
        "Loudness target" => Message::AudioFilterLoudnessTarget,
        "-14 Web" => Message::AudioFilterWeb14,
        "-16 Standard" => Message::AudioFilterStandard16,
        "Compressor" => Message::AudioFilterCompressor,
        "This FFmpeg runtime does not provide the acompressor filter." => {
            Message::AudioFilterCompressorUnavailable
        }
        "Audio compressor control" => Message::AudioFilterCompressorControl,
        "Gentle" => Message::AudioFilterGentle,
        "Balanced" => Message::AudioFilterBalanced,
        "Strong" => Message::AudioFilterStrong,
        "Speech / Podcast Leveler" => Message::AudioFilterLeveler,
        "This FFmpeg runtime does not provide the dynaudnorm filter." => {
            Message::AudioFilterLevelerUnavailable
        }
        "Speech leveler strength" => Message::AudioFilterLevelerStrength,
        "Reset audio filters" => Message::AudioFilterResetAll,
        "Speed" => Message::FilterSpeed,
        "Fade in" => Message::FilterFadeIn,
        "Fade out" => Message::FilterFadeOut,
        "Low" => Message::FilterLow,
        "Medium" => Message::FilterMedium,
        "High" => Message::FilterHigh,
        other => return other.to_owned(),
    })
}
