use crate::app::components::frame_checkbox_row;
use crate::app::components::{
    FrameOption, frame_field, frame_option_field, frame_select_field, frame_text_button,
};
use crate::app::input::{FrameTextInputKind, FrameTextInputSpec, frame_text_input_with_label};
use crate::app::inspector::panel::settings_field;
use crate::app::inspector::shared::settings_field_label;
use crate::app::inspector::video::quality::{SettingsVideoRangeTarget, settings_video_range_field};
use crate::app::primitives::ButtonVariant;
use crate::app::root::FrameRoot;
use crate::capabilities::{HardwareCapabilities, HardwareEncoder};
use crate::i18n::{Locale, Message};
use crate::settings::{
    ConversionConfig, apply_hw_decode, apply_nvenc_spatial_aq, apply_nvenc_temporal_aq,
    apply_pixel_format, apply_video_bitrate_mode, apply_video_encoder_choice, apply_video_preset,
    apply_video_two_pass, apply_videotoolbox_allow_sw, is_hardware_video_codec,
    video_codec_options, video_pixel_format_options, video_preset_options,
};
use crate::theme;
use frame_core::capabilities::AvailableEncoders;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, FocusHandle, Window, div};

#[expect(
    clippy::too_many_arguments,
    reason = "The encoder section renders configuration, compiled/runtime availability and the shared GPUI context together."
)]
pub(super) fn settings_video_encoder_section(
    locale: Locale,
    config: &ConversionConfig,
    settings_disabled: bool,
    available_encoders: &AvailableEncoders,
    hardware_capabilities: &HardwareCapabilities,
    capabilities_loading: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut list = Vec::new();
    for option in video_codec_options(
        config,
        available_encoders,
        hardware_capabilities,
        settings_disabled,
    ) {
        let codec = option.codec;
        let fallback = option.allow_software_fallback;
        let videotoolbox =
            HardwareEncoder::from_name(codec).is_some_and(HardwareEncoder::videotoolbox);
        let enabled = !option.is_disabled;
        let reason = if capabilities_loading && HardwareEncoder::from_name(codec).is_some() {
            Some("Checking…")
        } else {
            option.disabled_reason.map(compact_encoder_reason)
        };
        let caption = if videotoolbox {
            localize_video_option(locale, reason.unwrap_or(""))
        } else {
            localize_video_option(locale, reason.unwrap_or(option.label))
        };
        list.push(FrameOption::with_caption(
            format!(
                "video-codec-{codec}{}",
                if fallback { "-software-fallback" } else { "" }
            ),
            if fallback {
                locale.text(Message::VideoEncoderFallback {
                    codec: codec.to_owned(),
                })
            } else if videotoolbox {
                locale.text(Message::VideoEncoderHardware {
                    codec: codec.to_owned(),
                })
            } else {
                codec.to_string()
            },
            caption,
            option.is_selected,
            enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !enabled {
                    return;
                }
                if root.update_selected_config(|config| {
                    apply_video_encoder_choice(config, codec, fallback)
                }) {
                    cx.notify();
                }
            },
        ));
    }
    let list = frame_select_field(
        "video-encoder-select",
        locale.text(Message::VideoEncoder),
        list,
        palette,
        window,
        cx,
    );

    let rescan_enabled = !settings_disabled && !capabilities_loading;
    let rescan = frame_text_button(
        "video-encoder-rescan",
        locale.text(if capabilities_loading {
            Message::VideoChecking
        } else {
            Message::VideoCheckAgain
        }),
        ButtonVariant::Ghost,
        false,
        rescan_enabled,
        palette,
        window,
        cx,
    )
    .w(theme::ui_rem(104.0))
    .flex_shrink_0()
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        if rescan_enabled {
            root.rescan_runtime_capabilities(cx);
        }
    }));
    frame_field()
        .min_w_0()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(settings_field_label(
                    &locale.text(Message::VideoEncoder),
                    palette,
                ))
                .child(rescan),
        )
        .child(list)
}

