use crate::app::components::{FrameOption, frame_option_field};
use crate::app::input::{FrameTextInputKind, FrameTextInputSpec, frame_text_input_with_label};
use crate::app::inspector::panel::settings_field;
use crate::app::inspector::shared::{settings_field_label, settings_hint_text};
use crate::app::inspector::state::SettingsMetadataInputFocuses;
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::settings::{
    ConversionConfig, MetadataField, MetadataMode, SourceMetadata, apply_metadata_mode,
    metadata_field_options, metadata_mode_options,
};
use crate::theme;
use gpui::prelude::ParentElement;
use gpui::{Context, FocusHandle, Window};

#[expect(
    clippy::too_many_arguments,
    reason = "The metadata editor follows the explicit render contract with locale, configuration, focus, palette and context."
)]
pub(in crate::app) fn settings_metadata_tab(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    focuses: SettingsMetadataInputFocuses<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut content = crate::app::components::frame_field_group().child(
        settings_field(&locale.text(Message::MetadataMode), palette)
            .child(settings_metadata_mode_grid(
                locale,
                config,
                settings_disabled,
                palette,
                window,
                cx,
            ))
            .child(settings_hint_text(
                &locale.text(metadata_description_message(config)),
                palette,
            )),
    );

    if config.metadata.mode != crate::settings::MetadataMode::Clean {
        content = content.child(
            settings_field(&locale.text(Message::MetadataFields), palette).child(
                settings_metadata_fields(
                    locale,
                    config,
                    metadata,
                    settings_disabled,
                    focuses,
                    palette,
                    window,
                    cx,
                ),
            ),
        );
    }

    content
}

fn settings_metadata_mode_grid(
    locale: Locale,
    config: &ConversionConfig,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let mut grid = Vec::new();
    for option in metadata_mode_options(config, settings_disabled) {
        let mode = option.mode;
        let is_enabled = !option.is_disabled;
        grid.push(FrameOption::new(
            format!("metadata-mode-{}", mode.id()),
            locale.text(match mode {
                MetadataMode::Preserve => Message::MetadataPreserve,
                MetadataMode::Clean => Message::MetadataClean,
                MetadataMode::Replace => Message::MetadataReplace,
            }),
            option.is_selected,
            is_enabled,
            move |root, _window, cx| {
                cx.stop_propagation();
                if !is_enabled {
                    return;
                }
                if root.update_selected_config(|config| apply_metadata_mode(config, mode)) {
                    cx.notify();
                }
            },
        ));
    }
    frame_option_field(
        "metadata-mode-select",
        locale.text(Message::MetadataMode),
        grid,
        palette,
        window,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "The metadata editor follows the explicit render contract with locale, configuration, focus, palette and context."
)]
fn settings_metadata_fields(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    settings_disabled: bool,
    focuses: SettingsMetadataInputFocuses<'_>,
    palette: &'static theme::ThemePalette,
    window: &Window,
    cx: &Context<FrameRoot>,
) -> gpui::Div {
    let mut fields = crate::app::components::frame_field_group();
    for option in metadata_field_options(config, metadata, settings_disabled) {
        let value = option.value;
        let field = option.field;
        let placeholder =
            localized_metadata_placeholder(locale, config, metadata, field, option.placeholder);
        fields = fields.child(
            crate::app::components::frame_field()
                .child(settings_field_label(
                    &locale.text(metadata_field_message(field)),
                    palette,
                ))
                .child(frame_text_input_with_label(
                    FrameTextInputSpec {
                        id: metadata_field_input_id(field),
                        value: &value,
                        placeholder: &placeholder,
                        disabled: option.is_disabled,
                        focus: metadata_field_focus(field, focuses),
                        kind: metadata_field_input_kind(field),
                    },
                    &locale.text(metadata_field_a11y_message(field)),
                    palette,
                    window,
                    cx,
                )),
        );
    }

    fields
}

const fn metadata_field_input_id(field: MetadataField) -> &'static str {
    match field {
        MetadataField::Title => "metadata-title-field",
        MetadataField::Artist => "metadata-artist-field",
        MetadataField::Album => "metadata-album-field",
        MetadataField::Genre => "metadata-genre-field",
        MetadataField::Date => "metadata-date-field",
        MetadataField::Comment => "metadata-comment-field",
        MetadataField::ServiceName => "metadata-service-name-field",
        MetadataField::ServiceProvider => "metadata-service-provider-field",
    }
}

