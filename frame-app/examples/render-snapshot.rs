//! Captures a settled native fixture without advancing asynchronous media work.
//! Set `FRAME_GPUI_VISUAL_FIXTURE`, `FRAME_VISUAL_THEME` and `FRAME_GPUI_UI_SCALE`.
//! Set `FRAME_VISUAL_DRAG_DROP=1` to capture the native file-drop target over any fixture.
//! Set `FRAME_VISUAL_CLICK_LABEL` to click a control by its accessibility label.
//! `FRAME_VISUAL_CLICK_LABEL_HEX` accepts its UTF-8 bytes in ASCII hexadecimal to
//! avoid Unicode normalization by the host process launcher.
//! Pass the destination PNG path as the first argument.
//! Build with `--features gpui_platform/test-support` for native GPU readback.

use frame_app::{
    app::{FrameRoot, frame_window_options, init_snapshot_app},
    assets::{self, FrameAssets},
    visual_fixture_from_env_value,
};
use gpui::{
    AppContext, Bounds, ExternalPaths, FileDropEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, point, px, size,
};

fn main() {
    let output = std::env::args()
        .nth(1)
        .expect("pass the destination PNG path");
    let fixture = std::env::var("FRAME_GPUI_VISUAL_FIXTURE").expect("set a visual fixture");
    assert!(
        visual_fixture_from_env_value(Some(&fixture)).is_some(),
        "unknown fixture"
    );

    let application = gpui_platform::application();
    // A snapshot must never become the foreground application, even if AppKit
    // receives an unexpected focus request. This policy is local to this process.
    #[cfg(target_os = "macos")]
    let application = application.with_activation_policy(gpui::MacActivationPolicy::Prohibited);
    application.with_assets(FrameAssets).run(move |cx| {
        assets::load_frame_fonts(cx).expect("load fixture fonts");
        init_snapshot_app(cx, "Frame visual snapshot");
        cx.set_reduce_motion(true);
        if fixture == "preview-anamorphic-overlay" {
            let path = std::path::PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/resources/app-icons/64x64.png"
            ));
            let resource = gpui::Resource::Path(path.into());
            let (image, _) = cx.fetch_asset::<gpui::ImgResourceLoader>(&resource);
            cx.spawn(async move |cx| {
                image
                    .await
                    .expect("load the anamorphic fixture logo before capture");
                cx.update(|cx| capture_fixture(output, cx));
            })
            .detach();
        } else {
            capture_fixture(output, cx);
        }
    });
}

fn capture_fixture(output: String, cx: &mut gpui::App) {
    let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
    let mut options = frame_window_options(bounds);
    options.show = false;
    options.focus = false;
    let locale = match std::env::var("FRAME_VISUAL_LANGUAGE").as_deref() {
        Ok("ru") => frame_app::appearance::Locale::Russian,
        Ok("en") | Err(_) => frame_app::appearance::Locale::English,
        Ok(other) => panic!("unsupported fixture language: {other}"),
    };
    let handle = cx
        .open_window(options, |_, cx| cx.new(|_| FrameRoot::new_snapshot(locale)))
        .expect("open fixture window");
    cx.defer(move |cx| {
        cx.update_window(handle.into(), |_, window, cx| {
            let click_label = fixture_click_label();
            window.set_a11y_forced(click_label.is_some());
            // Keep physical pointer position from changing group-hover styles.
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: point(px(-1000.0), px(-1000.0)),
                    ..Default::default()
                }),
                cx,
            );
            if std::env::var("FRAME_VISUAL_DRAG_DROP").as_deref() == Ok("1") {
                window.draw(cx).clear(cx);
                window.dispatch_event(
                    PlatformInput::FileDrop(FileDropEvent::Entered {
                        position: point(px(600.0), px(400.0)),
                        paths: ExternalPaths(
                            std::iter::once("/tmp/visual-drop.mp4".into()).collect(),
                        ),
                    }),
                    cx,
                );
            }
            // Resolve layout and focus synchronously, without advancing timers.
            for _ in 0..3 {
                window.refresh();
                window.draw(cx).clear(cx);
            }
            if let Some(label) = click_label {
                click_label_control(window, cx, &label);
                for _ in 0..3 {
                    window.refresh();
                    window.draw(cx).clear(cx);
                }
            }
            window
                .render_to_image()
                .expect("render fixture")
                .save(&output)
                .expect("save PNG");
        })
        .expect("draw fixture");
        cx.quit();
    });
}

fn click_label_control(window: &mut gpui::Window, cx: &mut gpui::App, label: &str) {
    let node = window
        .a11y_tree()
        .and_then(|tree| {
            tree.nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .map(|(id, _)| *id)
        })
        .unwrap_or_else(|| {
            panic!("click label {label:?} must identify a rendered accessibility node")
        });
    let position = window
        .a11y_node_bounds(node)
        .expect("click target must have bounds")
        .center();
    window.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        }),
        cx,
    );
    window.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        }),
        cx,
    );
}

fn fixture_click_label() -> Option<String> {
    if let Ok(hex) = std::env::var("FRAME_VISUAL_CLICK_LABEL_HEX") {
        assert!(
            hex.is_ascii() && hex.len().is_multiple_of(2),
            "invalid hex label"
        );
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("invalid hex label"))
            .collect::<Vec<_>>();
        return Some(String::from_utf8(bytes).expect("click label must be UTF-8"));
    }
    std::env::var("FRAME_VISUAL_CLICK_LABEL").ok()
}
