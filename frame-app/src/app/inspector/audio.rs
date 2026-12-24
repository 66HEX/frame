use crate::i18n::{Locale, Message};
mod sample_rate;
mod tracks;
pub(in crate::app) use tracks::TrackEditor;

use crate::app::components::{
    FrameOption, frame_boolean_field, frame_option_field, frame_select_field,
};
use crate::app::components::{
    frame_slider, frame_slider_fraction_from_bounds, frame_slider_handle,
};
use crate::app::input::{FrameTextInputKind, FrameTextInputSpec, frame_text_input_with_label};
use crate::app::inspector::panel::settings_field;
use crate::app::inspector::shared::{
    is_lossless_audio_codec, parse_audio_value, range_fraction, range_value_for_key,
    range_value_from_fraction, settings_field_label, settings_hint_text, settings_value_badge,
};
use crate::app::primitives::color;
use crate::app::root::FrameRoot;
use crate::settings::{
    ConversionConfig, SourceMetadata, apply_audio_bitrate_mode, apply_audio_channels,
    apply_audio_codec, apply_audio_quality, apply_opus_vbr, audio_channel_options,
    audio_codec_options, audio_codec_supports_vbr, audio_quality_range, audio_settings_hint,
    audio_track_options, mp2_original_channels_are_unsupported, toggle_audio_track_selection,
};
use crate::theme;
use frame_core::capabilities::AvailableEncoders;
use gpui::prelude::*;
use gpui::{Context, DragMoveEvent, FocusHandle, IntoElement, Render, Window, div};

#[expect(
    clippy::too_many_arguments,
    reason = "The audio tab explicitly receives conversion state, capabilities, focus, palette, and render context."
)]
pub(in crate::app) fn settings_audio_tab(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    available_encoders: &AvailableEncoders,
    audio_bitrate_focus: Option<&FocusHandle>,
    editor: TrackEditor<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut encoding = settings_audio_encoding_controls(
        locale,
        config,
        settings_disabled,
        audio_bitrate_focus,
        palette,
        window,
        cx,
    );
    if config.processing_mode.copies_audio() {
        encoding = encoding.child(settings_hint_text(
            &locale.text(Message::AudioStreamCopyHint),
            palette,
        ));
    } else if mp2_original_channels_are_unsupported(config, metadata) {
        encoding = encoding.child(settings_hint_text(
            &locale.text(Message::AudioMp2Hint),
            palette,
        ));
    }
    if let Some(reason) = audio_settings_hint(config, metadata) {
        encoding = encoding.child(settings_hint_text(
            &localize_audio_diagnostic(locale, &reason),
            palette,
        ));
    }
    let content = crate::app::components::frame_field_group()
        .child(
            settings_field(&locale.text(Message::AudioCodecLabel), palette).child(
                settings_audio_codec_list(
                    locale,
                    config,
                    available_encoders,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                ),
            ),
        )
        .child(
            settings_field(&locale.text(Message::AudioChannels), palette).child(
                settings_audio_channels_grid(
                    locale,
                    config,
                    metadata,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                ),
            ),
        )
        .child(encoding);

    let track_options = audio_track_options(config, metadata, settings_disabled);
    if track_options.is_empty() {
        return content.child(
            settings_field(&locale.text(Message::AudioSourceTracks), palette).child(
                settings_hint_text(&locale.text(Message::AudioNoTracks), palette),
            ),
        );
    }

    let mut list = crate::app::components::frame_list_group();
    for option in track_options {
        list = list.child(settings_audio_track_button(
            locale,
            &option,
            metadata.and_then(|m| m.audio_track(option.index)),
            palette,
            window,
            cx,
        ));
    }

    let tracks = settings_field(&locale.text(Message::AudioSourceTracks), palette).child(list);
    content.child(tracks::track_editor(
        locale,
        tracks,
        editor,
        config,
        metadata,
        !settings_disabled,
        palette,
        window,
        cx,
    ))
}

