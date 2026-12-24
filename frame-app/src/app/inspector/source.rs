use crate::app::inspector::panel::settings_section;
use crate::app::inspector::shared::settings_value_row;
use crate::app::primitives::color;
use crate::i18n::{Locale, Message};
use crate::settings::{SourceInfoSection, SourceMetadata, source_info_sections};
use crate::source_metadata::MetadataStatus;
use crate::theme;
use gpui::prelude::{ParentElement, Styled};
use gpui::{InteractiveElement, IntoElement, StatefulInteractiveElement, div};

pub(in crate::app) fn settings_source_tab(
    locale: Locale,
    metadata: Option<&SourceMetadata>,
    status: MetadataStatus,
    error: Option<&str>,
    palette: &'static theme::ThemePalette,
) -> gpui::AnyElement {
    match status {
        MetadataStatus::Loading => {
            return div()
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .text_color(color(palette.text_muted))
                .child(theme::ui_text(&locale.text(Message::SourceAnalyzing)))
                .into_any_element();
        }
        MetadataStatus::Error => {
            let mut error_view = div()
                .id("settings-source-metadata-error")
                .role(gpui::Role::Alert)
                .aria_label(locale.text(Message::SourceFailed))
                .flex()
                .flex_col()
                .gap_1()
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .text_color(color(palette.danger))
                .child(theme::ui_text(&locale.text(Message::SourceFailed)));
            if let Some(error) = error {
                error_view = error_view.child(
                    div()
                        .text_color(color(palette.text_muted))
                        .child(error.to_string()),
                );
            }
            return error_view.into_any_element();
        }
        MetadataStatus::Idle | MetadataStatus::Ready => {}
    }

    let Some(metadata) = metadata else {
        return div()
            .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
            .text_color(color(palette.text_muted))
            .child(theme::ui_text(&locale.text(Message::SourceUnavailable)))
            .into_any_element();
    };

    let sections = source_info_sections(metadata);
    if sections.is_empty() {
        return div()
            .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
            .text_color(color(palette.text_muted))
            .child(theme::ui_text(&locale.text(Message::SourceUnavailable)))
            .into_any_element();
    }

    let mut content = div().flex().flex_col().gap_6();
    for section in sections {
        content = match section {
            SourceInfoSection::Rows { title, rows } => content.child(
                settings_section(&source_label(locale, title), palette)
                    .child(settings_source_rows(locale, rows, palette)),
            ),
            SourceInfoSection::Tracks { title, tracks } => content.child(
                settings_section(&source_label(locale, title), palette)
                    .child(settings_source_tracks(locale, tracks, palette)),
            ),
        };
    }
    content.into_any_element()
}

pub(in crate::app) fn settings_source_rows(
    locale: Locale,
    rows: Vec<crate::settings::SourceInfoRow>,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    let mut grid = div().flex().flex_col().gap_2();
    for row in rows {
        grid = grid.child(settings_value_row(
            &source_label(locale, row.label),
            row.value,
            palette,
        ));
    }
    grid
}

pub(in crate::app) fn settings_source_tracks(
    locale: Locale,
    tracks: Vec<crate::settings::SourceTrackSection>,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    let mut list = crate::app::components::frame_field_group();
    for (index, track) in tracks.into_iter().enumerate() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(settings_track_header(
                    locale.text(Message::SourceTrackNumber {
                        index: (index + 1).to_string(),
                    }),
                    palette,
                ))
                .child(settings_source_rows(locale, track.rows, palette)),
        );
    }
    list
}

pub(in crate::app) fn settings_track_header(
    label: String,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .font_weight(theme::TEXT_WEIGHT_MEDIUM)
        .text_color(color(palette.text_muted))
        .child(theme::ui_text_owned(label))
}

fn source_label(locale: Locale, label: &str) -> String {
    locale.text(match label {
        "File information" => Message::SourceFileInformation,
        "Video stream" => Message::SourceVideoStream,
        "Audio stream" => Message::SourceAudioStream,
        "Transport stream" => Message::SourceTransportStream,
        "Packet size" => Message::SourcePacketSize,
        "Program ID" => Message::SourceProgramId,
        "Image codec" => Message::SourceImageCodec,
        "Dimensions" => Message::SourceDimensions,
        "Pixel format" => Message::VideoPixelFormat,
        "Profile" => Message::SourceProfile,
        "Color space" => Message::SourceColorSpace,
        "Color range" => Message::SourceColorRange,
        "Color primaries" => Message::SourceColorPrimaries,
        "Duration" => Message::SourceDuration,
        "Container bitrate" => Message::SourceContainerBitrate,
        "Video codec" => Message::SourceVideoCodec,
        "Frame rate" => Message::SourceFrameRate,
        "Video bitrate" => Message::SourceVideoBitrate,
        "Codec" => Message::AudioCodecLabel,
        "Channels" => Message::AudioChannels,
        "Sample rate" => Message::AudioSampleRate,
        "Bitrate" => Message::SourceBitrate,
        "Language" => Message::AudioTrackLanguage,
        "Service name" => Message::MetadataServiceName,
        "Service provider" => Message::MetadataServiceProvider,
        _ => return label.to_owned(),
    })
}
