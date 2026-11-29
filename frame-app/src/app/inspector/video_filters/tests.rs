use crate::app::root::FrameRoot;
use crate::settings::{
    DeinterlaceMode, DenoiseMode, FilterStrength, Lut3dConfig, Lut3dInterpolation, SharpenMode,
};
use frame_core::capabilities::{AvailableFilters, parse_available_filters};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn all_available_filters() -> AvailableFilters {
    parse_available_filters(
        [
            "lutyuv",
            "hue",
            "colortemperature",
            "unsharp",
            "cas",
            "gblur",
            "hqdn3d",
            "atadenoise",
            "nlmeans",
            "deband",
            "deblock",
            "vignette",
            "bwdif",
            "fieldmatch",
            "decimate",
            "deshake",
            "lut3d",
            "lenscorrection",
            "delogo",
            "setpts",
            "fade",
            "atempo",
            "afade",
        ]
        .map(|name| format!(" TSC {name} available\n"))
        .join(""),
    )
}

fn open_video_filters_window(
    app: &mut TestAppContext,
    filters: AvailableFilters,
    setup: impl FnOnce(&mut FrameRoot) + 'static,
) -> (gpui::Entity<FrameRoot>, &mut VisualTestContext) {
    let (root, cx) = app.add_window_view(move |_, cx| {
        crate::app::init_app(cx, "Video filters test");
        cx.set_reduce_motion(true);
        let mut root = FrameRoot::new();
        root.apply_settings_video_filters_fixture();
        root.available_filters = filters;
        setup(&mut root);
        root
    });
    cx.update(|window, _| {
        window.activate();
        window.set_a11y_forced(true);
    });
    cx.simulate_resize(size(px(1600.0), px(4000.0)));
    draw(cx);
    (root, cx)
}

fn focus_stabilization_with_tab(cx: &mut VisualTestContext) {
    for _ in 0..150 {
        let reached = cx.update(|window, _| {
            let tree: serde_json::Value =
                serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
            tree["gpui_focus"]
                .as_str()
                .is_some_and(|id| tree["nodes"][id]["aria"]["label"] == "Stabilize video")
        });
        if reached {
            return;
        }
        cx.simulate_keystrokes("tab");
        draw(cx);
    }
    panic!("stabilization checkbox must be reachable with Tab");
}

#[test]
fn stabilization_control_requires_runtime_filter_and_can_clear_saved_setting() {
    for (available, checked) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut app = TestAppContext::single();
        let (root, cx) = app.add_window_view(|_, cx| {
            crate::app::init_app(cx, "Stabilization test");
            cx.set_reduce_motion(true);
            let mut root = FrameRoot::new();
            root.apply_settings_video_filters_fixture();
            root.available_filters.deshake = available;
            root.file_queue
                .selected_file_mut()
                .unwrap()
                .config
                .video_filters
                .stabilization_enabled = checked;
            root
        });
        cx.update(|window, _| {
            window.activate();
            window.set_a11y_forced(true);
        });
        cx.simulate_resize(size(px(1600.0), px(4000.0)));
        draw(cx);
        cx.update(|window, _| {
            let tree = window.a11y_tree().unwrap();
            let (_, checkbox) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some("Stabilize video"))
                .expect("stabilization checkbox");
            assert_eq!(checkbox.role(), gpui::Role::CheckBox);
            assert_eq!(checkbox.is_disabled(), !available && !checked);
        });
        let bounds = cx
            .debug_bounds("settings-video-stabilization-toggle")
            .unwrap();
        assert!(
            bounds.size.height <= px(24.0),
            "stabilization must remain a single label-and-checkbox row without a hint: {bounds:?}"
        );
        if available || checked {
            focus_stabilization_with_tab(cx);
            cx.simulate_keystrokes("space");
        } else {
            cx.simulate_click(bounds.center(), Modifiers::default());
        }
        draw(cx);
        root.read_with(cx, |root, _| {
            assert_eq!(
                root.file_queue
                    .selected_file()
                    .unwrap()
                    .config
                    .video_filters
                    .stabilization_enabled,
                available && !checked
            );
        });
    }
}