pub(in crate::app) fn settings_audio_channels_grid(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = Vec::new();
    for option in audio_channel_options(config, metadata, settings_disabled) {
        let channels = option.id;
        let is_enabled = !option.is_disabled;
        grid.push(FrameOption::new(
            format!("audio-channels-{channels}"),
            localize_audio_option(locale, option.label),
            option.is_selected,
            is_enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !is_enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_audio_channels(config, channels)) {
                    cx.notify();
                }
            },
        ));
    }
    frame_option_field(
        "audio-channels-select",
        locale.text(Message::AudioChannels),
        grid,
        palette,
        window,
        cx,
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SettingsAudioRangeTarget {
    Quality,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SettingsAudioRangeDrag {
    target: SettingsAudioRangeTarget,
    min: u32,
    max: u32,
}

struct SettingsAudioRangeDragPreview;

impl Render for SettingsAudioRangeDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(theme::ui_rem(0.0)).h(theme::ui_rem(0.0))
    }
}

struct SettingsAudioRangeSpec {
    label: &'static str,
    value_label: String,
    value: u32,
    min: u32,
    max: u32,
    lower_label: &'static str,
    upper_label: &'static str,
    target: SettingsAudioRangeTarget,
}

fn settings_audio_encoding_controls(
    locale: Locale,
    config: &ConversionConfig,
    settings_disabled: bool,
    audio_bitrate_focus: Option<&FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let controls_disabled = settings_disabled || config.processing_mode.copies_audio();
    let is_lossless = is_lossless_audio_codec(&config.audio_codec);
    let show_vbr_toggle = !is_lossless && audio_codec_supports_vbr(&config.audio_codec);
    let is_vbr = show_vbr_toggle && config.audio_bitrate_mode == "vbr";

    let mut controls = div().flex().flex_col().gap_3();
    if show_vbr_toggle {
        controls = controls
            .child(settings_field_label(
                &locale.text(Message::VideoQualityControl),
                palette,
            ))
            .child(settings_audio_bitrate_mode_grid(
                locale,
                config,
                controls_disabled,
                palette,
                window,
                cx,
            ));
    }

    if is_vbr {
        if let Some(range) = audio_quality_range(&config.audio_codec) {
            let value = parse_audio_value(&config.audio_quality, range.default_value)
                .clamp(range.min, range.max);
            let lower_label = if range.lower_is_better {
                "Best"
            } else {
                "Smallest"
            };
            let upper_label = if range.lower_is_better {
                "Smallest"
            } else {
                "Best"
            };
            controls = controls.child(settings_audio_range_field(
                locale,
                SettingsAudioRangeSpec {
                    label: "Quality level",
                    value_label: format!("Q {value}"),
                    value,
                    min: range.min,
                    max: range.max,
                    lower_label,
                    upper_label,
                    target: SettingsAudioRangeTarget::Quality,
                },
                controls_disabled,
                palette,
                window,
                cx,
            ));
        }
    } else {
        controls = controls.child(settings_audio_bitrate_field(
            locale,
            config,
            controls_disabled || is_lossless,
            is_lossless,
            audio_bitrate_focus,
            palette,
            window,
            cx,
        ));
    }

    if config.audio_codec == "libopus" {
        controls = controls.child(
            settings_field(&locale.text(Message::AudioVariableBitrate), palette).child(
                frame_boolean_field(
                    "audio-opus-vbr",
                    locale.text(Message::AudioVariableBitrate),
                    config.opus_vbr,
                    !controls_disabled,
                    [
                        &locale.text(Message::AudioNo),
                        &locale.text(Message::AudioYes),
                    ],
                    |root, value, _window, cx| {
                        if root.update_selected_config(|config| apply_opus_vbr(config, value)) {
                            cx.notify();
                        }
                    },
                    palette,
                    window,
                    cx,
                ),
            ),
        );
    }

    controls
}