fn compact_encoder_reason(reason: &'static str) -> &'static str {
    match reason {
        "Encoder availability not checked" => "Not checked",
        "Encoder could not start" => "Could not start",
        "Encoder check timed out" => "Check timed out",
        "Encoder check cancelled" => "Check cancelled",
        "Encoder check could not start" => "Check could not start",
        "Encoder check did not finish" => "Check incomplete",
        "Previous encoder check is still stopping" => "Previous check stopping",
        "Encoder list could not be read" => "Encoder list unavailable",
        "Encoder is not included in this FFmpeg" => "Not included in FFmpeg",
        _ => reason,
    }
}

pub(super) fn settings_video_pixel_format_section(
    locale: Locale,
    config: &ConversionConfig,
    hardware: &HardwareCapabilities,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut list = Vec::new();
    for option in video_pixel_format_options(config) {
        let pixel_format = option.id;
        let profile_reason = HardwareEncoder::from_name(&config.video_codec)
            .filter(|encoder| encoder.probes_main10() && pixel_format == "yuv420p10le")
            .and_then(|encoder| {
                hardware.disabled_reason(
                    crate::capabilities::HardwareProbePolicy::new(encoder, false)
                        .for_pixel_format(pixel_format),
                )
            });
        let enabled = !settings_disabled && !option.is_disabled && profile_reason.is_none();
        list.push(FrameOption::with_caption(
            format!("video-pixel-format-{pixel_format}"),
            localize_video_option(locale, option.label),
            localize_video_option(
                locale,
                compact_encoder_reason(profile_reason.unwrap_or(option.caption)),
            ),
            option.is_selected,
            enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_pixel_format(config, pixel_format)) {
                    cx.notify();
                }
            },
        ));
    }
    let list = frame_option_field(
        "video-pixel-format-select",
        locale.text(Message::VideoPixelFormat),
        list,
        palette,
        window,
        cx,
    );

    settings_field(&locale.text(Message::VideoPixelFormat), palette).child(list)
}

pub(super) fn settings_video_preset_section(
    locale: Locale,
    config: &ConversionConfig,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut list = Vec::new();
    for option in video_preset_options(config, settings_disabled) {
        let preset = option.preset;
        let enabled = !option.is_disabled;
        list.push(FrameOption::with_caption(
            format!("video-preset-{preset}"),
            localize_video_option(locale, option.label),
            localize_video_option(locale, option.caption),
            option.is_selected,
            enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_video_preset(config, preset)) {
                    cx.notify();
                }
            },
        ));
    }
    let list = frame_option_field(
        "video-preset-select",
        locale.text(Message::VideoEncodingSpeed),
        list,
        palette,
        window,
        cx,
    );

    settings_field(
        &locale.text(if config.video_codec == "libsvtav1" {
            Message::VideoAv1Preset
        } else {
            Message::VideoEncodingSpeed
        }),
        palette,
    )
    .child(list)
}

#[expect(
    clippy::too_many_lines,
    reason = "The quality controls preserve the existing field order and conditional rendering."
)]
pub(super) fn settings_video_quality_section(
    locale: Locale,
    config: &ConversionConfig,
    settings_disabled: bool,
    video_bitrate_focus: Option<&FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut section = settings_field(&locale.text(Message::VideoQualityControl), palette);
    if !frame_core::codec::requires_video_bitrate(&config.video_codec) {
        section = section.child(settings_video_bitrate_mode_grid(
            locale,
            config,
            settings_disabled,
            palette,
            window,
            cx,
        ));
    }

    if config.video_bitrate_mode == "crf"
        && !frame_core::codec::requires_video_bitrate(&config.video_codec)
    {
        let is_hardware = is_hardware_video_codec(&config.video_codec);
        section = section.child(settings_video_range_field(
            locale,
            &locale.text(if is_hardware {
                Message::VideoEncodingQuality
            } else {
                Message::VideoQualityFactor
            }),
            if is_hardware {
                format!("Q {}", config.quality)
            } else {
                format!("CRF {}", config.crf)
            },
            if is_hardware {
                config.quality
            } else {
                u32::from(config.crf)
            },
            u32::from(is_hardware),
            if is_hardware { 100 } else { 51 },
            &locale.text(if is_hardware {
                Message::VideoLowQuality
            } else {
                Message::VideoBestQuality
            }),
            &locale.text(if is_hardware {
                Message::VideoBestQuality
            } else {
                Message::VideoSmallest
            }),
            if is_hardware {
                SettingsVideoRangeTarget::Quality
            } else {
                SettingsVideoRangeTarget::Crf
            },
            settings_disabled,
            palette,
            window,
            cx,
        ));
    } else {
        section = section.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt(theme::ui_rem(4.0))
                .child(settings_field_label(
                    &locale.text(Message::VideoTargetBitrate),
                    palette,
                ))
                .child(frame_text_input_with_label(
                    FrameTextInputSpec {
                        id: "settings-video-bitrate-field",
                        value: &config.video_bitrate,
                        placeholder: "5000",
                        disabled: settings_disabled,
                        focus: video_bitrate_focus,
                        kind: FrameTextInputKind::VideoBitrate,
                    },
                    &locale.text(Message::VideoBitrateA11y),
                    palette,
                    window,
                    cx,
                )),
        );
    }

    if config.video_two_pass_available() {
        section = section.child(settings_video_checkbox_row(
            "video-two-pass",
            &locale.text(Message::VideoTwoPass),
            &locale.text(Message::VideoTwoPassHint),
            config.video_two_pass,
            settings_disabled,
            palette,
            window,
            cx,
            move |root, _, _, cx| {
                if !settings_disabled
                    && root.update_selected_config(|config| {
                        apply_video_two_pass(config, !config.video_two_pass)
                    })
                {
                    cx.notify();
                }
            },
        ));
    }
    section
}