#[test]
fn stabilization_control_is_hidden_for_still_images() {
    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, cx| {
        crate::app::init_app(cx, "Image filter test");
        let mut root = FrameRoot::new();
        root.apply_settings_images_fixture();
        root.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::VideoFilters);
        root.available_filters.deshake = true;
        root
    });
    cx.update(|window, _| window.set_a11y_forced(true));
    cx.simulate_resize(size(px(1600.0), px(4000.0)));
    draw(cx);
    cx.update(|window, _| {
        assert!(
            !window
                .a11y_tree()
                .unwrap()
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Stabilize video"))
        );
    });
}

#[test]
fn lut3d_controls_allow_disabling_and_clearing_without_capability() {
    let mut app = TestAppContext::single();
    let (root, cx) = open_video_filters_window(&mut app, AvailableFilters::default(), |root| {
        root.file_queue.selected_file_mut().unwrap().config.lut3d = Some(Lut3dConfig {
            enabled: true,
            path: "/tmp/cinema.cube".to_string(),
            interpolation: Lut3dInterpolation::Tetrahedral,
        });
    });

    let choose = cx.debug_bounds("settings-video-lut3d-choose").unwrap();
    cx.simulate_click(choose.center(), Modifiers::default());
    draw(cx);

    let toggle = cx.debug_bounds("settings-video-lut3d-toggle").unwrap();
    cx.simulate_click(toggle.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        assert!(
            !root
                .selected_config()
                .unwrap()
                .lut3d
                .as_ref()
                .unwrap()
                .enabled
        );
    });

    let clear = cx.debug_bounds("settings-video-lut3d-clear").unwrap();
    cx.simulate_click(clear.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        assert_eq!(root.selected_config().unwrap().lut3d, None);
    });
}

#[test]
fn lut3d_interpolation_and_still_image_visibility_work() {
    let mut app = TestAppContext::single();
    let (root, cx) = app.add_window_view(|_, cx| {
        crate::app::init_app(cx, "LUT image test");
        cx.set_reduce_motion(true);
        let mut root = FrameRoot::new();
        root.apply_settings_images_fixture();
        root.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::VideoFilters);
        root.available_filters = all_available_filters();
        root
    });
    cx.update(|window, _| window.set_a11y_forced(true));
    cx.simulate_resize(size(px(1600.0), px(4000.0)));
    draw(cx);

    assert!(cx.debug_bounds("settings-video-lut3d-choose").is_some());
    assert!(
        cx.debug_bounds("settings-video-filter-speed-toggle")
            .is_none()
    );
    assert!(
        cx.debug_bounds("settings-video-filter-fade-in-toggle")
            .is_none()
    );
    assert!(
        cx.debug_bounds("settings-video-detelecine-toggle")
            .is_none()
    );
    assert!(
        cx.debug_bounds("settings-video-denoise-mode-temporal")
            .is_none()
    );

    let trigger = cx.debug_bounds("video-lut3d-interpolation-select").unwrap();
    cx.simulate_click(trigger.center(), Modifiers::default());
    draw(cx);
    let trilinear = cx
        .debug_bounds("settings-video-lut3d-interp-trilinear")
        .unwrap();
    cx.simulate_click(trilinear.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        assert_eq!(
            root.selected_config()
                .unwrap()
                .lut3d
                .as_ref()
                .map(|lut| lut.interpolation),
            Some(Lut3dInterpolation::Trilinear)
        );
    });
}