fn settings_audio_bitrate_mode_grid(
    locale: Locale,
    config: &ConversionConfig,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = Vec::new();
    for (mode, label) in [("bitrate", "Target Bitrate"), ("vbr", "Variable Bitrate")] {
        let selected = config.audio_bitrate_mode == mode;
        let enabled =
            !disabled && (mode == "bitrate" || audio_codec_supports_vbr(&config.audio_codec));
        grid.push(FrameOption::new(
            format!("audio-bitrate-mode-{mode}"),
            localize_audio_option(locale, label),
            selected,
            enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_audio_bitrate_mode(config, mode)) {
                    cx.notify();
                }
            },
        ));
    }
    frame_option_field(
        "audio-bitrate-mode-select",
        locale.text(Message::VideoQualityControl),
        grid,
        palette,
        window,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "This localized renderer keeps the existing control and diagnostic logic together."
)]
fn settings_audio_bitrate_field(
    locale: Locale,
    config: &ConversionConfig,
    disabled: bool,
    is_lossless: bool,
    audio_bitrate_focus: Option<&FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &Window,
    cx: &Context<FrameRoot>,
) -> gpui::Div {
    let ignored = locale.text(Message::AudioBitrateIgnored);
    crate::app::components::frame_field()
        .child(settings_field_label(
            &locale.text(Message::AudioBitrate),
            palette,
        ))
        .child(frame_text_input_with_label(
            FrameTextInputSpec {
                id: "settings-audio-bitrate-field",
                value: if is_lossless {
                    ""
                } else {
                    &config.audio_bitrate
                },
                placeholder: if is_lossless { &ignored } else { "128" },
                disabled,
                focus: audio_bitrate_focus,
                kind: FrameTextInputKind::AudioBitrate,
            },
            &locale.text(Message::AudioBitrateA11y),
            palette,
            window,
            cx,
        ))
}

fn settings_audio_range_field(
    locale: Locale,
    spec: SettingsAudioRangeSpec,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_end()
                .justify_between()
                .child(settings_field_label(
                    &localize_audio_option(locale, spec.label),
                    palette,
                ))
                .child(settings_value_badge(spec.value_label, palette)),
        )
        .child(settings_audio_range_slider(
            locale,
            spec.value,
            spec.min,
            spec.max,
            disabled,
            spec.target,
            palette,
            window,
            cx,
        ))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .text_color(color(palette.text_muted))
                .child(theme::ui_text(&localize_audio_option(
                    locale,
                    spec.lower_label,
                )))
                .child(theme::ui_text(&localize_audio_option(
                    locale,
                    spec.upper_label,
                ))),
        )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Range controls require domain limits, target, state and rendering context."
)]
fn settings_audio_range_slider(
    locale: Locale,
    value: u32,
    min: u32,
    max: u32,
    disabled: bool,
    target: SettingsAudioRangeTarget,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let fraction = range_fraction(value, min, max);
    let drag = SettingsAudioRangeDrag { target, min, max };
    let owner = cx.entity();
    let decrement_owner = owner.clone();

    frame_slider(
        match target {
            SettingsAudioRangeTarget::Quality => "settings-audio-quality-slider",
        },
        match target {
            SettingsAudioRangeTarget::Quality => locale.text(Message::AudioQualityA11y),
        },
        fraction,
        disabled,
        palette,
        window,
        cx,
    )
    .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _window, cx| {
        if disabled {
            return;
        }
        owner.update(cx, move |root, cx| {
            if let Some(value) = range_value_for_key(value, min, max, "right")
                && root.update_selected_config(|config| {
                    apply_settings_audio_range_value(config, target, value)
                })
            {
                cx.notify();
            }
        });
    })
    .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _window, cx| {
        if disabled {
            return;
        }
        decrement_owner.update(cx, move |root, cx| {
            if let Some(value) = range_value_for_key(value, min, max, "left")
                && root.update_selected_config(|config| {
                    apply_settings_audio_range_value(config, target, value)
                })
            {
                cx.notify();
            }
        });
    })
    .when(!disabled, |slider| {
        slider.on_drag(drag, |_drag, _position, _window, cx| {
            cx.new(|_| SettingsAudioRangeDragPreview)
        })
    })
    .on_drag_move(cx.listener(
        |root, event: &DragMoveEvent<SettingsAudioRangeDrag>, window, cx| {
            let drag = *event.drag(cx);
            let fraction = frame_slider_fraction_from_bounds(
                event.event.position,
                event.bounds,
                window.rem_size(),
            );
            let value = range_value_from_fraction(fraction, drag.min, drag.max);
            let changed = root.update_selected_config(|config| {
                apply_settings_audio_range_value(config, drag.target, value)
            });
            if changed {
                cx.notify();
            }
        },
    ))
    .on_key_down(
        cx.listener(move |root, event: &gpui::KeyDownEvent, _window, cx| {
            let Some(value) = range_value_for_key(value, min, max, event.keystroke.key.as_str())
            else {
                return;
            };
            if root.update_selected_config(|config| {
                apply_settings_audio_range_value(config, target, value)
            }) {
                cx.notify();
            }
            cx.stop_propagation();
        }),
    )
    .child(settings_audio_range_handle(fraction, drag, !disabled))
}

