use crate::VisualFixture;
use crate::app::{FrameRoot, SettingsSubtitleMode};
use crate::appearance::{ColorTheme, ScalePreset};
use crate::settings::ProcessingMode;
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

struct SelectCase {
    fixture: VisualFixture,
    trigger: &'static str,
    panel: &'static str,
}

const SELECTS: &[SelectCase] = &[
    SelectCase {
        fixture: VisualFixture::AppSettings,
        trigger: "app-settings-theme",
        panel: "app-settings-theme-options",
    },
    SelectCase {
        fixture: VisualFixture::AppSettings,
        trigger: "app-settings-ui-scale",
        panel: "app-settings-ui-scale-options",
    },
    SelectCase {
        fixture: VisualFixture::SettingsSubtitles,
        trigger: "settings-subtitle-font-select",
        panel: "settings-subtitle-font-options",
    },
    SelectCase {
        fixture: VisualFixture::SettingsSubtitles,
        trigger: "settings-subtitle-font-size-select",
        panel: "settings-subtitle-font-size-options",
    },
    SelectCase {
        fixture: VisualFixture::PreviewCropCustom,
        trigger: "preview-crop-ratio",
        panel: "crop-options-panel",
    },
    SelectCase {
        fixture: VisualFixture::PreviewCropCustom,
        trigger: "crop-units",
        panel: "crop-units-panel",
    },
    #[cfg(feature = "localization-preview")]
    SelectCase {
        fixture: VisualFixture::AppSettings,
        trigger: "app-settings-language",
        panel: "app-settings-language-options",
    },
];

const OUTPUT_SELECTS: [SelectCase; 4] = [
    SelectCase {
        fixture: VisualFixture::SettingsOutput,
        trigger: "container-select",
        panel: "container-select-options",
    },
    SelectCase {
        fixture: VisualFixture::SettingsVideo,
        trigger: "video-encoder-select",
        panel: "video-encoder-select-options",
    },
    SelectCase {
        fixture: VisualFixture::SettingsVideo,
        trigger: "video-pixel-format-select",
        panel: "video-pixel-format-select-options",
    },
    SelectCase {
        fixture: VisualFixture::SettingsAudio,
        trigger: "audio-codec-select",
        panel: "audio-codec-select-options",
    },
];

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    let bounds = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    draw(cx);
}

fn press(cx: &mut VisualTestContext, key: &str) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse(key).unwrap(),
    });
    draw(cx);
}

#[test]
fn encoder_select_applies_explicit_software_fallback_with_pointer_and_keyboard() {
    use crate::capabilities::{
        EncoderInventory, HardwareCapabilities, HardwareEncoder, HardwareProbePolicy,
        HardwareProbeReport, HardwareReason, HardwareStatus,
    };
    for (keyboard, viewport) in [
        (false, size(px(1200.0), px(800.0))),
        (true, size(px(1200.0), px(800.0))),
        (false, size(px(1800.0), px(1800.0))),
        (true, size(px(1800.0), px(1800.0))),
    ] {
        let mut app = TestAppContext::single();
        let case = &OUTPUT_SELECTS[1];
        let (root, cx) = select_window(&mut app, case, ColorTheme::Dark, ScalePreset::Percent100);
        cx.simulate_resize(viewport);
        root.update(cx, |root, cx| {
            root.available_encoders.h264_videotoolbox = true;
            root.runtime_capabilities_loading = false;
            root.hardware_capabilities = HardwareCapabilities {
                inventory: EncoderInventory::Complete,
                reports: [false, true]
                    .map(|allow| HardwareProbeReport {
                        policy: HardwareProbePolicy::new(HardwareEncoder::H264Videotoolbox, allow),
                        status: if allow {
                            HardwareStatus::Available
                        } else {
                            HardwareStatus::Unavailable
                        },
                        reason: (!allow).then_some(HardwareReason::InitializationFailed),
                        diagnostics: String::new(),
                        checked_at: std::time::SystemTime::UNIX_EPOCH,
                    })
                    .into(),
            };
            root.update_selected_config(|config| {
                config.video_codec = "libx264".into();
                config.videotoolbox_allow_sw = false;
                true
            });
            cx.notify();
        });
        draw(cx);
        let before = cx.debug_bounds(case.trigger).unwrap();
        let rescan = cx.debug_bounds("video-encoder-rescan").unwrap();
        let pixels = cx.debug_bounds("video-pixel-format-select").unwrap();
        assert!(
            pixels.top() > before.bottom(),
            "pixel format belongs below the complete encoder row"
        );
        assert!(before.size.width > pixels.size.width);
        assert!(
            rescan.left() >= before.left() && rescan.right() <= before.right(),
            "rescan stays within the encoder row"
        );
        root.update(cx, |root, cx| {
            root.runtime_capabilities_loading = true;
            cx.notify();
        });
        draw(cx);
        assert_eq!(cx.debug_bounds(case.trigger).unwrap(), before);
        assert_eq!(cx.debug_bounds("video-encoder-rescan").unwrap(), rescan);
        root.update(cx, |root, cx| {
            root.runtime_capabilities_loading = false;
            cx.notify();
        });
        draw(cx);
        click(cx, case.trigger);
        if keyboard {
            // Typeahead skips the disabled strict variant and focuses the
            // explicitly allowed fallback; Enter invokes the real GPUI callback.
            press(cx, "h");
            press(cx, "enter");
        } else {
            let panel = cx.debug_bounds(case.panel).unwrap();
            cx.simulate_event(gpui::ScrollWheelEvent {
                position: panel.center(),
                delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.0), px(-1000.0))),
                ..Default::default()
            });
            draw(cx);
            let row = cx
                .debug_bounds("video-codec-h264_videotoolbox-software-fallback")
                .unwrap();
            assert!(
                panel.contains(&row.center()),
                "fallback must be scrolled into view before the pointer click"
            );
            click(cx, "video-codec-h264_videotoolbox-software-fallback");
        }
        root.read_with(cx, |root, _| {
            let config = root.selected_config().unwrap();
            assert_eq!(
                config.video_codec, "h264_videotoolbox",
                "keyboard={keyboard}"
            );
            assert!(config.videotoolbox_allow_sw, "keyboard={keyboard}");
        });
        assert!(cx.debug_bounds(case.panel).is_none());
    }
}

