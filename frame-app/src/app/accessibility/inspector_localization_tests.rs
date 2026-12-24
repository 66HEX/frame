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
                "Копировать",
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