#[test]
fn sharpen_mode_and_denoise_mode_and_detelecine_controls_work() {
    let mut app = TestAppContext::single();
    let (root, cx) = open_video_filters_window(&mut app, all_available_filters(), |root| {
        let config = &mut root.file_queue.selected_file_mut().unwrap().config;
        config.video_filters.deinterlace = DeinterlaceMode::On;
    });

    let adaptive = cx
        .debug_bounds("settings-video-sharpen-mode-adaptive")
        .unwrap();
    cx.simulate_click(adaptive.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        assert_eq!(
            root.selected_config().unwrap().video_filters.sharpen_mode,
            SharpenMode::Adaptive
        );
    });

    let temporal = cx
        .debug_bounds("settings-video-denoise-mode-temporal")
        .unwrap();
    cx.simulate_click(temporal.center(), Modifiers::default());
    draw(cx);
    let high = cx.debug_bounds("settings-video-denoise-high").unwrap();
    cx.simulate_click(high.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        let vf = root.selected_config().unwrap().video_filters;
        assert_eq!(vf.denoise_mode, DenoiseMode::Temporal);
        assert_eq!(vf.denoise_strength, FilterStrength::High);
    });

    let detelecine = cx.debug_bounds("settings-video-detelecine-toggle").unwrap();
    cx.simulate_click(detelecine.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        let vf = root.selected_config().unwrap().video_filters;
        assert!(vf.detelecine_enabled);
        assert_eq!(vf.deinterlace, DeinterlaceMode::Off);
    });

    let deinterlace_on = cx.debug_bounds("settings-video-deinterlace-on").unwrap();
    cx.simulate_click(deinterlace_on.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        let vf = root.selected_config().unwrap().video_filters;
        assert_eq!(vf.deinterlace, DeinterlaceMode::On);
        assert!(!vf.detelecine_enabled);
    });
}

#[test]
fn deblock_lens_correction_speed_and_fades_update_config() {
    let mut app = TestAppContext::single();
    let (root, cx) = open_video_filters_window(&mut app, all_available_filters(), |_| {});

    for id in [
        "settings-video-filter-deblock-toggle",
        "settings-video-lens-correction-toggle",
        "settings-video-filter-speed-toggle",
        "settings-video-filter-fade-in-toggle",
        "settings-video-filter-fade-out-toggle",
    ] {
        let bounds = cx.debug_bounds(id).unwrap();
        cx.simulate_click(bounds.center(), Modifiers::default());
        draw(cx);
    }

    let k1_slider = cx
        .debug_bounds("settings-video-filter-lens-k1-slider")
        .unwrap();
    cx.simulate_click(k1_slider.center(), Modifiers::default());
    cx.simulate_keystrokes("right");
    draw(cx);

    let speed_slider = cx
        .debug_bounds("settings-video-filter-speed-slider")
        .unwrap();
    cx.simulate_click(speed_slider.center(), Modifiers::default());
    cx.simulate_keystrokes("right");
    draw(cx);

    root.read_with(cx, |root, _| {
        let config = root.selected_config().unwrap();
        assert!(config.video_filters.deblock.enabled);
        assert_eq!(config.video_filters.deblock.value, 25);
        assert!(config.video_filters.lens_correction.enabled);
        assert_eq!(config.video_filters.lens_correction.k1, 1);
        assert!(config.speed.enabled);
        assert_eq!(config.speed.value, 101);
        assert!(config.video_filters.fade_in_tenths.enabled);
        assert_eq!(config.video_filters.fade_in_tenths.value, 10);
        assert!(config.video_filters.fade_out_tenths.enabled);
        assert_eq!(config.video_filters.fade_out_tenths.value, 10);
    });
}

fn focused_aria_label(cx: &mut VisualTestContext) -> String {
    cx.update(|window, _| {
        let tree: serde_json::Value =
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let id = tree["gpui_focus"].as_str().unwrap();
        tree["nodes"][id]["aria"]["label"]
            .as_str()
            .unwrap()
            .to_string()
    })
}

fn seed_preview_session(root: &gpui::Entity<FrameRoot>, cx: &mut VisualTestContext) {
    root.update(cx, |root, cx| {
        let frame =
            crate::preview_engine::PreviewFrame::bgra(128, 72, 128 * 4, 0, vec![0; 128 * 72 * 4])
                .unwrap();
        root.preview_ui.static_fixture_file_id =
            root.file_queue.selected_file().map(|file| file.id.clone());
        root.preview_ui.render_image =
            Some(crate::preview_engine::render_image_from_frame(&frame).unwrap());
        root.preview_ui.rendered_presentation =
            crate::preview_engine::PreviewRenderPresentation::default();
        root.preview_ui.failed_runtime_key = None;
        root.preview_ui.runtime_error = None;
        cx.notify();
    });
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
    draw(cx);
    root.update(cx, |root, cx| {
        let settled = root.preview_ui.desired_runtime_key.clone();
        root.preview_ui.pending_runtime_key = None;
        root.preview_ui.runtime_key = settled.clone();
        root.preview_ui.rendered_runtime_key = settled;
        cx.notify();
    });
    draw(cx);
}