fn select_window<'a>(
    app: &'a mut TestAppContext,
    case: &SelectCase,
    theme: ColorTheme,
    scale: ScalePreset,
) -> (Entity<FrameRoot>, &'a mut VisualTestContext) {
    let (root, cx) = app.add_window_view(|_, cx| {
        crate::app::init_app(cx, "Frame select test");
        cx.set_reduce_motion(true);
        let mut root = FrameRoot::new_snapshot(crate::appearance::Locale::English);
        root.apply_visual_fixture(Some(case.fixture));
        root.appearance.color_theme = theme;
        root.appearance.ui_scale = scale;
        root.subtitle_ui.mode = SettingsSubtitleMode::BurnIn;
        let metadata = root.selected_source_metadata_entry();
        root.preview_ui.pending_runtime_key = root
            .selected_preview_runtime_request(&metadata)
            .map(|request| request.key);
        root
    });
    cx.update(|window, _| window.activate());
    cx.simulate_resize(size(px(1800.0), px(1800.0)));
    draw(cx);
    (root, cx)
}

fn theme_option_id(theme: ColorTheme) -> &'static str {
    match theme {
        ColorTheme::Dark => "app-settings-theme-option-dark",
        ColorTheme::Light => "app-settings-theme-option-light",
    }
}

fn theme_option_fill(cx: &mut VisualTestContext, theme: ColorTheme) -> gpui::Rgba {
    let id = theme_option_id(theme);
    let bounds = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    cx.update(|window, _| {
        let bounds = bounds.scale(window.scale_factor());
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.bounds == bounds)
            .map(|quad| {
                gpui::hsla_to_rgba(
                    quad.background
                        .as_solid()
                        .expect("select option fill is solid"),
                )
            })
            .max_by(|a, b| a.alpha.total_cmp(&b.alpha))
            .unwrap_or(gpui::Rgba::new(0.0, 0.0, 0.0, 0.0))
    })
}

fn assert_theme_option_highlight(
    cx: &mut VisualTestContext,
    theme: ColorTheme,
    focused: ColorTheme,
    step: &str,
) {
    let fills = ColorTheme::ALL.map(|option| (option, theme_option_fill(cx, option)));
    assert_eq!(
        fills.iter().filter(|(_, fill)| fill.alpha > 0.001).count(),
        1,
        "{theme:?}, {step}: only the focused option should be highlighted: {fills:?}"
    );
    let palette = crate::theme::palette(theme);
    let expected = match theme {
        ColorTheme::Light => palette.ghost_hover,
        ColorTheme::Dark => palette.token("accent"),
    };
    let (_, actual) = fills.iter().find(|(option, _)| *option == focused).unwrap();
    for (painted, token) in [
        (actual.red, expected.red),
        (actual.green, expected.green),
        (actual.blue, expected.blue),
        (actual.alpha, expected.alpha),
    ] {
        assert!(
            (painted - token).abs() < 0.001,
            "{theme:?}, {step}: focused {focused:?} must keep the theme highlight; expected {expected:?}, painted {actual:?}"
        );
    }
}