const fn metadata_field_input_kind(field: MetadataField) -> FrameTextInputKind {
    match field {
        MetadataField::Title => FrameTextInputKind::MetadataTitle,
        MetadataField::Artist => FrameTextInputKind::MetadataArtist,
        MetadataField::Album => FrameTextInputKind::MetadataAlbum,
        MetadataField::Genre => FrameTextInputKind::MetadataGenre,
        MetadataField::Date => FrameTextInputKind::MetadataDate,
        MetadataField::Comment => FrameTextInputKind::MetadataComment,
        MetadataField::ServiceName => FrameTextInputKind::MetadataServiceName,
        MetadataField::ServiceProvider => FrameTextInputKind::MetadataServiceProvider,
    }
}

const fn metadata_field_focus(
    field: MetadataField,
    focuses: SettingsMetadataInputFocuses<'_>,
) -> Option<&FocusHandle> {
    match field {
        MetadataField::Title => focuses.title,
        MetadataField::Artist => focuses.artist,
        MetadataField::Album => focuses.album,
        MetadataField::Genre => focuses.genre,
        MetadataField::Date => focuses.date,
        MetadataField::Comment => focuses.comment,
        MetadataField::ServiceName => focuses.service_name,
        MetadataField::ServiceProvider => focuses.service_provider,
    }
}

const fn metadata_field_message(field: MetadataField) -> Message {
    match field {
        MetadataField::Title => Message::MetadataTitle,
        MetadataField::Artist => Message::MetadataArtist,
        MetadataField::Album => Message::MetadataAlbum,
        MetadataField::Genre => Message::MetadataGenre,
        MetadataField::Date => Message::MetadataDate,
        MetadataField::Comment => Message::MetadataComment,
        MetadataField::ServiceName => Message::MetadataServiceName,
        MetadataField::ServiceProvider => Message::MetadataServiceProvider,
    }
}
const fn metadata_field_a11y_message(field: MetadataField) -> Message {
    match field {
        MetadataField::Title => Message::MetadataTitleA11y,
        MetadataField::Artist => Message::MetadataArtistA11y,
        MetadataField::Album => Message::MetadataAlbumA11y,
        MetadataField::Genre => Message::MetadataGenreA11y,
        MetadataField::Date => Message::MetadataDateA11y,
        MetadataField::Comment => Message::MetadataCommentA11y,
        MetadataField::ServiceName => Message::MetadataServiceNameA11y,
        MetadataField::ServiceProvider => Message::MetadataServiceProviderA11y,
    }
}

fn metadata_description_message(config: &ConversionConfig) -> Message {
    let ts = frame_core::container::is_transport_stream_container(&config.container);
    match (config.metadata.mode, ts) {
        (MetadataMode::Preserve, _) => Message::MetadataPreserveHint,
        (MetadataMode::Clean, true) => Message::MetadataTsCleanHint,
        (MetadataMode::Replace, true) => Message::MetadataTsReplaceHint,
        (MetadataMode::Clean, false) => Message::MetadataCleanHint,
        (MetadataMode::Replace, false) => Message::MetadataReplaceHint,
    }
}

fn localized_metadata_placeholder(
    locale: Locale,
    config: &ConversionConfig,
    metadata: Option<&SourceMetadata>,
    field: MetadataField,
    original: String,
) -> String {
    if config.metadata.mode != MetadataMode::Preserve {
        return original;
    }
    match field {
        MetadataField::ServiceName
            if metadata
                .and_then(|m| m.transport_stream.as_ref())
                .and_then(|v| v.service_name.as_ref())
                .is_none() =>
        {
            locale.text(Message::MetadataKeepServiceName)
        }
        MetadataField::ServiceProvider
            if metadata
                .and_then(|m| m.transport_stream.as_ref())
                .and_then(|v| v.service_provider.as_ref())
                .is_none() =>
        {
            locale.text(Message::MetadataKeepServiceProvider)
        }
        MetadataField::ServiceName | MetadataField::ServiceProvider => original,
        _ if metadata
            .and_then(|m| m.tags.as_ref())
            .and_then(|tags| tags.value(field))
            .is_none_or(|value| value.trim().is_empty()) =>
        {
            locale.text(Message::MetadataKeepOriginal)
        }
        _ => original,
    }
}