#[test]
fn delogo_preview_edit_mode_updates_readout_and_restores_focus() {
    let mut app = TestAppContext::single();
    let (root, cx) = open_video_filters_window(&mut app, all_available_filters(), |_| {});
    seed_preview_session(&root, cx);
    assert!(cx.debug_bounds("settings-video-delogo-region").is_some());

    let edit_button = cx.debug_bounds("settings-video-delogo-edit").unwrap();
    cx.simulate_click(edit_button.center(), Modifiers::default());
    draw(cx);

    root.read_with(cx, |root, _| {
        assert!(root.preview_ui.delogo_mode);
        assert!(!root.selected_config().unwrap().video_filters.delogo.enabled);
    });
    assert!(cx.debug_bounds("preview-delogo-toolbar").is_some());
    assert!(cx.debug_bounds("settings-video-delogo-region").is_some());
    assert_eq!(focused_aria_label(cx), "Cancel");

    seed_preview_session(&root, cx);
    assert!(cx.debug_bounds("preview-delogo-move-handle").is_some());

    let move_handle = cx.debug_bounds("preview-delogo-move-handle").unwrap();
    cx.simulate_click(move_handle.center(), Modifiers::default());
    draw(cx);
    cx.simulate_keystrokes("right");
    draw(cx);

    let nudged_x = root.read_with(cx, |root, _| {
        let draft_x = root.preview_ui.draft_delogo.unwrap().delogo.x;
        assert!(draft_x > 16);
        assert_eq!(root.selected_config().unwrap().video_filters.delogo.x, 16);
        draft_x
    });

    let cancel_button = cx.debug_bounds("preview-delogo-cancel").unwrap();
    cx.simulate_click(cancel_button.center(), Modifiers::default());
    draw(cx);

    root.read_with(cx, |root, _| {
        assert!(!root.preview_ui.delogo_mode);
        let delogo = root.selected_config().unwrap().video_filters.delogo;
        assert!(!delogo.enabled);
        assert_eq!(delogo.x, 16);
    });
    assert!(cx.debug_bounds("preview-delogo-toolbar").is_none());
    assert!(cx.debug_bounds("settings-video-delogo-region").is_some());
    assert_eq!(focused_aria_label(cx), "Edit in Preview");

    let edit_button = cx.debug_bounds("settings-video-delogo-edit").unwrap();
    cx.simulate_click(edit_button.center(), Modifiers::default());
    draw(cx);
    seed_preview_session(&root, cx);
    let move_handle = cx.debug_bounds("preview-delogo-move-handle").unwrap();
    cx.simulate_click(move_handle.center(), Modifiers::default());
    draw(cx);
    cx.simulate_keystrokes("right");
    draw(cx);

    let done_button = cx.debug_bounds("preview-delogo-done").unwrap();
    cx.simulate_click(done_button.center(), Modifiers::default());
    draw(cx);

    root.read_with(cx, |root, _| {
        assert!(!root.preview_ui.delogo_mode);
        let delogo = root.selected_config().unwrap().video_filters.delogo;
        assert!(delogo.enabled);
        assert_eq!(delogo.x, nudged_x);
    });
    assert!(cx.debug_bounds("settings-video-delogo-region").is_some());
    assert_eq!(focused_aria_label(cx), "Edit in Preview");
}