#[test]
fn select_highlight_stays_consistent_between_open_pointer_and_keyboard_focus() {
    let case = &SELECTS[0];
    for theme in ColorTheme::ALL {
        for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
            let mut app = TestAppContext::single();
            let (_, cx) = select_window(&mut app, case, theme, scale);
            click(cx, case.trigger);
            assert_theme_option_highlight(cx, theme, theme, "just opened");

            let selected = cx.debug_bounds(theme_option_id(theme)).unwrap();
            cx.simulate_mouse_move(selected.center(), None, Modifiers::default());
            draw(cx);
            assert_theme_option_highlight(cx, theme, theme, "pointer over selected option");

            let other = match theme {
                ColorTheme::Dark => ColorTheme::Light,
                ColorTheme::Light => ColorTheme::Dark,
            };
            let other_bounds = cx.debug_bounds(theme_option_id(other)).unwrap();
            cx.simulate_mouse_move(other_bounds.center(), None, Modifiers::default());
            draw(cx);
            assert_theme_option_highlight(cx, theme, other, "pointer over other option");

            // Leave the pointer over the old option while the keyboard moves focus.
            // A competing hover fill would keep that row highlighted as well.
            press(
                cx,
                if theme == ColorTheme::Dark {
                    "up"
                } else {
                    "down"
                },
            );
            assert_theme_option_highlight(cx, theme, theme, "keyboard with stationary pointer");
            assert_eq!(
                cx.update(|window, _| window.mouse_position()),
                other_bounds.center()
            );
        }
    }
}

#[test]
fn every_select_opens_navigates_closes_and_reopens_in_both_themes_and_scales() {
    for theme in [ColorTheme::Dark, ColorTheme::Light] {
        for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
            for case in SELECTS {
                let mut app = TestAppContext::single();
                let (root, cx) = select_window(&mut app, case, theme, scale);
                for keyboard in [false, true] {
                    if keyboard {
                        press(cx, "enter");
                    } else {
                        click(cx, case.trigger);
                    }
                    assert!(cx.debug_bounds(case.panel).is_some(), "{}", case.trigger);
                    cx.simulate_keystrokes("down");
                    draw(cx);
                    assert!(
                        cx.debug_bounds(case.panel).is_some(),
                        "down: {}",
                        case.trigger
                    );
                    cx.simulate_keystrokes("end");
                    draw(cx);
                    assert!(
                        cx.debug_bounds(case.panel).is_some(),
                        "end: {}",
                        case.trigger
                    );
                    cx.simulate_keystrokes("escape");
                    draw(cx);
                    assert!(cx.debug_bounds(case.panel).is_none(), "{}", case.trigger);
                    let focused = cx.update(|window, cx| {
                        root.update(cx, |root, cx| {
                            root.ensure_focus(
                                crate::app::accessibility::FrameFocusKey::Control(
                                    if case.trigger == "preview-crop-ratio" {
                                        "preview-crop-action-free"
                                    } else {
                                        case.trigger
                                    }
                                    .into(),
                                ),
                                true,
                                cx,
                            )
                            .is_focused(window)
                        })
                    });
                    assert!(focused, "focus not restored: {}", case.trigger);
                }
            }
        }
    }
}

#[test]
fn both_color_pickers_open_with_mouse_and_keyboard_and_restore_focus_on_escape() {
    for (trigger, panel) in [
        (
            "settings-subtitle-font-color",
            "settings-subtitle-font-color-picker",
        ),
        (
            "settings-subtitle-outline-color",
            "settings-subtitle-outline-color-picker",
        ),
    ] {
        let case = SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger,
            panel,
        };
        for theme in [ColorTheme::Dark, ColorTheme::Light] {
            for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
                let mut app = TestAppContext::single();
                let (_, cx) = select_window(&mut app, &case, theme, scale);
                click(cx, trigger);
                assert!(cx.debug_bounds(panel).is_some());
                press(cx, "escape");
                assert!(cx.debug_bounds(panel).is_none());
                press(cx, "enter");
                assert!(cx.debug_bounds(panel).is_some());
                press(cx, "escape");
                assert!(cx.debug_bounds(panel).is_none());
            }
        }
    }
}

#[test]
fn closing_font_menus_ignore_clicks_before_the_exit_has_finished() {
    for (index, option) in [(2, "subtitle-font-Arial"), (3, "subtitle-size-24")] {
        let case = &SELECTS[index];
        let mut app = TestAppContext::single();
        let (root, cx) = select_window(&mut app, case, ColorTheme::Dark, ScalePreset::Percent100);
        click(cx, case.trigger);
        root.update(cx, |root, _| {
            root.close_subtitle_popover();
            // A queued click can still target the previous rendered frame.
            let config = &mut root.file_queue.selected_file_mut().unwrap().config;
            config.subtitle_font_name = Some("Test font".into());
            config.subtitle_font_size = Some("36".into());
        });
        click(cx, option);
        root.read_with(cx, |root, _| {
            let config = &root.file_queue.selected_file().unwrap().config;
            assert_eq!(config.subtitle_font_name.as_deref(), Some("Test font"));
            assert_eq!(config.subtitle_font_size.as_deref(), Some("36"));
        });
    }
}

