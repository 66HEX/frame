use super::*;
use crate::appearance::{Language, Locale};

#[test]
fn inspector_localizes_general_output_and_preserves_output_name() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsOutput,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let expected = if russian {
            [
                "Инспектор",
                "Источник",
                "Вывод",
                "Пресеты",
                "Общие",
                "Имя файла",
                "Контейнер",
                "Перекодировать",
                "Без перекодирования",
            ]
        } else {
            [
                "Inspector",
                "Source",
                "Output",
                "Presets",
                "General",
                "Output name",
                "Container",
                "Re-encode",
                "Stream copy",
            ]
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
        let name_field = nodes
            .values()
            .find(|node| node["aria"]["label"] == expected[5])
            .expect("output name field");
        assert_eq!(name_field["aria"]["value"], "source_render_review.mov");
    }
}

#[test]
fn video_and_image_fields_follow_explicit_language() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        for fixture in [VisualFixture::SettingsVideo, VisualFixture::SettingsImages] {
            let mut app = TestAppContext::single();
            let (root, cx) = test_window(&mut app, fixture, ScalePreset::Percent100);
            cx.update(|window, _| window.set_a11y_forced(true));
            root.update(cx, |root, cx| {
                root.appearance.language = Language::Fixed(locale);
                cx.notify();
            });
            draw(cx);
            let tree: serde_json::Value = cx.update(|window, _| {
                serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
            });
            let nodes = tree["nodes"].as_object().unwrap();
            let expected: &[&str] = match (fixture, russian) {
                (VisualFixture::SettingsVideo, true) => &[
                    "Разрешение",
                    "Масштабирование",
                    "Частота кадров",
                    "Видеокодер",
                    "Формат пикселей",
                    "Скорость кодирования",
                ],
                (VisualFixture::SettingsVideo, false) => &[
                    "Resolution",
                    "Scaling algorithm",
                    "Framerate",
                    "Video encoder",
                    "Pixel format",
                    "Encoding speed",
                ],
                (_, true) => &[
                    "Разрешение",
                    "Ширина видео",
                    "Высота видео",
                    "Формат пикселей",
                    "Предсказание PNG",
                ],
                (_, false) => &[
                    "Resolution",
                    "Video width",
                    "Video height",
                    "Pixel format",
                    "PNG prediction",
                ],
            };
            for label in expected {
                assert!(
                    nodes.values().any(|node| node["aria"]["label"] == *label),
                    "missing {label}"
                );
            }
        }
    }
}

#[test]
fn video_filter_controls_follow_the_language() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsVideoFilters,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let expected = if russian {
            ["Яркость", "Контраст", "Насыщенность", "Гамма"]
        } else {
            ["Brightness", "Contrast", "Saturation", "Gamma"]
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
    }
}

#[test]
fn audio_and_filter_controls_follow_the_language() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        for fixture in [
            VisualFixture::SettingsAudio,
            VisualFixture::SettingsAudioFilters,
        ] {
            let mut app = TestAppContext::single();
            let (root, cx) = test_window(&mut app, fixture, ScalePreset::Percent100);
            cx.update(|window, _| window.set_a11y_forced(true));
            root.update(cx, |root, cx| {
                root.appearance.language = Language::Fixed(locale);
                cx.notify();
            });
            draw(cx);
            let tree: serde_json::Value = cx.update(|window, _| {
                serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
            });
            let nodes = tree["nodes"].as_object().unwrap();
            let expected: &[&str] = match (fixture, russian) {
                (VisualFixture::SettingsAudio, true) => &["Аудиокодек", "Каналы", "Качество аудио"],
                (VisualFixture::SettingsAudio, false) => {
                    &["Audio codec", "Channels", "Audio quality"]
                }
                (_, true) => &["Громкость", "Нормализовать аудио", "Сбросить аудиофильтры"],
                (_, false) => &["Volume", "Normalize audio", "Reset audio filters"],
            };
            for label in expected {
                assert!(
                    nodes.values().any(|node| node["aria"]["label"] == *label),
                    "missing {label}"
                );
            }
        }
    }
}

#[test]
fn subtitle_controls_follow_explicit_language() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        for fixture in [
            VisualFixture::SettingsSubtitles,
            VisualFixture::SettingsSubtitlesPopover,
        ] {
            let mut app = TestAppContext::single();
            let (root, cx) = test_window(&mut app, fixture, ScalePreset::Percent100);
            cx.update(|window, _| window.set_a11y_forced(true));
            root.update(cx, |root, cx| {
                root.appearance.language = Language::Fixed(locale);
                cx.notify();
            });
            draw(cx);
            let tree: serde_json::Value = cx.update(|window, _| {
                serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
            });
            let nodes = tree["nodes"].as_object().unwrap();
            let expected: &[&str] = match (fixture, russian) {
                (VisualFixture::SettingsSubtitles, true) => &[
                    "Тип субтитров",
                    "Язык переключаемых субтитров",
                    "Название переключаемых субтитров",
                ],
                (VisualFixture::SettingsSubtitles, false) => &[
                    "Subtitle type",
                    "Selectable subtitle language",
                    "Selectable subtitle title",
                ],
                (_, true) => &[
                    "Цвет текста субтитров",
                    "Цветовой тон текста субтитров",
                    "Насыщенность и яркость текста субтитров",
                ],
                (_, false) => &[
                    "Subtitle font color",
                    "Subtitle font color hue",
                    "Subtitle font color saturation and brightness",
                ],
            };
            for label in expected {
                assert!(
                    nodes.values().any(|node| node["aria"]["label"] == *label),
                    "missing {label}"
                );
            }
        }
    }
}

