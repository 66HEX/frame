//! Cross-platform native dialogs used by the GPUI frontend.

use crate::file_filters::{
    AUDIO_FILE_EXTENSIONS, BURN_SUBTITLE_FILE_EXTENSIONS, IMAGE_FILE_EXTENSIONS,
    LUT_FILE_EXTENSIONS, SELECTABLE_SUBTITLE_FILE_EXTENSIONS, SOURCE_FILE_EXTENSIONS,
    VIDEO_FILE_EXTENSIONS, selectable_subtitle_extensions_for_container,
};
use crate::i18n::{Locale, Message};
use gpui::Window;
use rfd::{AsyncFileDialog, FileHandle};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDialogFilterSpec {
    pub label: &'static str,
    pub extensions: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDialogSpec {
    pub title: &'static str,
    pub filters: &'static [NativeDialogFilterSpec],
    pub allows_multiple: bool,
}

pub const SOURCE_FILE_DIALOG_FILTERS: [NativeDialogFilterSpec; 4] = [
    NativeDialogFilterSpec {
        label: "Media Files",
        extensions: SOURCE_FILE_EXTENSIONS,
    },
    NativeDialogFilterSpec {
        label: "Videos",
        extensions: VIDEO_FILE_EXTENSIONS,
    },
    NativeDialogFilterSpec {
        label: "Audio",
        extensions: AUDIO_FILE_EXTENSIONS,
    },
    NativeDialogFilterSpec {
        label: "Images",
        extensions: IMAGE_FILE_EXTENSIONS,
    },
];

pub const SUBTITLE_FILE_DIALOG_FILTERS: [NativeDialogFilterSpec; 1] = [NativeDialogFilterSpec {
    label: "Subtitles",
    extensions: BURN_SUBTITLE_FILE_EXTENSIONS,
}];

pub const SELECTABLE_SUBTITLE_FILE_DIALOG_FILTERS: [NativeDialogFilterSpec; 1] =
    [NativeDialogFilterSpec {
        label: "Subtitles",
        extensions: SELECTABLE_SUBTITLE_FILE_EXTENSIONS,
    }];

pub const OVERLAY_IMAGE_DIALOG_FILTERS: [NativeDialogFilterSpec; 1] = [NativeDialogFilterSpec {
    label: "Images",
    extensions: IMAGE_FILE_EXTENSIONS,
}];

pub const LUT_FILE_DIALOG_FILTERS: [NativeDialogFilterSpec; 1] = [NativeDialogFilterSpec {
    label: "3D LUTs",
    extensions: LUT_FILE_EXTENSIONS,
}];

pub const SOURCE_FILE_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Add Source",
    filters: &SOURCE_FILE_DIALOG_FILTERS,
    allows_multiple: true,
};

pub const SOURCE_FOLDER_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Open Folder",
    filters: &[],
    allows_multiple: false,
};

pub const OUTPUT_FOLDER_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Choose Default Output Folder",
    filters: &[],
    allows_multiple: false,
};

pub const SUBTITLE_FILE_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Select subtitle file",
    filters: &SUBTITLE_FILE_DIALOG_FILTERS,
    allows_multiple: false,
};

pub const EXTERNAL_SUBTITLE_FILE_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Add selectable subtitles",
    filters: &SELECTABLE_SUBTITLE_FILE_DIALOG_FILTERS,
    allows_multiple: true,
};

pub const OVERLAY_IMAGE_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Select overlay image",
    filters: &OVERLAY_IMAGE_DIALOG_FILTERS,
    allows_multiple: false,
};

pub const LUT_FILE_DIALOG_SPEC: NativeDialogSpec = NativeDialogSpec {
    title: "Select 3D LUT file",
    filters: &LUT_FILE_DIALOG_FILTERS,
    allows_multiple: false,
};

pub async fn pick_source_files(dialog: AsyncFileDialog) -> Option<Vec<PathBuf>> {
    dialog
        .pick_files()
        .await
        .as_deref()
        .map(file_handles_to_paths)
}