#[test]
fn disabled_font_selects_ignore_pointer_activation() {
    for case in &SELECTS[2..4] {
        let mut app = TestAppContext::single();
        let (root, cx) = select_window(&mut app, case, ColorTheme::Dark, ScalePreset::Percent100);
        root.update(cx, |root, cx| {
            root.file_queue.selected_file_mut().unwrap().status =
                crate::file_queue::FileStatus::Queued;
            cx.notify();
        });
        draw(cx);
        click(cx, case.trigger);
        assert!(root.read_with(cx, |root, _| root.subtitle_ui.popover.is_none()));
        assert!(cx.debug_bounds(case.panel).is_none());
    }
}

#[test]
fn selecting_the_current_font_or_size_still_closes_the_menu() {
    for (index, option) in [(2, "subtitle-font-Arial"), (3, "subtitle-size-24")] {
        let case = &SELECTS[index];
        let mut app = TestAppContext::single();
        let (root, cx) = select_window(&mut app, case, ColorTheme::Dark, ScalePreset::Percent100);
        click(cx, case.trigger);
        click(cx, option);
        assert!(root.read_with(cx, |root, _| root.subtitle_ui.popover.is_none()));
        assert!(cx.debug_bounds(case.panel).is_none());
    }
}

#[test]
fn processing_tabs_activate_on_arrow_focus_and_wrap() {
    let case = SelectCase {
        fixture: VisualFixture::SettingsOutput,
        trigger: "output-video-mode-reencode",
        panel: "unused",
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    click(cx, case.trigger);
    let mode = |cx: &mut VisualTestContext| {
        root.read_with(cx, |root, _| {
            root.selected_config().unwrap().processing_mode
        })
    };
    assert_eq!(mode(cx), ProcessingMode::Reencode);
    press(cx, "right");
    assert_eq!(mode(cx), ProcessingMode::CopyVideo);
    press(cx, "enter");
    assert_eq!(mode(cx), ProcessingMode::CopyVideo);
    press(cx, "right");
    assert_eq!(mode(cx), ProcessingMode::Reencode);
    click(cx, "output-audio-mode-copy");
    assert_eq!(mode(cx), ProcessingMode::CopyAudio);
    click(cx, "output-video-mode-copy");
    assert_eq!(mode(cx), ProcessingMode::Copy);
    click(cx, "output-audio-mode-reencode");
    assert_eq!(mode(cx), ProcessingMode::CopyVideo);
}

#[test]
fn every_select_and_color_picker_finishes_enter_and_exit_before_unmounting() {
    let colors = [
        SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger: "settings-subtitle-font-color",
            panel: "settings-subtitle-font-color-picker",
        },
        SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger: "settings-subtitle-outline-color",
            panel: "settings-subtitle-outline-color-picker",
        },
    ];
    for case in SELECTS.iter().chain(&OUTPUT_SELECTS).chain(&colors) {
        let mut app = TestAppContext::single();
        let (_, cx) = select_window(&mut app, case, ColorTheme::Dark, ScalePreset::Percent100);
        let mut now = std::time::Instant::now();
        cx.set_transition_time(now);
        cx.update(|_, cx| cx.set_reduce_motion(false));
        click(cx, case.trigger);
        let entering = cx.debug_bounds(case.panel).expect(case.trigger);
        now += crate::app::motion::SURFACE_MOTION_DURATION;
        cx.set_transition_time(now);
        draw(cx);
        let settled = cx.debug_bounds(case.panel).expect(case.trigger);
        assert!(
            entering.top() < settled.top(),
            "{} must slide into place",
            case.trigger
        );
        press(cx, "escape");
        assert!(
            cx.debug_bounds(case.panel).is_some(),
            "{} must retain its exit frame",
            case.trigger
        );
        now += crate::app::motion::SURFACE_MOTION_DURATION;
        cx.set_transition_time(now);
        draw(cx);
        assert!(
            cx.debug_bounds(case.panel).is_none(),
            "{} must unmount after its exit",
            case.trigger
        );
        click(cx, case.trigger);
        assert!(
            cx.debug_bounds(case.panel).is_some(),
            "{} must reopen",
            case.trigger
        );
    }
}

#[test]
fn output_selects_restore_focus_and_preserve_keyboard_selection_on_reopen() {
    for theme in [ColorTheme::Dark, ColorTheme::Light] {
        for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
            for case in &OUTPUT_SELECTS {
                let mut app = TestAppContext::single();
                let (_, cx) = select_window(&mut app, case, theme, scale);
                click(cx, case.trigger);
                assert!(cx.debug_bounds(case.panel).is_some(), "{}", case.trigger);
                press(cx, "escape");
                let trigger = cx.update(|window, cx| window.focused(cx).unwrap());
                press(cx, "enter");
                assert!(cx.debug_bounds(case.panel).is_some());
                press(cx, "end");
                let selected_option = cx.update(|window, cx| window.focused(cx).unwrap());
                press(cx, "enter");
                assert!(cx.debug_bounds(case.panel).is_none());
                assert!(cx.update(|window, _| trigger.is_focused(window)));
                press(cx, "enter");
                assert!(cx.debug_bounds(case.panel).is_some());
                assert!(
                    cx.update(|window, _| selected_option.is_focused(window)),
                    "selection not retained: {}",
                    case.trigger
                );
                press(cx, "escape");
                press(cx, "shift-tab");
                assert!(!cx.update(|window, _| trigger.is_focused(window)));
                press(cx, "tab");
                assert!(cx.update(|window, _| trigger.is_focused(window)));
            }
        }
    }
}