fn apply_settings_audio_range_value(
    config: &mut ConversionConfig,
    target: SettingsAudioRangeTarget,
    value: u32,
) -> bool {
    match target {
        SettingsAudioRangeTarget::Quality => apply_audio_quality(config, &value.to_string()),
    }
}

fn settings_audio_range_handle(
    fraction: f32,
    drag: SettingsAudioRangeDrag,
    enabled: bool,
) -> gpui::Stateful<gpui::Div> {
    let handle = frame_slider_handle(
        match drag.target {
            SettingsAudioRangeTarget::Quality => "settings-audio-quality-handle",
        },
        fraction,
        enabled,
    );

    if enabled {
        handle.on_drag(drag, |_drag, _position, _window, cx| {
            cx.new(|_| SettingsAudioRangeDragPreview)
        })
    } else {
        handle
    }
}

pub(in crate::app) fn settings_audio_codec_list(
    locale: Locale,
    config: &ConversionConfig,
    available_encoders: &AvailableEncoders,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let choices = audio_codec_options(config, available_encoders, settings_disabled)
        .into_iter()
        .map(|option| {
            let codec = option.codec;
            FrameOption::with_caption(
                format!("audio-codec-{codec}"),
                codec,
                localize_audio_option(locale, option.disabled_reason.unwrap_or(option.label)),
                option.is_selected,
                !option.is_disabled,
                move |root, _, cx| {
                    if root.update_selected_config(|config| apply_audio_codec(config, codec)) {
                        cx.notify();
                    }
                },
            )
        })
        .collect();
    frame_select_field(
        "audio-codec-select",
        locale.text(Message::AudioCodec),
        choices,
        palette,
        window,
        cx,
    )
}

pub(in crate::app) fn settings_audio_track_button(
    locale: Locale,
    option: &crate::settings::AudioTrackOption,
    source: Option<&crate::settings::AudioTrack>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let index = option.index;
    crate::app::inspector::shared::settings_track_choice(
        locale,
        format!("audio-track-{index}"),
        format!("{} · {}", option.index_label, option.codec),
        audio_track_description(locale, option, source),
        option.is_selected,
        !option.is_disabled,
        move |root, _, cx| {
            if root.update_selected_config(|config| toggle_audio_track_selection(config, index)) {
                cx.notify();
            }
        },
        palette,
        window,
        cx,
    )
}

