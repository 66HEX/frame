use crate::app::input::constants::{FRAME_TEXT_INPUT_CONTEXT, FRAME_TIMECODE_INPUT_CONTEXT};
use crate::app::layout::{WINDOW_MIN_HEIGHT, WINDOW_MIN_WIDTH};
use crate::app::root::FrameRoot;
use crate::app::{
    DecreaseUiScale, IncreaseUiScale, Quit, ResetUiScale, TextInputBackspace, TextInputCancel,
    TextInputCommit, TextInputCopy, TextInputCut, TextInputDelete, TextInputEnd, TextInputHome,
    TextInputLeft, TextInputPaste, TextInputRight, TextInputSelectAll, TextInputSelectLeft,
    TextInputSelectRight,
};
use crate::app_info::{FRAME_APP_ID, FRAME_APP_NAME};
use crate::i18n::{Locale, Message};
use gpui::prelude::*;
use gpui::{
    App, Bounds, KeyBinding, Menu, MenuItem, Pixels, SharedString, TextRenderingMode,
    TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions, point, px, size,
};

pub fn init_app(cx: &mut App, name: impl Into<SharedString>) {
    init_app_inner(cx, name, true);
}

/// Initialize the native rendering harness without activating the app.
#[doc(hidden)]
pub fn init_snapshot_app(cx: &mut App, name: impl Into<SharedString>) {
    init_app_inner(cx, name, false);
}

fn init_app_inner(cx: &mut App, name: impl Into<SharedString>, activate: bool) {
    cx.set_prompt_builder(super::prompts::render_prompt);
    #[cfg(not(test))]
    super::system_motion::observe(cx);
    if activate {
        cx.activate(true);
    }
    // Tailwind's `antialiased` is a macOS font-smoothing override. Apply it once
    // for all text, including custom-painted inputs and deferred popovers.
    cx.set_text_rendering_mode(if cfg!(target_os = "macos") {
        TextRenderingMode::Antialiased
    } else {
        TextRenderingMode::PlatformDefault
    });
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new(
            "backspace",
            TextInputBackspace,
            Some(FRAME_TEXT_INPUT_CONTEXT),
        ),
        KeyBinding::new("delete", TextInputDelete, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("left", TextInputLeft, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("right", TextInputRight, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new(
            "shift-left",
            TextInputSelectLeft,
            Some(FRAME_TEXT_INPUT_CONTEXT),
        ),
        KeyBinding::new(
            "shift-right",
            TextInputSelectRight,
            Some(FRAME_TEXT_INPUT_CONTEXT),
        ),
        KeyBinding::new("home", TextInputHome, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("end", TextInputEnd, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("cmd-left", TextInputHome, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("cmd-right", TextInputEnd, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("cmd-a", TextInputSelectAll, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("cmd-c", TextInputCopy, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("cmd-x", TextInputCut, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("cmd-v", TextInputPaste, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("enter", TextInputCommit, Some(FRAME_TIMECODE_INPUT_CONTEXT)),
        KeyBinding::new(
            "escape",
            TextInputCancel,
            Some(FRAME_TIMECODE_INPUT_CONTEXT),
        ),
        KeyBinding::new("secondary-=", IncreaseUiScale, None),
        KeyBinding::new("secondary-+", IncreaseUiScale, None),
        KeyBinding::new("secondary-shift-=", IncreaseUiScale, None),
        KeyBinding::new("secondary--", DecreaseUiScale, None),
        KeyBinding::new("secondary-0", ResetUiScale, None),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-a", TextInputSelectAll, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("ctrl-c", TextInputCopy, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("ctrl-x", TextInputCut, Some(FRAME_TEXT_INPUT_CONTEXT)),
        KeyBinding::new("ctrl-v", TextInputPaste, Some(FRAME_TEXT_INPUT_CONTEXT)),
    ]);
    if activate {
        let name = name.into();
        set_native_menus(cx, name.clone(), Locale::English);
        cx.set_global(NativeMenuState {
            name,
            locale: Locale::English,
        });
    }
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

// A hidden snapshot has no native menu state and cannot mutate application menus.
struct NativeMenuState {
    name: SharedString,
    locale: Locale,
}
impl gpui::Global for NativeMenuState {}

fn set_native_menus(cx: &App, name: SharedString, locale: Locale) {
    cx.set_menus(vec![Menu {
        name,
        items: vec![MenuItem::action(locale.text(Message::NativeQuit), Quit)],
        disabled: false,
    }]);
}

pub(super) fn sync_native_menu_language(cx: &mut App, locale: Locale) {
    let Some(state) = cx.try_global::<NativeMenuState>() else {
        return;
    };
    if state.locale == locale {
        return;
    }
    let name = state.name.clone();
    set_native_menus(cx, name.clone(), locale);
    cx.set_global(NativeMenuState { name, locale });
}

/// Initializes Frame before opening its main application window.
///
/// # Panics
/// Panics when GPUI cannot create the main window.
pub fn launch_frame_app(cx: &mut App) {
    launch_with_window(cx, open_frame_window);
}

fn launch_with_window(cx: &mut App, open: impl FnOnce(&mut App)) {
    // GPUI synchronously draws the first frame during open_window. Register
    // the native menu state before rendering so it resolves the loaded locale
    // on that first frame instead of waiting for a later redraw.
    init_app(cx, FRAME_APP_NAME);
    open(cx);
}

/// Opens Frame's main application window.
///
/// # Panics
///
/// Panics when GPUI cannot create the main window.
pub fn open_frame_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT)), cx);
    cx.open_window(frame_window_options(bounds), |_, cx| {
        cx.new(|cx| {
            let mut root = FrameRoot::new_with_platform_persistence();
            root.initialize_workspace(cx);
            root.load_runtime_capabilities(cx);
            root.startup_update_check(cx);
            root
        })
    })
    .expect("failed to open Frame GPUI window");
}

#[must_use]
pub fn frame_window_options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Frame".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(
                px(crate::TITLEBAR_MACOS_NATIVE_TRAFFIC_LIGHT_X),
                px(crate::TITLEBAR_MACOS_NATIVE_TRAFFIC_LIGHT_Y),
            )),
        }),
        window_min_size: Some(size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT))),
        window_decorations: Some(WindowDecorations::Client),
        // Frame handles titlebar gestures itself. AppKit's automatic dragging would
        // otherwise move the window even when a toolbar control consumes the press.
        is_movable: !cfg!(target_os = "macos"),
        app_owns_titlebar_drag: true,
        client_side_frame: None,
        app_id: Some(FRAME_APP_ID.to_owned()),
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        icon: frame_window_icon(),
        ..Default::default()
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn frame_window_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    use std::{io::Cursor, sync::LazyLock};

    static APP_ICON: LazyLock<Option<std::sync::Arc<image::RgbaImage>>> = LazyLock::new(|| {
        const BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app_icon.png"));
        image::ImageReader::new(Cursor::new(BYTES))
            .with_guessed_format()
            .ok()?
            .decode()
            .ok()
            .map(image::DynamicImage::into_rgba8)
            .map(std::sync::Arc::new)
    });

    APP_ICON.as_ref().cloned()
}