#[test]
fn selects_and_color_pickers_stay_in_view_when_opened_near_the_bottom() {
    let colors = [
        SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger: "settings-subtitle-font-color",
            panel: "settings-subtitle-font-color-picker",
        },
        SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger: "settings-subtitle-outline-color",
            panel: "settings-subtitle-outline-color-picker",
        },
    ];
    for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
        for case in SELECTS.iter().chain(&OUTPUT_SELECTS).chain(&colors) {
            let mut app = TestAppContext::single();
            let (_, cx) = select_window(&mut app, case, ColorTheme::Dark, scale);
            click(cx, case.trigger);
            let natural_height = cx.debug_bounds(case.panel).unwrap().size.height;
            press(cx, "escape");
            let trigger = cx.debug_bounds(case.trigger).unwrap();
            let viewport = size(px(1800.0), trigger.bottom() + px(40.0));
            cx.simulate_resize(viewport);
            draw(cx);
            click(cx, case.trigger);
            let trigger = cx.debug_bounds(case.trigger).unwrap();
            let panel = cx.debug_bounds(case.panel).unwrap();
            assert!(panel.top() >= px(0.0), "{}: {panel:?}", case.trigger);
            assert!(
                panel.bottom() <= viewport.height,
                "{}: {panel:?}, viewport={viewport:?}",
                case.trigger
            );
            assert!(
                panel.left() >= px(0.0) && panel.right() <= viewport.width,
                "{}: {panel:?}",
                case.trigger
            );
            if viewport.height - trigger.bottom() < natural_height && trigger.top() > natural_height
            {
                assert!(
                    panel.bottom() < trigger.top(),
                    "{} must flip above: {panel:?}, trigger={trigger:?}",
                    case.trigger
                );
            }
            cx.simulate_resize(size(px(1800.0), px(1800.0)));
            draw(cx);
            let trigger = cx.debug_bounds(case.trigger).unwrap();
            let panel = cx.debug_bounds(case.panel).unwrap();
            assert!(
                panel.top() > trigger.bottom(),
                "{} must return below after resize",
                case.trigger
            );
            press(cx, "escape");
            assert!(cx.debug_bounds(case.panel).is_none());
        }
    }
}

#[test]
fn select_scrollbars_overlay_full_width_options_without_reserving_a_gutter() {
    for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
        let mut app = TestAppContext::single();
        let case = &SELECTS[3];
        let (_, cx) = select_window(&mut app, case, ColorTheme::Dark, scale);
        click(cx, case.trigger);
        for key in ["home", "end"] {
            press(cx, key);
            let panel = cx.debug_bounds(case.panel).unwrap();
            let item = cx.debug_bounds("subtitle-size-8").unwrap();
            let scrollbar = cx
                .debug_bounds("settings-subtitle-font-size-options-scrollbar")
                .unwrap();
            let left = item.left() - panel.left();
            let right = panel.right() - item.right();
            assert!(
                (left - right).abs() < px(0.1),
                "asymmetric item inset: {item:?}, {panel:?}"
            );
            assert!(
                item.right() > scrollbar.left(),
                "scrollbar must overlay the options"
            );
            assert_eq!(scrollbar.right(), panel.right());
            assert_eq!(scrollbar.top(), panel.top());
            assert_eq!(scrollbar.bottom(), panel.bottom());
        }
    }
}

#[test]
fn flipped_select_and_color_picker_animate_toward_the_trigger_on_exit() {
    for case in [
        SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger: "settings-subtitle-font-select",
            panel: "settings-subtitle-font-options",
        },
        SelectCase {
            fixture: VisualFixture::SettingsSubtitles,
            trigger: "settings-subtitle-font-color",
            panel: "settings-subtitle-font-color-picker",
        },
    ] {
        let mut app = TestAppContext::single();
        let (_, cx) = select_window(&mut app, &case, ColorTheme::Light, ScalePreset::Percent100);
        let trigger = cx.debug_bounds(case.trigger).unwrap();
        cx.simulate_resize(size(px(1800.0), trigger.bottom() + px(40.0)));
        draw(cx);
        let mut now = std::time::Instant::now();
        cx.set_transition_time(now);
        cx.update(|_, cx| cx.set_reduce_motion(false));
        click(cx, case.trigger);
        let entering = cx.debug_bounds(case.panel).unwrap();
        now += crate::app::motion::SURFACE_MOTION_DURATION;
        cx.set_transition_time(now);
        draw(cx);
        let settled = cx.debug_bounds(case.panel).unwrap();
        let trigger = cx.debug_bounds(case.trigger).unwrap();
        assert!(settled.bottom() < trigger.top());
        assert!(
            entering.top() > settled.top(),
            "{} must enter upward",
            case.trigger
        );
        press(cx, "escape");
        now += crate::app::motion::SURFACE_MOTION_DURATION / 2;
        cx.set_transition_time(now);
        draw(cx);
        let exiting = cx.debug_bounds(case.panel).unwrap();
        assert!(
            exiting.top() > settled.top(),
            "{} must exit downward",
            case.trigger
        );
        now += crate::app::motion::SURFACE_MOTION_DURATION;
        cx.set_transition_time(now);
        draw(cx);
        assert!(cx.debug_bounds(case.panel).is_none());
    }
}