fn localize_audio_option(locale: Locale, text: &str) -> String {
    locale.text(match text {
        "Best" => Message::AudioBest,
        "Quality level" => Message::AudioQualityLevel,
        "Variable Bitrate" => Message::AudioVariableChoice,
        "Original" => Message::AudioOriginalChannels,
        "Stereo" => Message::AudioStereo,
        "Mono" => Message::AudioMono,
        "ALAC (Lossless)" => Message::AudioAlacLossless,
        "FLAC (Lossless)" => Message::AudioFlacLossless,
        "Blu-ray PCM (Lossless)" => Message::AudioBlurayLossless,
        "AAC / Stereo" => Message::AudioAacStereo,
        "Smallest" => Message::VideoSmallest,
        "Target Bitrate" => Message::VideoTargetBitrateChoice,
        "Incompatible container" => Message::OutputIncompatibleContainer,
        other => return other.to_owned(),
    })
}

fn audio_track_description(
    locale: Locale,
    option: &crate::settings::AudioTrackOption,
    source: Option<&crate::settings::AudioTrack>,
) -> String {
    if let Some(reason) = option.copy_error {
        return localize_audio_diagnostic(locale, reason);
    }
    // Preserve user-supplied language and title exactly; only channel-count prose is localized.
    if locale == Locale::English || !cfg!(feature = "localization-preview") {
        return option.description();
    }
    let Some(track) = source else {
        return option.description();
    };
    let mut parts = Vec::new();
    if let Some(channels) = track.channels.as_deref().filter(|v| !v.is_empty()) {
        parts.push(channels.parse::<u32>().map_or_else(
            |_| format!("{channels} channels"),
            |count| locale.text(Message::AudioChannelsCount { count }),
        ));
    }
    for value in [track.language.as_deref(), track.label.as_deref()]
        .into_iter()
        .flatten()
        .filter(|v| !v.is_empty())
    {
        parts.push(value.to_owned());
    }
    let detail = if parts.is_empty() {
        locale.text(Message::AudioSourceTrack)
    } else {
        parts.join(" • ")
    };
    if option.bitrate.is_empty() {
        detail
    } else {
        format!("{} · {}", detail, option.bitrate)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "This localized renderer keeps the existing control and diagnostic logic together."
)]
fn localize_audio_diagnostic(locale: Locale, reason: &str) -> String {
    for (prefix, metadata) in [("Track #", false), ("Audio track #", true)] {
        if let Some((index, detail)) = reason
            .strip_prefix(prefix)
            .and_then(|s| s.split_once(": "))
            .filter(|(index, _)| index.parse::<u32>().is_ok())
        {
            let index = index.to_owned();
            let reason = localize_audio_diagnostic(locale, detail);
            return locale.text(if metadata {
                Message::AudioTrackMetadataReason { index, reason }
            } else {
                Message::AudioTrackReason { index, reason }
            });
        }
    }
    if let Some(container) = reason.strip_suffix(
        " supports one audio track. Select one source track or choose another output format.",
    ) {
        return locale.text(Message::AudioContainerOneTrack {
            container: container.to_owned(),
        });
    }
    if let Some(container) =
        reason.strip_suffix(" requires a default audio track. Set Default to Yes on one track.")
    {
        return locale.text(Message::AudioContainerDefault {
            container: container.to_owned(),
        });
    }
    if let Some(maximum) = reason
        .strip_prefix("Opus bitrate must be between 0.5 and ")
        .and_then(|s| s.strip_suffix(" kbps for this channel count."))
    {
        return locale.text(Message::AudioOpusBitrate {
            maximum: maximum.to_owned(),
        });
    }
    if let Some(container) =
        reason.strip_suffix(" audio language requires a three-letter language code, such as eng.")
    {
        return locale.text(Message::AudioLanguageCode {
            container: container.to_owned(),
        });
    }
    if let Some(value) = reason
        .strip_prefix("MOV cannot store the audio language '")
        .and_then(|s| s.strip_suffix("' in its QuickTime language table."))
    {
        return locale.text(Message::AudioMovLanguage {
            value: value.to_owned(),
        });
    }
    if let Some((codec, rest)) = reason.split_once(" in ")
        && let Some((container, rate)) = rest
            .strip_suffix(" Hz.")
            .and_then(|s| s.split_once(" cannot export audio at "))
    {
        return locale.text(Message::AudioRateIncompatible {
            codec: codec.to_owned(),
            container: container.to_owned(),
            rate: rate.to_owned(),
        });
    }
    if let Some((codec, rest)) = reason.split_once(" at ")
        && let Some((rate, rest)) = rest.split_once(" Hz exceeds the ")
        && let Some((container, count)) = rest
            .strip_suffix(" channels.")
            .and_then(|s| s.split_once(" stream header limit for "))
    {
        return locale.text(Message::AudioHeaderLimit {
            codec: codec.to_owned(),
            rate: rate.to_owned(),
            container: container.to_owned(),
            count: count.to_owned(),
        });
    }
    if let Some(rate) = reason
        .strip_prefix("MP2 at ")
        .and_then(|s| s.strip_suffix(" Hz supports at most 160 kb/s."))
    {
        return locale.text(Message::AudioMp2Rate {
            rate: rate.to_owned(),
        });
    }
    if let Some((count, rest)) = reason
        .strip_prefix("Vorbis cannot encode ")
        .and_then(|s| s.split_once(" channels at "))
        && let Some((rate, bitrate)) = rest
            .strip_suffix(" kb/s. Choose another rate or bitrate.")
            .and_then(|s| s.split_once(" Hz and "))
    {
        return locale.text(Message::AudioVorbisRate {
            count: count.to_owned(),
            rate: rate.to_owned(),
            bitrate: bitrate.to_owned(),
        });
    }
    locale.text(match reason {
        "The source channel count is unknown. Choose Mono or Stereo for Opus." => Message::AudioOpusUnknown,
        "Opus supports up to eight channels. Choose Mono or Stereo." => Message::AudioOpusMax,
        "Opus cannot preserve this channel layout. Choose Mono or Stereo, or another audio codec." => Message::AudioOpusLayout,
        "title contains a control character." => Message::AudioTitleControl,
        "Audio language contains a control character." => Message::AudioLanguageControl,
        "Select only one default audio track." => Message::AudioOneDefault,
        "This audio codec cannot be copied to the selected format." => Message::OutputAudioCodecCopy,
        "MP4 needs MP3 audio at 16 kHz or higher. Choose Re-encode or another output format." => Message::OutputMp4RateLong,
        "This audio track cannot be copied to MKV. Choose Re-encode." => Message::OutputMkvCopy,
        other => return other.to_owned(),
    })
}

#[cfg(test)]
mod localization_tests {
    use super::*;
    #[test]
    fn audio_diagnostics_preserve_numbers_and_external_values() {
        let original = "Track #2: MP2 at 24000 Hz supports at most 160 kb/s.";
        assert_eq!(
            localize_audio_diagnostic(Locale::English, original),
            original
        );
        let russian = localize_audio_diagnostic(Locale::Russian, original);
        if cfg!(feature = "localization-preview") {
            assert_eq!(
                russian,
                "Дорожка №\u{00a0}2: MP2 при 24000 Гц поддерживает битрейт не более 160 кбит/с."
            );
            for (count, expected) in [
                (1, "1 канал"),
                (2, "2 канала"),
                (5, "5 каналов"),
                (11, "11 каналов"),
            ] {
                assert_eq!(
                    Locale::Russian.text(Message::AudioChannelsCount { count }),
                    expected
                );
            }
        } else {
            assert_eq!(russian, original);
        }
        let external = "arbitrary backend diagnostic";
        assert_eq!(
            localize_audio_diagnostic(Locale::Russian, external),
            external
        );
    }
}
