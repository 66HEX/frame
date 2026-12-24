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