fn assert_opus_controls(cx: &mut VisualTestContext, opus_vbr: bool, disabled: bool) {
    assert!(cx.debug_bounds("settings-audio-quality-slider").is_none());
    assert!(cx.debug_bounds("audio-bitrate-mode-select").is_none());
    cx.update(|window, _| {
        let tree = window.a11y_tree().expect("rendered accessibility tree");
        let (id, bitrate) = tree
            .nodes
            .iter()
            .find(|(_, node)| {
                node.role() == gpui::Role::TextInput && node.label() == Some("Audio bitrate")
            })
            .expect("visible bitrate input");
        assert!(window.a11y_node_bounds(*id).is_some());
        assert_eq!(bitrate.is_disabled(), disabled);
        assert_eq!(bitrate.value(), Some("128"));
        assert!(
            !tree
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Audio quality"))
        );
        let group = tree
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| {
                node.role() == gpui::Role::TabList && node.label() == Some("Variable bitrate")
            })
            .expect("Variable bitrate tab group");
        for (label, selected) in [("No", !opus_vbr), ("Yes", opus_vbr)] {
            let node = tree
                .nodes
                .iter()
                .find(|(id, node)| group.children().contains(id) && node.label() == Some(label))
                .map(|(_, node)| node)
                .expect("named boolean choice");
            assert_eq!(node.role(), gpui::Role::Tab);
            assert_eq!(node.is_selected(), Some(selected));
            assert_eq!(node.is_disabled(), disabled);
        }
    });
}

#[test]
fn opus_bitrate_and_vbr_controls_support_keyboard_and_copy_in_both_themes_and_scales() {
    for theme in ColorTheme::ALL {
        for scale in [ScalePreset::Percent100, ScalePreset::Percent200] {
            let mut app = TestAppContext::single();
            let (root, cx) = select_window(&mut app, &OUTPUT_SELECTS[3], theme, scale);
            root.update(cx, |root, cx| {
                let config = &mut root.file_queue.selected_file_mut().unwrap().config;
                config.container = "opus".to_string();
                config.audio_codec = "libopus".to_string();
                config.audio_bitrate_mode = "bitrate".to_string();
                config.opus_vbr = true;
                cx.notify();
            });
            cx.update(|window, _| window.set_a11y_forced(true));
            draw(cx);
            assert_opus_controls(cx, true, false);
            click(cx, "audio-opus-vbr-false");
            assert!(!root.read_with(cx, |root, _| root.selected_config().unwrap().opus_vbr));
            assert_opus_controls(cx, false, false);
            press(cx, "right");
            assert!(root.read_with(cx, |root, _| root.selected_config().unwrap().opus_vbr));
            assert_opus_controls(cx, true, false);
            press(cx, "left");
            assert!(!root.read_with(cx, |root, _| root.selected_config().unwrap().opus_vbr));
            assert_opus_controls(cx, false, false);
            root.update(cx, |root, cx| {
                root.file_queue
                    .selected_file_mut()
                    .unwrap()
                    .config
                    .processing_mode = crate::settings::ProcessingMode::Copy;
                cx.notify();
            });
            draw(cx);
            assert_opus_controls(cx, false, true);
            click(cx, "audio-opus-vbr-true");
            press(cx, "right");
            assert!(!root.read_with(cx, |root, _| root.selected_config().unwrap().opus_vbr));
            let bitrate_bounds = cx.update(|window, _| {
                let (id, _) = window
                    .a11y_tree()
                    .unwrap()
                    .nodes
                    .iter()
                    .find(|(_, node)| {
                        node.role() == gpui::Role::TextInput
                            && node.label() == Some("Audio bitrate")
                    })
                    .unwrap();
                window.a11y_node_bounds(*id).unwrap()
            });
            cx.simulate_click(bitrate_bounds.center(), Modifiers::default());
            press(cx, "9");
            assert_eq!(
                root.read_with(cx, |root, _| root
                    .selected_config()
                    .unwrap()
                    .audio_bitrate
                    .clone()),
                "128"
            );
        }
    }
}

