use super::*;
use crate::preview::Point as PreviewPoint;
use crate::settings::{CropSettings, DelogoConfig, LensCorrectionConfig, ProcessingMode};

fn root_with_delogo_video() -> FrameRoot {
    let mut root = FrameRoot::new_snapshot(crate::appearance::Locale::English);
    seed_ready_video(&mut root, "video", "/tmp/one.mp4");
    root.available_filters.delogo = true;
    root
}

#[test]
fn delogo_mode_runtime_request_suppresses_delogo_while_preserving_crop_and_geometry() {
    let mut root = root_with_delogo_video();
    root.update_selected_config(|config| {
        config.rotation = "90".to_string();
        config.flip_horizontal = true;
        config.crop = Some(CropSettings {
            enabled: true,
            x: 100,
            y: 80,
            width: 800,
            height: 600,
            source_width: Some(1080),
            source_height: Some(1920),
            aspect_ratio: None,
        });
        config.video_filters.lens_correction = LensCorrectionConfig {
            enabled: true,
            k1: 12,
            k2: -4,
        };
        config.video_filters.delogo = DelogoConfig {
            enabled: true,
            x: 40,
            y: 30,
            width: 120,
            height: 60,
        };
        true
    });

    let entry = root.selected_source_metadata_entry();
    let normal_request = root.selected_preview_runtime_request(&entry).unwrap();
    assert!(!normal_request.key.edit_delogo);
    assert!(
        normal_request
            .config
            .conversion_config
            .video_filters
            .delogo
            .enabled
    );
    assert!(normal_request.config.conversion_config.crop.is_some());

    assert!(root.toggle_selected_delogo_mode());
    assert!(root.preview_ui.delogo_mode);
    let draft = root.preview_ui.draft_delogo.expect("delogo draft");
    assert_eq!((draft.frame_width, draft.frame_height), (800, 600));

    let edit_request = root.selected_preview_runtime_request(&entry).unwrap();
    assert!(edit_request.key.edit_delogo);
    assert!(
        !edit_request
            .config
            .conversion_config
            .video_filters
            .delogo
            .enabled,
        "delogo must be suppressed while editing in preview"
    );
    assert!(
        edit_request.config.conversion_config.crop.is_some(),
        "crop must stay active so post-crop delogo coordinates match the preview frame"
    );
    assert_eq!(edit_request.config.conversion_config.rotation, "90");
    assert!(edit_request.config.conversion_config.flip_horizontal);
    assert_eq!(
        edit_request
            .config
            .conversion_config
            .video_filters
            .lens_correction
            .k1,
        12
    );
}

#[test]
fn delogo_mode_is_mutually_exclusive_and_exits_on_unsupported_source_or_file_switch() {
    let mut root = root_with_overlay();
    root.available_filters.delogo = true;
    assert!(root.preview_ui.overlay.overlay_mode());

    assert!(root.toggle_selected_delogo_mode());
    assert!(root.preview_ui.delogo_mode);
    assert!(!root.preview_ui.overlay.overlay_mode());
    assert!(!root.preview_ui.crop_mode);

    assert!(root.toggle_selected_crop_mode());
    assert!(root.preview_ui.crop_mode);
    assert!(!root.preview_ui.delogo_mode);

    assert!(root.enter_delogo_preview_mode());
    assert!(root.preview_ui.delogo_mode);
    assert!(!root.preview_ui.crop_mode);

    assert!(root.set_selected_overlay_mode(true));
    assert!(root.preview_ui.overlay.overlay_mode());
    assert!(!root.preview_ui.delogo_mode);

    assert!(root.enter_delogo_preview_mode());
    root.available_filters.delogo = false;
    let metadata = root.selected_source_metadata();
    let config = root.selected_config().cloned().unwrap();
    root.sync_preview_delogo_for_selection(Some("video"), metadata.as_ref(), &config);
    assert!(!root.preview_ui.delogo_mode);
    assert!(!root.enter_delogo_preview_mode());

    root.available_filters.delogo = true;
    assert!(root.enter_delogo_preview_mode());
    root.update_selected_config(|config| {
        crate::settings::apply_processing_mode(config, None, ProcessingMode::Copy)
    });
    assert!(!root.preview_ui.delogo_mode);
    assert!(!root.enter_delogo_preview_mode());

    root.update_selected_config(|config| {
        crate::settings::apply_processing_mode(config, None, ProcessingMode::Reencode)
    });
    assert!(root.enter_delogo_preview_mode());
    seed_ready_video(&mut root, "second", "/tmp/two.mp4");
    assert!(root.file_queue.select_existing_file("second"));
    let second_metadata = root.selected_source_metadata();
    let second_config = root.selected_config().cloned().unwrap();
    root.sync_preview_delogo_for_selection(
        Some("second"),
        second_metadata.as_ref(),
        &second_config,
    );
    assert!(!root.preview_ui.delogo_mode);

    root.file_queue
        .add_file(FileItem::from_path("audio", "/tmp/song.mp3", 1));
    root.source_metadata.mark_ready(
        "audio".to_string(),
        SourceMetadata {
            media_kind: Some(SourceKind::Audio),
            duration: Some("30.0".to_string()),
            ..SourceMetadata::default()
        },
    );
    assert!(root.file_queue.select_existing_file("audio"));
    assert!(!root.enter_delogo_preview_mode());
}