pub(super) fn settings_video_bitrate_mode_grid(
    locale: Locale,
    config: &ConversionConfig,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = Vec::new();
    for (mode, label) in [
        ("crf", Message::VideoConstantQuality),
        ("bitrate", Message::VideoTargetBitrateChoice),
    ] {
        grid.push(FrameOption::new(
            format!("video-bitrate-mode-{mode}"),
            locale.text(label),
            config.video_bitrate_mode == mode,
            !disabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if disabled {
                    return;
                }
                if root.update_selected_config(|config| apply_video_bitrate_mode(config, mode)) {
                    cx.notify();
                }
            },
        ));
    }
    frame_option_field(
        "video-bitrate-mode-select",
        locale.text(Message::VideoQualityControl),
        grid,
        palette,
        window,
        cx,
    )
}

pub(super) fn settings_video_nvenc_section(
    locale: Locale,
    config: &ConversionConfig,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    settings_field(&locale.text(Message::VideoNvencOptions), palette)
        .child(settings_video_checkbox_row(
            "video-nvenc-spatial-aq",
            &locale.text(Message::VideoSpatialAq),
            &locale.text(Message::VideoSpatialHint),
            config.nvenc_spatial_aq,
            disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if disabled {
                    return;
                }
                if root.update_selected_config(|config| {
                    apply_nvenc_spatial_aq(config, !config.nvenc_spatial_aq)
                }) {
                    cx.notify();
                }
            },
        ))
        .child(settings_video_checkbox_row(
            "video-nvenc-temporal-aq",
            &locale.text(Message::VideoTemporalAq),
            &locale.text(Message::VideoTemporalHint),
            config.nvenc_temporal_aq,
            disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if disabled {
                    return;
                }
                if root.update_selected_config(|config| {
                    apply_nvenc_temporal_aq(config, !config.nvenc_temporal_aq)
                }) {
                    cx.notify();
                }
            },
        ))
}

pub(super) fn settings_video_videotoolbox_section(
    locale: Locale,
    config: &ConversionConfig,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    settings_field(&locale.text(Message::VideoToolboxOptions), palette).child(
        settings_video_checkbox_row(
            "video-videotoolbox-allow-sw",
            &locale.text(Message::VideoSoftwareFallback),
            &locale.text(Message::VideoSoftwareFallbackHint),
            config.videotoolbox_allow_sw,
            disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if disabled {
                    return;
                }
                if root.update_selected_config(|config| {
                    apply_videotoolbox_allow_sw(config, !config.videotoolbox_allow_sw)
                }) {
                    cx.notify();
                }
            },
        ),
    )
}

