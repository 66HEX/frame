use crate::app::root::FrameRoot;
use crate::settings::{FilterStrength, LoudnormPreset};
use frame_core::capabilities::{AvailableFilters, parse_available_filters};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn all_audio_filters() -> AvailableFilters {
    parse_available_filters(
        [
            "volume",
            "loudnorm",
            "alimiter",
            "acompressor",
            "dynaudnorm",
            "bass",
            "treble",
            "highpass",
            "lowpass",
            "afftdn",
            "deesser",
            "silenceremove",
            "adeclick",
            "stereotools",
            "atempo",
            "afade",
        ]
        .map(|name| format!(" TSC {name} available\n"))
        .join(""),
    )
}

#[test]
fn audio_filters_new_controls_update_config_and_speed_visibility() {
    let mut app = TestAppContext::single();
    let (root, cx) = app.add_window_view(|_, cx| {
        crate::app::init_app(cx, "Audio filters test");
        cx.set_reduce_motion(true);
        let mut root = FrameRoot::new_snapshot(crate::appearance::Locale::English);
        root.apply_settings_audio_filters_fixture();
        root.available_filters = all_audio_filters();
        root
    });
    cx.update(|window, _| {
        window.activate();
        window.set_a11y_forced(true);
    });
    cx.simulate_resize(size(px(1600.0), px(4000.0)));
    draw(cx);

    assert!(
        cx.debug_bounds("settings-audio-filter-speed-toggle")
            .is_some()
    );

    let broadcast = cx
        .debug_bounds("settings-audio-loudnorm-broadcast23")
        .unwrap();
    cx.simulate_click(broadcast.center(), Modifiers::default());
    draw(cx);

    let dynaudnorm_high = cx.debug_bounds("settings-audio-dynaudnorm-high").unwrap();
    cx.simulate_click(dynaudnorm_high.center(), Modifiers::default());
    draw(cx);

    for id in [
        "settings-audio-filter-silence-remove-toggle",
        "settings-audio-filter-de-click-toggle",
        "settings-audio-filter-speed-toggle",
        "settings-audio-filter-fade-in-toggle",
        "settings-audio-filter-fade-out-toggle",
    ] {
        let bounds = cx.debug_bounds(id).unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(cx);
    }

    let silence_slider = cx
        .debug_bounds("settings-audio-filter-silence-remove-slider")
        .unwrap();
    cx.simulate_click(silence_slider.center(), Modifiers::default());
    cx.simulate_keystrokes("right");
    draw(cx);

    root.read_with(cx, |root, _| {
        let config = root.selected_config().unwrap();
        assert_eq!(
            config.audio_filters.loudnorm_preset,
            LoudnormPreset::Broadcast23
        );
        assert!(config.audio_filters.dynamic_normalize_enabled);
        assert_eq!(
            config.audio_filters.dynamic_normalize_strength,
            FilterStrength::High
        );
        assert!(config.audio_filters.silence_remove.enabled);
        assert_eq!(config.audio_filters.silence_remove.value, -49);
        assert!(config.audio_filters.de_click.enabled);
        assert_eq!(config.audio_filters.de_click.value, 50);
        assert!(config.speed.enabled);
        assert_eq!(config.speed.value, 100);
        assert!(config.audio_filters.fade_in_tenths.enabled);
        assert!(config.audio_filters.fade_out_tenths.enabled);
    });
}

#[test]
fn audio_speed_is_hidden_for_video_with_video_container_and_shown_for_audio_container() {
    let mut app = TestAppContext::single();
    let (root, cx) = app.add_window_view(|_, cx| {
        crate::app::init_app(cx, "Audio speed visibility test");
        cx.set_reduce_motion(true);
        let mut root = FrameRoot::new_snapshot(crate::appearance::Locale::English);
        root.apply_preview_ready_fixture();
        root.settings_ui.active_tab = crate::settings::SettingsTab::Output;
        root.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::AudioFilters);
        root.available_filters = all_audio_filters();
        root
    });
    cx.update(|window, _| window.set_a11y_forced(true));
    cx.simulate_resize(size(px(1600.0), px(4000.0)));
    draw(cx);

    assert!(
        cx.debug_bounds("settings-audio-filter-speed-toggle")
            .is_none()
    );

    root.update(cx, |root, cx| {
        root.file_queue
            .selected_file_mut()
            .unwrap()
            .config
            .container = "mp3".to_string();
        cx.notify();
    });
    draw(cx);

    assert!(
        cx.debug_bounds("settings-audio-filter-speed-toggle")
            .is_some()
    );
}

#[test]
fn audio_filter_subcontrols_stay_indented_within_panel_width() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, cx| {
        crate::app::init_app(cx, "Audio filter hierarchy test");
        cx.set_reduce_motion(true);
        let mut root = FrameRoot::new_snapshot(crate::appearance::Locale::English);
        root.apply_settings_audio_filters_fixture();
        root.available_filters = all_audio_filters();
        root
    });
    cx.update(|window, _| window.set_a11y_forced(true));
    cx.simulate_resize(size(px(1200.0), px(4000.0)));
    draw(cx);

    let row_ids = [
        "settings-audio-filter-bass-toggle",
        "settings-audio-filter-bass-slider",
        "settings-audio-filter-bass-reset",
        "settings-audio-filter-treble-toggle",
    ];
    let bounds = row_ids.map(|id| cx.debug_bounds(id).unwrap());
    for _ in 0..2 {
        cx.simulate_click(bounds[0].center(), Modifiers::default());
        draw(cx);
        assert_eq!(row_ids.map(|id| cx.debug_bounds(id).unwrap()), bounds);
    }

    let panel_bounds = cx.debug_bounds("settings-panel-body").unwrap();
    for (parent_id, child_id) in [
        (
            "settings-audio-normalize-row",
            "audio-loudnorm-preset-select",
        ),
        (
            "settings-audio-compressor-toggle",
            "audio-compressor-control-select",
        ),
        (
            "settings-audio-dynaudnorm-toggle",
            "audio-dynaudnorm-control-select",
        ),
    ] {
        let parent = cx.debug_bounds(parent_id).unwrap();
        let child = cx.debug_bounds(child_id).unwrap();
        assert!(
            child.left() > parent.left() + px(12.0),
            "{child_id} should be visibly indented under {parent_id}: child={child:?}, parent={parent:?}"
        );
        assert!(
            child.right() <= panel_bounds.right() - px(16.0),
            "{child_id} overflows right panel edge at min window width: child={child:?}, panel={panel_bounds:?}"
        );
        assert!(
            child.top() >= parent.bottom(),
            "{child_id} overlaps {parent_id}: child={child:?}, parent={parent:?}"
        );
    }
}