pub async fn pick_source_folder(dialog: AsyncFileDialog) -> Option<PathBuf> {
    dialog.pick_folder().await.as_ref().map(file_handle_to_path)
}

pub async fn pick_output_folder(dialog: AsyncFileDialog) -> Option<PathBuf> {
    dialog.pick_folder().await.as_ref().map(file_handle_to_path)
}

pub async fn pick_subtitle_file(dialog: AsyncFileDialog) -> Option<PathBuf> {
    dialog.pick_file().await.as_ref().map(file_handle_to_path)
}

pub async fn pick_external_subtitle_files(dialog: AsyncFileDialog) -> Option<Vec<PathBuf>> {
    dialog
        .pick_files()
        .await
        .as_deref()
        .map(file_handles_to_paths)
}

pub async fn pick_overlay_image_file(dialog: AsyncFileDialog) -> Option<PathBuf> {
    dialog.pick_file().await.as_ref().map(file_handle_to_path)
}

pub async fn pick_lut_file(dialog: AsyncFileDialog) -> Option<PathBuf> {
    dialog.pick_file().await.as_ref().map(file_handle_to_path)
}

#[must_use]
pub fn source_file_dialog(parent: &Window, locale: Locale) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new()
        .set_title(locale.text(Message::ImportTitle))
        .set_parent(parent);
    let labels: [Message; SOURCE_FILE_DIALOG_FILTERS.len()] = [
        Message::ImportMedia,
        Message::ImportVideos,
        Message::ImportAudio,
        Message::ImportImages,
    ];
    for (message, filter) in labels.into_iter().zip(SOURCE_FILE_DIALOG_FILTERS) {
        dialog = dialog.add_filter(locale.text(message), filter.extensions);
    }
    dialog
}

#[must_use]
pub fn source_folder_dialog(parent: &Window, locale: Locale) -> AsyncFileDialog {
    AsyncFileDialog::new()
        .set_title(locale.text(Message::ImportFolder))
        .set_parent(parent)
}

#[must_use]
pub fn output_folder_dialog(parent: &Window) -> AsyncFileDialog {
    file_dialog_from_spec(OUTPUT_FOLDER_DIALOG_SPEC).set_parent(parent)
}

#[must_use]
pub fn subtitle_file_dialog(parent: &Window, locale: Locale) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new().set_title(locale.text(Message::SubtitleChooseFile));
    for filter in SUBTITLE_FILE_DIALOG_SPEC.filters {
        dialog = dialog.add_filter(locale.text(Message::SubtitleFiles), filter.extensions);
    }
    dialog.set_parent(parent)
}

#[must_use]
pub fn external_subtitle_file_dialog(
    parent: &Window,
    container: &str,
    locale: Locale,
) -> AsyncFileDialog {
    AsyncFileDialog::new()
        .set_title(locale.text(Message::SubtitleChooseExternal))
        .add_filter(
            locale.text(Message::SubtitleFiles),
            selectable_subtitle_extensions_for_container(container),
        )
        .set_parent(parent)
}

#[must_use]
pub fn overlay_image_dialog(parent: &Window, locale: Locale) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new().set_title(locale.text(Message::OverlayChooseImage));
    for filter in OVERLAY_IMAGE_DIALOG_SPEC.filters {
        dialog = dialog.add_filter(locale.text(Message::ImportImages), filter.extensions);
    }
    dialog.set_parent(parent)
}

#[must_use]
pub fn lut_file_dialog(parent: &Window, locale: Locale) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new().set_title(locale.text(Message::FilterLutDialog));
    for filter in LUT_FILE_DIALOG_SPEC.filters {
        dialog = dialog.add_filter(filter.label, filter.extensions);
    }
    dialog.set_parent(parent)
}

fn file_dialog_from_spec(spec: NativeDialogSpec) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new().set_title(spec.title);
    for filter in spec.filters {
        dialog = dialog.add_filter(filter.label, filter.extensions);
    }
    dialog
}

