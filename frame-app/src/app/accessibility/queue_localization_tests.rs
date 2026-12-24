use super::*;
use crate::appearance::{Language, Locale};

#[test]
fn welcome_and_queue_follow_the_language_without_translating_file_names() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        for fixture in [
            VisualFixture::WorkspaceEmpty,
            VisualFixture::WorkspaceLargeQueue,
        ] {
            let mut app = TestAppContext::single();
            let (root, cx) = test_window(&mut app, fixture, ScalePreset::Percent100);
            cx.update(|window, _| window.set_a11y_forced(true));
            root.update(cx, |root, cx| {
                root.appearance.language = Language::Fixed(locale);
                cx.notify();
            });
            draw(cx);
            let labels = cx.update(|window, _| {
                let tree: serde_json::Value =
                    serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                tree["nodes"]
                    .as_object()
                    .unwrap()
                    .values()
                    .filter_map(|node| node["aria"]["label"].as_str().map(str::to_owned))
                    .collect::<Vec<_>>()
            });
            let expected: &[&str] = match (fixture, russian) {
                (VisualFixture::WorkspaceEmpty, true) => &["Открыть файл", "Открыть папку"],
                (VisualFixture::WorkspaceEmpty, false) => &["Open file", "Open folder"],
                (_, true) => &[
                    "Очередь файлов",
                    "Добавить источник",
                    "Выбрать все файлы для преобразования",
                ],
                (_, false) => &[
                    "File queue",
                    "Add source",
                    "Select all files for conversion",
                ],
            };
            for label in expected {
                assert!(labels.iter().any(|text| text == label), "missing {label}");
            }
            if fixture == VisualFixture::WorkspaceLargeQueue {
                let name = root.read_with(cx, |root, _| root.file_queue.files()[0].name.clone());
                let expected = if russian {
                    format!("Выбрать файл «{name}» для преобразования")
                } else {
                    format!("Select {name} for conversion")
                };
                assert!(labels.contains(&expected), "missing {expected}");
            }
        }
    }
}

#[test]
fn titlebar_and_logs_follow_the_language_and_keep_log_file_names() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(&mut app, VisualFixture::LogsActive, ScalePreset::Percent100);
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        let labels = cx.update(|window, _| {
            let tree: serde_json::Value =
                serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
            tree["nodes"]
                .as_object()
                .unwrap()
                .values()
                .filter_map(|node| node["aria"]["label"].as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        });
        let expected = if russian {
            [
                "Основной вид",
                "Рабочая область",
                "Журнал",
                "Файлы журнала",
                "Журнал преобразования",
                "Копировать журнал",
            ]
        } else {
            [
                "Main view",
                "Workspace",
                "Logs",
                "Log files",
                "Conversion log output",
                "Copy logs",
            ]
        };
        for label in expected {
            assert!(labels.iter().any(|text| text == label), "missing {label}");
        }
        let name = root.read_with(cx, |root, _| root.file_queue.files()[0].name.clone());
        assert!(labels.contains(&name), "missing unchanged file name {name}");
    }
}

#[test]
fn encoding_stats_dialog_follows_language_and_preserves_numbers() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::WorkspaceEncodingStats,
            ScalePreset::Percent100,
        );
        cx.update(|window, _| window.set_a11y_forced(true));
        root.update(cx, |root, cx| {
            root.appearance.language = Language::Fixed(locale);
            cx.notify();
        });
        draw(cx);
        click(cx, "file-row-action-stats-fixture-preview");
        let tree: serde_json::Value = cx.update(|window, _| {
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap()
        });
        let nodes = tree["nodes"].as_object().unwrap();
        let expected = if russian {
            [
                "Статистика кодирования",
                "Закрыть статистику кодирования",
                "Прогресс кодирования",
                "Статистика кодирования файла «source_render.mov»",
            ]
        } else {
            [
                "Encoding statistics",
                "Close encoding statistics",
                "Encoding progress",
                "Encoding statistics for source_render.mov",
            ]
        };
        for label in expected {
            assert!(
                nodes.values().any(|node| node["aria"]["label"] == label),
                "missing {label}"
            );
        }
        let group = nodes
            .values()
            .find(|node| node["aria"]["label"] == expected[3])
            .unwrap();
        let description = group["aria"]["description"].as_str().unwrap();
        assert!(description.contains("64%"), "{description}");
        assert!(description.contains("1389"), "{description}");
    }
}

#[test]
fn update_dialog_follows_the_language_without_translating_release_version() {
    for locale in [Locale::English, Locale::Russian] {
        let russian = locale == Locale::Russian && cfg!(feature = "localization-preview");
        let mut app = TestAppContext::single();
        let (root, cx) = test_window(
            &mut app,
            VisualFixture::UpdateAvailable,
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
                "Доступна версия Frame 0.30.0",
                "Закрыть окно обновления",
                "Что нового",
                "Скачать",
                "Позже",
            ]
        } else {
            [
                "Frame 0.30.0 is available",
                "Close update dialog",
                "Release notes",
                "Download",
                "Later",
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