#[test]
fn two_pass_checkbox_follows_target_bitrate_and_rejects_incompatible_video_modes() {
    let case = SelectCase {
        fixture: VisualFixture::SettingsVideo,
        trigger: "video-bitrate-mode-bitrate",
        panel: "video-two-pass",
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    assert!(cx.debug_bounds(case.panel).is_none());
    click(cx, case.trigger);
    click(cx, case.panel);
    assert!(root.read_with(cx, |root, _| root.selected_config().unwrap().video_two_pass));
    click(cx, "video-bitrate-mode-crf");
    assert!(cx.debug_bounds(case.panel).is_none());
    click(cx, case.trigger);
    assert!(!root.read_with(cx, |root, _| root.selected_config().unwrap().video_two_pass));
    click(cx, "video-two-pass-indicator");
    assert!(root.read_with(cx, |root, _| root.selected_config().unwrap().video_two_pass));
    click(cx, "video-encoder-select");
    click(cx, "video-codec-libsvtav1");
    assert!(cx.debug_bounds(case.panel).is_none());
    assert!(!root.read_with(cx, |root, _| root.selected_config().unwrap().video_two_pass));
}

#[test]
fn native_clipboard_shortcuts_edit_the_focused_text_field() {
    use crate::app::input::FrameTextInputKind::AudioTrackTitle;
    let case = SelectCase {
        fixture: VisualFixture::SettingsAudioTracks,
        trigger: "audio-metadata-track",
        panel: "audio-track-title",
    };
    let [select_all, copy, cut, paste] = if cfg!(target_os = "macos") {
        ["cmd-a", "cmd-c", "cmd-x", "cmd-v"]
    } else {
        ["ctrl-a", "ctrl-c", "ctrl-x", "ctrl-v"]
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    let title = |cx: &mut VisualTestContext| {
        root.read_with(cx, |root, _| root.text_input_value(AudioTrackTitle))
    };

    click(cx, case.panel);
    press(cx, select_all);
    press(cx, copy);
    cx.simulate_input("Narration");
    draw(cx);
    assert_eq!(title(cx), "Narration");
    press(cx, select_all);
    press(cx, paste);
    assert_eq!(title(cx), "Main mix");
    press(cx, select_all);
    press(cx, cut);
    assert_eq!(title(cx), "");
    press(cx, paste);
    assert_eq!(title(cx), "Main mix");
    cx.update(|_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
            "Main\r\nEnglish\rFrench\nPolish".into(),
        ));
    });
    press(cx, select_all);
    press(cx, paste);
    assert_eq!(title(cx), "Main English French Polish");
}