#[test]
fn speed_and_selectable_subtitle_conflict_surfaces_warnings_and_guards_speed() {
    let mut app = TestAppContext::single();
    let (root, cx) = open_video_filters_window(&mut app, all_available_filters(), |root| {
        root.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Subtitles);
        root.update_selected_config(|config| {
            config.selected_subtitle_tracks = vec![2];
            true
        });
    });

    assert!(
        cx.debug_bounds("settings-video-speed-subtitle-warning")
            .is_some()
    );
    let speed_toggle = cx
        .debug_bounds("settings-video-filter-speed-toggle")
        .unwrap();
    cx.simulate_click(speed_toggle.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        assert!(
            !root.selected_config().unwrap().speed.enabled,
            "Speed must stay disabled while selectable subtitles are selected"
        );
    });
    assert!(cx.debug_bounds("settings-subtitle-speed-warning").is_none());

    root.update(cx, |root, cx| {
        root.update_selected_config(|config| {
            config.speed.enabled = true;
            config.speed.value = 125;
            true
        });
        cx.notify();
    });
    draw(cx);
    assert!(
        cx.debug_bounds("settings-video-speed-subtitle-warning")
            .is_some()
    );
    assert!(cx.debug_bounds("settings-subtitle-speed-warning").is_some());

    let speed_toggle = cx
        .debug_bounds("settings-video-filter-speed-toggle")
        .unwrap();
    cx.simulate_click(speed_toggle.center(), Modifiers::default());
    draw(cx);
    root.read_with(cx, |root, _| {
        assert!(
            !root.selected_config().unwrap().speed.enabled,
            "Active conflicting speed must remain disableable"
        );
    });
    assert!(cx.debug_bounds("settings-subtitle-speed-warning").is_none());

    root.update(cx, |root, cx| {
        root.update_selected_config(|config| {
            config.selected_subtitle_tracks.clear();
            config.subtitle_burn_path = Some("/tmp/burn.srt".into());
            config.speed.enabled = true;
            config.speed.value = 125;
            true
        });
        cx.notify();
    });
    draw(cx);
    assert!(
        cx.debug_bounds("settings-video-speed-subtitle-warning")
            .is_none(),
        "Burn-in subtitles work with Speed and must not trigger selectable subtitle warning"
    );
}

#[test]
fn video_filter_subcontrols_stay_indented_within_panel_width() {
    let mut app = TestAppContext::single();
    let (_, cx) = open_video_filters_window(&mut app, all_available_filters(), |root| {
        let config = &mut root.file_queue.selected_file_mut().unwrap().config;
        config.video_filters.delogo.enabled = true;
    });
    cx.simulate_resize(size(px(1200.0), px(4000.0)));
    draw(cx);

    let row_ids = [
        "settings-video-filter-brightness-toggle",
        "settings-video-filter-brightness-slider",
        "settings-video-filter-brightness-reset",
        "settings-video-filter-contrast-toggle",
    ];
    let bounds = row_ids.map(|id| cx.debug_bounds(id).unwrap());
    for _ in 0..2 {
        cx.simulate_click(bounds[0].center(), Modifiers::default());
        draw(cx);
        assert_eq!(row_ids.map(|id| cx.debug_bounds(id).unwrap()), bounds);
    }

    let panel_bounds = cx.debug_bounds("settings-panel-body").unwrap();
    for (parent_id, children) in [
        (
            "settings-video-lut3d-toggle",
            &[
                "settings-video-lut3d-choose",
                "video-lut3d-interpolation-select",
            ][..],
        ),
        (
            "settings-video-filter-sharpen-toggle",
            &["video-sharpen-mode-select"][..],
        ),
        (
            "settings-video-denoise-toggle",
            &["video-denoise-mode-select", "video-denoise-control-select"][..],
        ),
        (
            "settings-video-lens-correction-toggle",
            &[
                "settings-video-filter-lens-k1-slider",
                "settings-video-filter-lens-k2-slider",
            ][..],
        ),
        (
            "settings-video-delogo-toggle",
            &["settings-video-delogo-region", "settings-video-delogo-edit"][..],
        ),
    ] {
        let parent = cx.debug_bounds(parent_id).unwrap();
        let mut previous_bottom = parent.bottom();
        for child_id in children {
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
                child.top() >= previous_bottom,
                "{child_id} overlaps preceding row under {parent_id}: child={child:?}, prev_bottom={previous_bottom:?}"
            );
            previous_bottom = child.bottom();
        }
    }
}