fn file_handles_to_paths(handles: &[FileHandle]) -> Vec<PathBuf> {
    handles.iter().map(file_handle_to_path).collect()
}

fn file_handle_to_path(handle: &FileHandle) -> PathBuf {
    handle.path().to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_dialog_spec_keeps_platform_group_filters() {
        assert_eq!(
            SOURCE_FILE_DIALOG_SPEC.filters,
            [
                NativeDialogFilterSpec {
                    label: "Media Files",
                    extensions: SOURCE_FILE_EXTENSIONS,
                },
                NativeDialogFilterSpec {
                    label: "Videos",
                    extensions: VIDEO_FILE_EXTENSIONS,
                },
                NativeDialogFilterSpec {
                    label: "Audio",
                    extensions: AUDIO_FILE_EXTENSIONS,
                },
                NativeDialogFilterSpec {
                    label: "Images",
                    extensions: IMAGE_FILE_EXTENSIONS,
                },
            ]
        );
        for filter in SOURCE_FILE_DIALOG_SPEC.filters {
            assert_eq!(
                filter.extensions.contains(&"ts"),
                matches!(filter.label, "Media Files" | "Videos"),
                "{}",
                filter.label
            );
            assert_eq!(
                filter.extensions.contains(&"opus"),
                matches!(filter.label, "Media Files" | "Audio"),
                "{}",
                filter.label
            );
        }
    }

    #[test]
    fn subtitle_dialog_spec_matches_runtime_subtitle_validation_extensions() {
        assert_eq!(
            SUBTITLE_FILE_DIALOG_SPEC.filters,
            [NativeDialogFilterSpec {
                label: "Subtitles",
                extensions: BURN_SUBTITLE_FILE_EXTENSIONS,
            }]
        );
        assert_eq!(
            EXTERNAL_SUBTITLE_FILE_DIALOG_SPEC.filters,
            SELECTABLE_SUBTITLE_FILE_DIALOG_FILTERS
        );
    }

    #[test]
    fn selectable_subtitle_extensions_follow_output_container_capabilities() {
        assert_eq!(selectable_subtitle_extensions_for_container("mts"), ["sup"]);
        assert_eq!(
            selectable_subtitle_extensions_for_container("mp4"),
            ["srt", "ass", "vtt"]
        );
        assert_eq!(
            selectable_subtitle_extensions_for_container("mkv"),
            ["srt", "ass", "vtt", "sup"]
        );
    }

    #[test]
    fn overlay_image_dialog_spec_matches_runtime_image_validation_extensions() {
        assert_eq!(
            OVERLAY_IMAGE_DIALOG_SPEC.filters,
            [NativeDialogFilterSpec {
                label: "Images",
                extensions: IMAGE_FILE_EXTENSIONS,
            }]
        );
    }

    #[test]
    fn lut_file_dialog_spec_matches_cube_extension() {
        assert_eq!(
            LUT_FILE_DIALOG_SPEC.filters,
            [NativeDialogFilterSpec {
                label: "3D LUTs",
                extensions: LUT_FILE_EXTENSIONS,
            }]
        );
    }

    #[test]
    fn dialog_specs_capture_selection_mode() {
        const {
            assert!(SOURCE_FILE_DIALOG_SPEC.allows_multiple);
            assert!(!SOURCE_FOLDER_DIALOG_SPEC.allows_multiple);
            assert!(!SUBTITLE_FILE_DIALOG_SPEC.allows_multiple);
            assert!(EXTERNAL_SUBTITLE_FILE_DIALOG_SPEC.allows_multiple);
            assert!(!OVERLAY_IMAGE_DIALOG_SPEC.allows_multiple);
            assert!(!LUT_FILE_DIALOG_SPEC.allows_multiple);
        }
    }

    #[test]
    fn source_folder_dialog_spec_uses_folder_selection_title_without_filters() {
        assert_eq!(
            SOURCE_FOLDER_DIALOG_SPEC,
            NativeDialogSpec {
                title: "Open Folder",
                filters: &[],
                allows_multiple: false,
            }
        );
    }
}
