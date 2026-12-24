use crate::app::components::{FrameOption, frame_option_field, frame_select_field};
use crate::app::input::{FrameTextInputKind, FrameTextInputSpec, frame_text_input_with_label};
use crate::app::inspector::panel::settings_field;
use crate::app::inspector::shared::settings_hint_text;
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{
    ConversionConfig, ProcessingStream, SourceMetadata, apply_output_container,
    apply_processing_mode, container_supports_audio, normalize_output_config,
    output_container_options, output_processing_mode_options, processing_stream_available,
};
use crate::theme;
use gpui::prelude::{FluentBuilder, ParentElement};
use gpui::{Context, FocusHandle, Window};

#[expect(
    clippy::too_many_arguments,
    reason = "The output tab explicitly receives conversion state, editable input, focus, palette, and render context."
)]
pub(in crate::app) fn settings_output_tab(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    jxl_available: bool,
    output_name: &str,
    output_name_focus: Option<&FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let dimensions = metadata.and_then(|source| {
        frame_core::dimensions::output_dimensions(
            &crate::conversion_runner::core_config_from_gpui(config),
            source.width?,
            source.height?,
            source.pixel_format.as_deref(),
        )
    });
    let mut fields = crate::app::components::frame_field_group();
    for stream in [ProcessingStream::Video, ProcessingStream::Audio] {
        if processing_stream_available(config, metadata, stream) {
            fields = fields.child(settings_processing_mode_grid(
                locale,
                stream,
                config,
                metadata,
                settings_disabled,
                palette,
                window,
                cx,
            ));
        }
    }
    fields
        .child(
            crate::app::inspector::panel::settings_fields_grid()
                .child(
                    settings_field(&locale.text(Message::OutputName), palette).child(
                        settings_output_name_field(
                            locale,
                            output_name,
                            settings_disabled,
                            output_name_focus,
                            palette,
                            window,
                            cx,
                        ),
                    ),
                )
                .child(
                    settings_field(&locale.text(Message::OutputContainer), palette).child(
                        settings_container_grid(
                            locale,
                            config,
                            metadata,
                            jxl_available,
                            settings_disabled,
                            palette,
                            window,
                            cx,
                        ),
                    ),
                ),
        )
        .child(settings_hint_text(
            &locale.text(Message::OutputFolderHint),
            palette,
        ))
        .when_some(dimensions, |panel, (width, height)| {
            panel.child(crate::app::inspector::shared::settings_value_row(
                &locale.text(Message::OutputDimensions),
                format!("{width} × {height} px"),
                palette,
            ))
        })
}

#[expect(
    clippy::too_many_arguments,
    reason = "The output control receives an explicit locale, config constraints, palette, and render context."
)]
fn settings_processing_mode_grid(
    locale: Locale,
    stream: ProcessingStream,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let (id, label) = match stream {
        ProcessingStream::Video => ("video", Message::OutputVideoMode),
        ProcessingStream::Audio => ("audio", Message::OutputAudioMode),
    };
    let label = locale.text(label);
    let mut grid = Vec::new();
    for option in output_processing_mode_options(config, metadata, stream, settings_disabled) {
        let copy = option.copy;
        let action = if copy { "copy" } else { "reencode" };
        let is_enabled = !option.is_disabled;
        grid.push(FrameOption::new(
            format!("output-{id}-mode-{action}"),
            locale.text(if copy {
                Message::OutputStreamCopy
            } else {
                Message::OutputReencode
            }),
            option.is_selected,
            is_enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !is_enabled {
                    return;
                }

                let metadata = root.selected_source_metadata();
                if root.update_selected_config(|config| {
                    apply_processing_mode(
                        config,
                        metadata.as_ref(),
                        config.processing_mode.with_copy(stream, copy),
                    )
                }) {
                    root.sync_inspector_availability(metadata.as_ref());
                    cx.notify();
                }
            },
        ));
    }
    let field = settings_field(&label, palette).child(frame_option_field(
        format!("{id}-processing-mode-select"),
        label,
        grid,
        palette,
        window,
        cx,
    ));
    if stream == ProcessingStream::Video && config.processing_mode.copies_video() {
        field.child(settings_hint_text(
            &locale.text(Message::OutputKeyframes),
            palette,
        ))
    } else {
        field
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "The output control receives an explicit locale, config constraints, palette, and render context."
)]
fn settings_container_grid(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    jxl_available: bool,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = Vec::new();
    for option in output_container_options(config, metadata, jxl_available, settings_disabled) {
        let container = option.container;
        let is_enabled = !option.is_disabled;
        grid.push(FrameOption::with_caption(
            format!("output-container-{container}"),
            container.clone(),
            container_caption(option.disabled_reason, locale),
            option.is_selected,
            is_enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !is_enabled {
                    return;
                }

                let metadata = root.selected_source_metadata();
                let changed = root.update_selected_config(|config| {
                    let had_audio_container = container_supports_audio(&config.container);
                    let container_changed = apply_output_container(config, &container);
                    if !had_audio_container
                        && container_supports_audio(&config.container)
                        && config.selected_audio_tracks.is_empty()
                        && let Some(first_track) = metadata
                            .as_ref()
                            .and_then(|metadata| metadata.audio_tracks.first())
                    {
                        config.selected_audio_tracks.push(first_track.index);
                    }
                    container_changed | normalize_output_config(config, metadata.as_ref())
                });
                if changed {
                    root.sync_inspector_availability(metadata.as_ref());
                    cx.notify();
                }
            },
        ));
    }
    frame_select_field(
        "container-select",
        locale.text(Message::OutputContainer),
        grid,
        palette,
        window,
        cx,
    )
}

pub(in crate::app) fn settings_output_name_field(
    locale: Locale,
    output_name: &str,
    disabled: bool,
    output_name_focus: Option<&FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &Window,
    cx: &Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_text_input_with_label(
        FrameTextInputSpec {
            id: "settings-output-name-field",
            value: output_name,
            placeholder: "my_render_final",
            disabled,
            focus: output_name_focus,
            kind: FrameTextInputKind::OutputName,
        },
        &locale.text(Message::OutputName),
        palette,
        window,
        cx,
    )
}

fn container_caption(reason: Option<&str>, locale: Locale) -> String {
    let Some(reason) = reason else {
        return String::new();
    };
    // These are static diagnostics from the conversion rules. Unknown future diagnostics are preserved.
    locale.text(match reason {
        "JPEG XL encoding is unavailable in this media runtime" => Message::OutputJxlUnavailable,
        "Locked" => Message::OutputLocked,
        "Video container unavailable for audio sources" => Message::OutputVideoContainerUnavailable,
        "Audio container unavailable for image sources" => Message::OutputAudioContainerUnavailable,
        "Select one audio track for this format" => Message::OutputSelectOneAudio,
        "MP4 needs MP3 audio at 16 kHz or higher" => Message::OutputMp4Rate,
        "Incompatible container" => Message::OutputIncompatibleContainer,
        "This audio codec cannot be copied to the selected format." => {
            Message::OutputAudioCodecCopy
        }
        "MP4 needs MP3 audio at 16 kHz or higher. Choose Re-encode or another output format." => {
            Message::OutputMp4RateLong
        }
        "This audio track cannot be copied to MKV. Choose Re-encode." => Message::OutputMkvCopy,
        other => return other.to_owned(),
    })
}