#[test]
fn audio_track_editor_keeps_edits_bound_to_the_source_track_when_switching_focus() {
    use crate::app::input::FrameTextInputKind::{AudioTrackLanguage, AudioTrackTitle};
    use crate::settings::ProcessingMode;
    let case = SelectCase {
        fixture: VisualFixture::SettingsAudioTracks,
        trigger: "audio-metadata-track",
        panel: "audio-track-title",
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    assert_eq!(
        root.read_with(cx, |root, _| root.text_input_value(AudioTrackTitle)),
        "Main mix"
    );
    click(cx, case.panel);
    press(cx, select_all);
    cx.simulate_input("Score");
    draw(cx);
    click(cx, case.trigger);
    click(cx, "audio-metadata-track-2");
    assert_eq!(
        root.read_with(cx, |root, _| root.text_input_value(AudioTrackTitle)),
        "Director commentary"
    );
    assert_eq!(
        root.read_with(cx, |root, _| root.text_input_value(AudioTrackLanguage)),
        "pol"
    );
    click(cx, "audio-track-language");
    press(cx, select_all);
    press(cx, "backspace");
    click(cx, "audio-track-default-true");
    root.read_with(cx, |root, _| {
        let config = root.selected_config().unwrap();
        assert_eq!(
            config.audio_track_overrides[&1].title.as_deref(),
            Some("Score")
        );
        assert_eq!(
            config.audio_track_overrides[&2].language.as_deref(),
            Some("")
        );
        assert_eq!(config.audio_track_overrides[&2].is_default, Some(true));
        assert_eq!(config.audio_track_overrides[&2].title, None);
    });
    root.update(cx, |root, cx| {
        root.update_selected_config(|config| {
            config.processing_mode = ProcessingMode::Reencode;
            true
        });
        cx.notify();
    });
    draw(cx);
    click(cx, case.trigger);
    click(cx, "audio-metadata-track-1");
    assert_eq!(
        root.read_with(cx, |root, _| root.text_input_value(AudioTrackTitle)),
        "Score"
    );
    click(cx, "audio-track-default-true");
    assert_eq!(
        root.read_with(cx, |root, _| root
            .selected_config()
            .unwrap()
            .audio_track_overrides[&2]
            .is_default),
        Some(false)
    );
}

#[test]
fn changing_files_while_editing_audio_never_redirects_pending_input_to_another_source() {
    use crate::app::input::FrameTextInputKind::AudioTrackTitle;
    use crate::file_queue::FileItem;
    let case = SelectCase {
        fixture: VisualFixture::SettingsAudioTracks,
        trigger: "audio-metadata-track",
        panel: "audio-track-title",
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    click(cx, case.panel);
    root.update(cx, |root, cx| {
        let mut source = root.selected_source_metadata().unwrap();
        source.audio_tracks[0].metadata_title = Some("Second file".into());
        let mut file = FileItem::from_path("other", "/tmp/second.mkv", 10);
        file.config.container = "mkv".into();
        file.config.selected_audio_tracks = vec![1];
        root.file_queue.add_file(file);
        root.source_metadata.mark_ready("other", source);
        assert!(root.file_queue.select_existing_file("other"));
        assert!(
            root.write_text_input_value(AudioTrackTitle, "stale")
                .is_none()
        );
        cx.notify();
    });
    draw(cx);
    root.read_with(cx, |root, _| {
        assert_eq!(root.text_input_value(AudioTrackTitle), "Second file");
        assert_ne!(root.text_input_ui.active, Some(AudioTrackTitle));
        assert!(
            root.selected_config()
                .unwrap()
                .audio_track_overrides
                .is_empty()
        );
    });
    assert!(cx.debug_bounds(case.trigger).is_none());
}

#[test]
fn sample_rate_select_supports_custom_pcm_and_keyboard_presets_without_metadata_fields() {
    use crate::app::input::FrameTextInputKind::AudioSampleRate;
    let case = SelectCase {
        fixture: VisualFixture::SettingsAudioSampleRate,
        trigger: "audio-track-sample-rate",
        panel: "audio-track-sample-rate-options",
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    let selected = |cx: &mut VisualTestContext| {
        root.read_with(cx, |root, _| {
            root.selected_config()
                .unwrap()
                .audio_track_overrides
                .get(&0)
                .and_then(|edit| edit.sample_rate)
        })
    };
    assert!(cx.debug_bounds("audio-track-language").is_none());
    assert_eq!(selected(cx), Some(44_100));
    click(cx, case.trigger);
    press(cx, "c");
    press(cx, "enter");
    assert!(cx.debug_bounds("audio-track-custom-rate").is_some());
    press(cx, "tab");
    press(cx, select_all);
    cx.simulate_input("0");
    draw(cx);
    assert!(root.read_with(cx, |root, _| {
        crate::settings::audio_settings_error(
            root.selected_config().unwrap(),
            root.selected_source_metadata().as_ref(),
        )
        .is_some_and(|reason| reason.contains("0 Hz"))
    }));
    press(cx, select_all);
    cx.simulate_input("44056");
    draw(cx);
    assert_eq!(selected(cx), Some(44_056));
    assert_eq!(
        root.read_with(cx, |root, _| root.text_input_value(AudioSampleRate)),
        "44056"
    );
    click(cx, case.trigger);
    press(cx, "a");
    press(cx, "enter");
    assert!(cx.debug_bounds("audio-track-custom-rate").is_none());
    assert_eq!(selected(cx), None);
    click(cx, case.trigger);
    press(cx, "4");
    press(cx, "8");
    press(cx, "enter");
    assert_eq!(selected(cx), Some(48_000));
}

#[test]
fn sample_rate_editor_is_scoped_to_the_selected_source_and_audio_processing_mode() {
    use crate::settings::ProcessingMode;
    let case = SelectCase {
        fixture: VisualFixture::SettingsAudioTracks,
        trigger: "audio-track-sample-rate",
        panel: "audio-track-sample-rate-options",
    };
    let mut app = TestAppContext::single();
    let (root, cx) = select_window(&mut app, &case, ColorTheme::Dark, ScalePreset::Percent100);
    click(cx, case.trigger);
    assert!(
        cx.debug_bounds(case.panel).is_none(),
        "copy audio keeps its source frequency"
    );
    root.update(cx, |root, cx| {
        root.update_selected_config(|config| {
            config.processing_mode = ProcessingMode::CopyVideo;
            config.audio_codec = "aac".into();
            true
        });
        cx.notify();
    });
    draw(cx);
    click(cx, case.trigger);
    press(cx, "4");
    press(cx, "4");
    press(cx, "1");
    press(cx, "enter");
    click(cx, "audio-metadata-track");
    click(cx, "audio-metadata-track-2");
    click(cx, case.trigger);
    press(cx, "4");
    press(cx, "8");
    press(cx, "enter");
    root.read_with(cx, |root, _| {
        let config = root.selected_config().unwrap();
        assert_eq!(config.audio_track_overrides[&1].sample_rate, Some(44_100));
        assert_eq!(config.audio_track_overrides[&2].sample_rate, Some(48_000));
    });
}