#[test]
fn delogo_drag_and_keyboard_clamp_to_post_crop_border_invariant_until_done() {
    let mut root = root_with_delogo_video();
    let initial = DelogoConfig {
        enabled: false,
        x: 50,
        y: 40,
        width: 100,
        height: 60,
    };
    root.update_selected_config(|config| {
        config.crop = Some(CropSettings {
            enabled: true,
            x: 200,
            y: 100,
            width: 800,
            height: 400,
            source_width: Some(1920),
            source_height: Some(1080),
            aspect_ratio: None,
        });
        config.video_filters.delogo = initial;
        true
    });

    assert!(root.enter_delogo_preview_mode());

    assert!(!root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: 0.5, y: 0.5 }));
    assert!(root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: -0.5, y: -0.5 }));
    assert!(root.end_preview_delogo_drag());
    let top_left = root.preview_ui.draft_delogo.unwrap().delogo;
    assert_eq!(top_left.x, 1);
    assert_eq!(top_left.y, 1);
    assert_eq!((top_left.width, top_left.height), (100, 60));

    assert!(!root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: 0.0, y: 0.0 }));
    assert!(root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: 2.0, y: 2.0 }));
    assert!(root.end_preview_delogo_drag());
    let bottom_right = root.preview_ui.draft_delogo.unwrap().delogo;
    assert_eq!(bottom_right.x + bottom_right.width, 799);
    assert_eq!(bottom_right.y + bottom_right.height, 399);
    assert_eq!((bottom_right.width, bottom_right.height), (100, 60));

    assert!(
        !root.apply_preview_delogo_drag(DragHandle::NorthWest, PreviewPoint { x: 0.9, y: 0.9 })
    );
    assert!(
        root.apply_preview_delogo_drag(DragHandle::NorthWest, PreviewPoint { x: -0.5, y: -0.5 })
    );
    assert!(root.end_preview_delogo_drag());
    let stretched = root.preview_ui.draft_delogo.unwrap().delogo;
    assert_eq!(stretched.x, 1);
    assert_eq!(stretched.y, 1);
    assert_eq!(stretched.x + stretched.width, 799);
    assert_eq!(stretched.y + stretched.height, 399);

    assert!(!root.apply_preview_delogo_drag(DragHandle::West, PreviewPoint { x: 0.0, y: 0.5 }));
    assert!(root.apply_preview_delogo_drag(DragHandle::West, PreviewPoint { x: 0.5, y: 0.5 }));
    assert!(root.end_preview_delogo_drag());
    let narrowed = root.preview_ui.draft_delogo.unwrap().delogo;
    assert_eq!(narrowed.x, 401);
    assert_eq!(narrowed.x + narrowed.width, 799);

    assert!(root.adjust_preview_delogo_from_keyboard(DragHandle::West, "right", true));
    let nudged = root.preview_ui.draft_delogo.unwrap().delogo;
    assert!(nudged.x > 401);
    assert_eq!(nudged.x + nudged.width, 799);

    assert_eq!(
        root.selected_config().unwrap().video_filters.delogo,
        initial
    );

    assert!(root.apply_selected_delogo());
    assert!(!root.preview_ui.delogo_mode);
    assert!(root.preview_ui.draft_delogo.is_none());
    let committed = root.selected_config().unwrap().video_filters.delogo;
    assert!(committed.enabled);
    assert_eq!(committed.x, nudged.x);
    assert_eq!(committed.y, nudged.y);
    assert_eq!(committed.width, nudged.width);
    assert_eq!(committed.height, nudged.height);
}