pub(super) fn settings_video_hw_section(
    locale: Locale,
    config: &ConversionConfig,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    settings_field(&locale.text(Message::VideoHardwareAcceleration), palette).child(
        settings_video_checkbox_row(
            "video-hw-decode",
            &locale.text(Message::VideoHardwareDecode),
            &locale.text(Message::VideoHardwareDecodeHint),
            config.hw_decode,
            disabled,
            palette,
            window,
            cx,
            move |root, _event, _window, cx| {
                if disabled {
                    return;
                }
                if root.update_selected_config(|config| apply_hw_decode(config, !config.hw_decode))
                {
                    cx.notify();
                }
            },
        ),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Video checkbox rows keep semantics, state, palette, root context, and action explicit."
)]
pub(super) fn settings_video_checkbox_row(
    id: &'static str,
    label: &str,
    hint: &str,
    checked: bool,
    disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
    action: impl Fn(&mut FrameRoot, &ClickEvent, &mut Window, &mut Context<FrameRoot>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    frame_checkbox_row(
        id, label, hint, checked, disabled, palette, window, cx, action,
    )
}

pub(super) fn resolution_label(locale: Locale, resolution: &str) -> String {
    match resolution {
        "custom" => return locale.text(Message::VideoCustom),
        "1080p" => "1080p",
        "720p" => "720p",
        "480p" => "480p",
        _ => return locale.text(Message::VideoOriginal),
    }
    .to_owned()
}

pub(super) fn scaling_algorithm_label(locale: Locale, algorithm: &str) -> String {
    match algorithm {
        "lanczos" => "Lanczos",
        "bilinear" => return locale.text(Message::VideoBilinear),
        "nearest" => return locale.text(Message::VideoNearest),
        _ => return locale.text(Message::VideoBicubic),
    }
    .to_owned()
}

pub(super) fn fps_label(locale: Locale, fps: &str) -> String {
    if fps == "original" {
        locale.text(Message::VideoSameSource)
    } else {
        format!("{fps} fps")
    }
}

pub(super) fn gif_dither_label(locale: Locale, dither: &str) -> String {
    match dither {
        "floyd_steinberg" => "Floyd-Steinberg",
        "bayer" => "Bayer",
        "none" => return locale.text(Message::VideoDitherNone),
        _ => "Sierra2_4a",
    }
    .to_owned()
}

// The domain model retains its original labels and technical identifiers.
pub(in crate::app::inspector) fn localize_video_option(locale: Locale, text: &str) -> String {
    if let Some(index) = text
        .strip_prefix("Preset ")
        .filter(|s| s.parse::<u32>().is_ok())
    {
        return locale.text(Message::VideoPresetIndex {
            index: index.to_owned(),
        });
    }
    if let Some(index) = text
        .strip_prefix("Speed ")
        .filter(|s| s.parse::<u32>().is_ok())
    {
        return locale.text(Message::VideoSpeedIndex {
            index: index.to_owned(),
        });
    }
    locale.text(match text {
        "Checking…" => Message::VideoChecking,
        "Check again" => Message::VideoCheckAgain,
        "Not checked" => Message::VideoNotChecked,
        "Could not start" => Message::VideoCouldNotStart,
        "Check timed out" => Message::VideoCheckTimedOut,
        "Check cancelled" => Message::VideoCheckCancelled,
        "Check could not start" => Message::VideoCheckStartFailed,
        "Check incomplete" => Message::VideoCheckIncomplete,
        "Previous check stopping" => Message::VideoPreviousStopping,
        "Encoder list unavailable" => Message::VideoEncoderListUnavailable,
        "Not included in FFmpeg" => Message::VideoNotIncluded,
        "Auto" => Message::VideoAuto,
        "Encoder default" => Message::VideoEncoderDefault,
        "Incompatible codec" => Message::VideoIncompatibleCodec,
        "Slowest encode, highest compression" => Message::VideoSlowest,
        "Fastest encode, lowest compression" => Message::VideoFastest,
        "Default encoding speed" => Message::VideoDefaultSpeed,
        "Lower numbers favor compression; higher numbers favor speed" => Message::VideoSpeedRange,
        "Balanced encoding speed" => Message::VideoBalancedSpeed,
        "Incompatible preset" => Message::VideoIncompatiblePreset,
        "Ultrafast" => Message::VideoUltrafast,
        "Superfast" => Message::VideoSuperfast,
        "Very Fast" => Message::VideoVeryFast,
        "Faster" => Message::VideoFaster,
        "Fast" => Message::VideoFast,
        "Medium" => Message::VideoMedium,
        "Slow" => Message::VideoSlow,
        "Slower" => Message::VideoSlower,
        "Very Slow" => Message::VideoVerySlow,
        "Fastest encode, largest file" => Message::VideoFastestLargest,
        "Very fast encode" => Message::VideoVeryFastHint,
        "Fast encode" => Message::VideoFastHint,
        "Faster than default" => Message::VideoFasterHint,
        "Fast with reasonable compression" => Message::VideoFastCompression,
        "Smaller file, slower encode" => Message::VideoSlowSmaller,
        "High compression" => Message::VideoHighCompression,
        "Smallest file, slowest encode" => Message::VideoSmallestSlowest,
        "Balanced default" => Message::VideoBalancedDefault,
        "YUV 4:2:0 (8-bit)" => Message::VideoYuv420Eight,
        "YUV 4:2:2 (8-bit)" => Message::VideoYuv422Eight,
        "YUV 4:4:4 (8-bit)" => Message::VideoYuv444Eight,
        "YUV 4:2:0 (10-bit)" => Message::VideoYuv420Ten,
        "YUV 4:2:2 (10-bit)" => Message::VideoYuv422Ten,
        "YUV 4:4:4 (10-bit)" => Message::VideoYuv444Ten,
        "Incompatible container" => Message::OutputIncompatibleContainer,
        other => return other.to_owned(),
    })
}