#[test]
fn metadata_editor_localizes_labels_and_keeps_user_text() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsMetadata,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let (mode, title) = if russian {
            ("Режим метаданных", "Название в метаданных")
        } else {
            ("Metadata mode", "Metadata title")
        };
        assert!(nodes.values().any(|node| node["aria"]["label"] == mode));
        let input = nodes
            .values()
            .find(|node| node["aria"]["label"] == title)
            .expect("metadata title");
        assert_eq!(input["aria"]["value"], "Render Scene 24A");
    }
}

#[test]
fn preset_names_and_actions_follow_explicit_language_and_preserve_custom_name() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsPresets,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let expected = if russian {
            [
                "MP4 (баланс)",
                "Применить пресет к файлам…",
                "Сохранить",
                "Название пресета",
                "Client Review MP4",
            ]
        } else {
            [
                "Balanced MP4",
                "Save",
                "Preset name",
                "Client Review MP4",
                "Apply preset to files…",
            ]
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
    }
}

#[test]
fn preview_tools_follow_explicit_language() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        for fixture in [
            VisualFixture::PreviewCropCustom,
            VisualFixture::PreviewTrim,
            VisualFixture::PreviewAnamorphicOverlay,
        ] {
            let mut app = TestAppContext::single();
            let (root, cx) = test_window(&mut app, fixture, ScalePreset::Percent100);
            cx.update(|window, _| window.set_a11y_forced(true));
            root.update(cx, |root, cx| {
                root.appearance.language = Language::Fixed(locale);
                cx.notify();
            });
            draw(cx);
            let tree: serde_json::Value = cx.update(|window, _| {
                serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
            });
            let nodes = tree["nodes"].as_object().unwrap();
            let expected: &[&str] = match (fixture, russian) {
                (VisualFixture::PreviewCropCustom, true) => &[
                    "Пропорции кадра",
                    "Ширина кадра",
                    "Высота кадра",
                    "Применить",
                ],
                (VisualFixture::PreviewCropCustom, false) => {
                    &["Crop aspect ratio", "Crop width", "Crop height", "Apply"]
                }
                (VisualFixture::PreviewTrim, true) => &[
                    "Обрезка по времени",
                    "Время начала обрезки",
                    "Время окончания обрезки",
                ],
                (VisualFixture::PreviewTrim, false) => {
                    &["Trim preview", "Preview start time", "Preview end time"]
                }
                (_, true) => &["Область предпросмотра", "Непрозрачность наложения"],
                (_, false) => &["Preview canvas", "Overlay opacity"],
            };
            for label in expected {
                assert!(
                    nodes.values().any(|node| node["aria"]["label"] == *label),
                    "missing {label}"
                );
            }
        }
    }
}

#[test]
fn source_frame_export_dialog_preserves_result_name() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::PreviewSourceFrameSaved,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let expected = if russian {
            [
                "Исходный кадр сохранён",
                "Показать в папке",
                "Открыть изображение",
                "Отмена",
            ]
        } else {
            [
                "Source frame saved",
                "Show in folder",
                "Open image",
                "Cancel",
            ]
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
        let dialog = nodes
            .values()
            .find(|node| node["aria"]["label"] == expected[0])
            .unwrap();
        assert_eq!(dialog["aria"]["description"], "source_render_00-00-05.png");
    }
}

#[test]
fn reviewed_aq_labels_follow_explicit_language() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsVideoHardware,
            ScalePreset::Percent125,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let expected = if russian {
            ["Пространственное AQ", "Временное AQ"]
        } else {
            ["Spatial AQ", "Temporal AQ"]
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
    }
}

#[test]
fn webp_effort_labels_distinguish_the_two_lossless_sliders() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsImagesWebp,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let (expected, visual) = if russian {
            (
                ["Качество WebP", "Сжатие WebP"],
                ["Тщательность сжатия", "Сложность метода сжатия"],
            )
        } else {
            (
                ["WebP quality", "WebP compression"],
                ["Effort", "Compression effort"],
            )
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
        assert!(
            cx.debug_bounds("settings-image-webp-quality-slider")
                .is_some()
        );
        assert!(
            cx.debug_bounds("settings-image-webp-compression-slider")
                .is_some()
        );
        assert_eq!(locale.text(crate::i18n::Message::ImageEffort), visual[0]);
        assert_eq!(
            locale.text(crate::i18n::Message::ImageCompressionEffort),
            visual[1]
        );
    }
}

#[test]
fn custom_audio_sample_rate_has_localized_accessible_units() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::SettingsAudioSampleRate,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            let config = &mut root.file_queue.selected_file_mut().unwrap().config;
            config
                .audio_track_overrides
                .entry(0)
                .or_default()
                .sample_rate = Some(44_056);
            cx.notify();
        });
        draw(cx);
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let expected = if russian {
            "Пользовательская частота дискретизации в герцах"
        } else {
            "Custom sample rate in hertz"
        };
        let nodes = tree["nodes"].as_object().unwrap();
        let field = nodes
            .values()
            .find(|node| node["aria"]["label"] == expected)
            .expect("custom sample rate input should have a localized accessible label");
        assert_eq!(field["aria"]["value"], "44056");
    }
}