#[test]
fn cancel_delogo_preview_mode_discards_draft_without_mutating_config() {
    let mut root = root_with_delogo_video();
    let initial = DelogoConfig {
        enabled: false,
        x: 30,
        y: 20,
        width: 80,
        height: 40,
    };
    root.update_selected_config(|config| {
        config.video_filters.delogo = initial;
        true
    });

    assert!(root.enter_delogo_preview_mode());
    assert!(!root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: 0.2, y: 0.2 }));
    assert!(root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: 0.7, y: 0.7 }));
    assert!(root.end_preview_delogo_drag());
    assert_ne!(root.preview_ui.draft_delogo.unwrap().delogo.x, initial.x);

    assert!(root.cancel_delogo_preview_mode());
    assert!(!root.preview_ui.delogo_mode);
    assert!(root.preview_ui.draft_delogo.is_none());
    assert_eq!(
        root.selected_config().unwrap().video_filters.delogo,
        initial
    );
}

#[test]
fn pending_delogo_source_blocks_drag_and_keyboard_until_matching_frame() {
    let mut root = root_with_delogo_video();
    assert!(root.enter_delogo_preview_mode());
    let entry = root.selected_source_metadata_entry();
    let editing = root.selected_preview_runtime_request(&entry).unwrap();
    let mut stale = editing.key.clone();
    stale.edit_delogo = false;
    root.preview_ui.render_image = root_with_preview_canvas_media(128, 128)
        .preview_ui
        .render_image
        .clone();
    root.preview_ui.rendered_runtime_key = Some(stale);
    root.preview_ui.desired_runtime_key = Some(editing.key.clone());
    root.preview_ui.pending_runtime_key = Some(editing.key.clone());

    let before = root.preview_ui.draft_delogo.unwrap().delogo;
    assert!(!root.preview_delogo_render_state().frame_ready);
    assert!(!root.apply_preview_delogo_drag(DragHandle::Move, PreviewPoint { x: 0.4, y: 0.4 }));
    assert!(!root.adjust_preview_delogo_from_keyboard(DragHandle::Move, "right", false));
    assert_eq!(root.preview_ui.draft_delogo.unwrap().delogo, before);

    root.preview_ui.rendered_runtime_key = Some(editing.key);
    assert!(root.preview_delogo_render_state().frame_ready);
    assert!(root.adjust_preview_delogo_from_keyboard(DragHandle::Move, "right", false));
    assert!(root.preview_ui.draft_delogo.unwrap().delogo.x > before.x);
}