#[cfg(test)]
mod ui_scale_keybinding_tests {
    use gpui::Keystroke;

    #[test]
    fn primary_modifier_ui_scale_bindings_use_valid_gpui_syntax() {
        for binding in [
            "secondary-=",
            "secondary-+",
            "secondary-shift-=",
            "secondary--",
            "secondary-0",
        ] {
            assert!(
                Keystroke::parse(binding).is_ok(),
                "{binding} should be a valid GPUI keystroke"
            );
        }
    }

    #[test]
    fn secondary_uses_the_native_primary_modifier() {
        let keystroke = Keystroke::parse("secondary-0").expect("binding should parse");

        #[cfg(target_os = "macos")]
        assert!(keystroke.modifiers.platform && !keystroke.modifiers.control);

        #[cfg(not(target_os = "macos"))]
        assert!(keystroke.modifiers.control && !keystroke.modifiers.platform);
    }
}

#[cfg(all(test, feature = "localization-preview"))]
mod tests {
    use super::*;
    use crate::appearance::Language;
    use gpui::TestAppContext;

    #[test]
    fn initial_window_draw_synchronizes_the_native_menu_locale() {
        for language in [Language::Fixed(Locale::Russian), Language::System] {
            let app = TestAppContext::single();
            app.update(|cx| {
                launch_with_window(cx, |cx| {
                    assert_eq!(cx.global::<NativeMenuState>().locale, Locale::English);
                    let mut options = frame_window_options(Bounds::centered(
                        None,
                        size(px(WINDOW_MIN_WIDTH), px(WINDOW_MIN_HEIGHT)),
                        cx,
                    ));
                    options.show = false;
                    options.focus = false;
                    let mut root = FrameRoot::new_snapshot(Locale::English);
                    root.appearance.language = language;
                    cx.open_window(options, |_, cx| cx.new(|_| root))
                        .expect("open headless startup fixture");
                    // open_window has drawn the first frame already; no later
                    // refresh, persisted user settings, or OS menu is required.
                    assert_eq!(cx.global::<NativeMenuState>().locale, language.locale());
                });
            });
        }
    }
}