#[test]
fn delogo_toolbar_keeps_constant_width_and_hides_transport_controls() {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    fn draw_frame(cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let mut app = TestAppContext::single();
    let (root, cx) = app.add_window_view(|window, cx| {
        crate::app::init_app(cx, "Delogo toolbar stability test");
        window.activate();
        window.set_a11y_forced(true);
        let mut root = root_with_delogo_video();
        let frame = PreviewFrame::bgra(128, 72, 128 * 4, 0, vec![0; 128 * 72 * 4]).unwrap();
        root.preview_ui.static_fixture_file_id = Some("video".to_string());
        root.preview_ui.render_image = Some(render_image_from_frame(&frame).unwrap());
        root.preview_ui.rendered_presentation = PreviewRenderPresentation::default();
        root
    });
    cx.simulate_resize(size(px(1400.0), px(900.0)));
    draw_frame(cx);

    let viewport = cx.debug_bounds("preview-viewport").unwrap();
    cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
    cx.executor().advance_clock(Duration::from_millis(350));
    draw_frame(cx);
    assert!(cx.debug_bounds("preview-transport-capsule").is_some());
    assert!(cx.debug_bounds("preview-playback-toggle").is_some());
    assert!(cx.debug_bounds("preview-trim-trigger").is_some());

    root.update(cx, |root, cx| {
        assert!(root.enter_delogo_preview_mode());
        cx.notify();
    });
    // Single immediate draw without reduced motion: transport must vanish on frame 0.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("preview-transport-capsule").is_none());
    assert!(cx.debug_bounds("preview-transport").is_none());
    assert!(cx.debug_bounds("preview-playback-toggle").is_none());
    assert!(cx.debug_bounds("preview-trim-trigger").is_none());
    assert!(cx.debug_bounds("preview-trim-panel").is_none());

    let mut expected_width = None;
    for (width, height, x, y) in [
        (12, 12, 8, 8),
        (149, 146, 690, 316),
        (1920, 1080, 1000, 1000),
        (9999, 9999, 9999, 9999),
    ] {
        root.update(cx, |root, cx| {
            let draft = root.preview_ui.draft_delogo.as_mut().unwrap();
            draft.delogo = DelogoConfig {
                enabled: true,
                x,
                y,
                width,
                height,
            };
            cx.notify();
        });
        draw_frame(cx);

        let toolbar = cx.debug_bounds("preview-delogo-toolbar").unwrap();
        assert_delogo_toolbar_frame_bounds(
            cx,
            &toolbar,
            (width, height, x, y),
            &mut expected_width,
        );
    }
    let cancel = cx.debug_bounds("preview-delogo-cancel").unwrap();
    let done = cx.debug_bounds("preview-delogo-done").unwrap();
    let button_gap = done.left() - cancel.right();
    assert!(
        button_gap >= px(2.0) && button_gap <= px(5.0),
        "expected compact crop-matching gap (~4px) between Cancel and Done, got {button_gap:?}"
    );

    root.update(cx, |root, cx| {
        assert!(root.cancel_delogo_preview_mode());
        cx.notify();
    });
    cx.simulate_mouse_move(viewport.center(), None, Modifiers::default());
    cx.executor().advance_clock(Duration::from_millis(350));
    draw_frame(cx);
    assert!(cx.debug_bounds("preview-delogo-toolbar").is_none());
    assert!(cx.debug_bounds("preview-transport-capsule").is_some());
}

fn assert_delogo_toolbar_frame_bounds(
    cx: &mut gpui::VisualTestContext,
    toolbar: &gpui::Bounds<gpui::Pixels>,
    rect: (u32, u32, u32, u32),
    expected_width: &mut Option<gpui::Pixels>,
) {
    let (width, height, x, y) = rect;
    let readout = cx.debug_bounds("preview-delogo-readout").unwrap();
    let readout_text = cx.debug_bounds("preview-delogo-readout-text").unwrap();
    assert!(
        toolbar.size.height <= px(48.0),
        "toolbar wrapped onto multiple rows at {width}x{height} ({x}, {y}): {toolbar:?}"
    );
    assert!(
        readout_text.size.height <= px(28.0),
        "readout wrapped at {width}x{height} ({x}, {y}): {readout_text:?}"
    );
    assert!(
        readout_text.size.width <= readout.size.width + px(0.5)
            && readout_text.left() >= readout.left() - px(0.5)
            && readout_text.right() <= readout.right() + px(0.5),
        "readout overflowed container at {width}x{height} ({x}, {y}): text={readout_text:?} slot={readout:?}"
    );
    if let Some(first_width) = *expected_width {
        assert!(
            (toolbar.size.width - first_width).abs() <= px(0.01),
            "toolbar width jittered for {width}x{height} ({x}, {y}): got {:?}, expected {first_width:?}",
            toolbar.size.width
        );
    } else {
        *expected_width = Some(toolbar.size.width);
    }
}
