use crate::app::accessibility::apply_accessible_button;
use crate::app::components::{FrameStyle, frame_handle_hit_region, frame_text_button_inner};
use crate::app::layout::{PREVIEW_TOOLBAR_OFFSET, SETTINGS_CONTROL_HEIGHT};
use crate::app::preview::crop_overlay::{
    crop_handle_cursor, crop_handle_id, crop_keyboard_key_is_handled, crop_mask_rect,
};
use crate::app::preview::panel::{PreviewEditToolbarFocus, PreviewShellState};
use crate::app::preview::state::CROP_HANDLE_SIZE;
use crate::app::preview::toolbar::{
    preview_toolbar_vertical_separator, preview_toolbar_width, preview_zoom_toolbar_width,
};
use crate::app::preview::{
    PreviewTimelineDragPreview, preview_resize_handle, preview_selection_line_color,
};
use crate::app::primitives::{ButtonVariant, color};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::numeric::unit_f64_to_f32;
use crate::preview::DragHandle;
use crate::{assets, theme};
use gpui::prelude::*;
use gpui::{ClickEvent, Context, FocusHandle, Window, div, relative};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PreviewDelogoDrag {
    pub(super) request_epoch: u64,
    pub(super) handle: DragHandle,
}

#[expect(
    clippy::too_many_lines,
    reason = "The explicit resize handle layout keeps geometry and locale visible at each call site."
)]
pub(in crate::app) fn preview_delogo_overlay(
    state: &PreviewShellState,
    cx: &Context<FrameRoot>,
) -> Option<gpui::Div> {
    let draft = state.delogo.draft?;
    let palette = state.palette;
    let rect = draft.rect;
    let x = unit_f64_to_f32(rect.x);
    let y = unit_f64_to_f32(rect.y);
    let width = unit_f64_to_f32(rect.width);
    let height = unit_f64_to_f32(rect.height);
    let right = (x + width).min(1.0);
    let bottom = (y + height).min(1.0);

    Some(
        div()
            .absolute()
            .inset_0()
            .child(crop_mask_rect(0.0, 0.0, 1.0, y.clamp(0.0, 1.0)))
            .child(crop_mask_rect(0.0, y, x.clamp(0.0, 1.0), height))
            .child(crop_mask_rect(right, y, (1.0 - right).max(0.0), height))
            .child(crop_mask_rect(0.0, bottom, 1.0, (1.0 - bottom).max(0.0)))
            .child(delogo_outline_rect(
                state.locale,
                x,
                y,
                width,
                height,
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::NorthWest,
                x,
                y,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::North,
                x + width / 2.0,
                y,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::NorthEast,
                right,
                y,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::East,
                right,
                y + height / 2.0,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::SouthEast,
                right,
                bottom,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::South,
                x + width / 2.0,
                bottom,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::SouthWest,
                x,
                bottom,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            ))
            .child(preview_delogo_handle(
                state.locale,
                DragHandle::West,
                x,
                y + height / 2.0,
                (width / 2.0, height / 2.0),
                state.delogo.request_epoch,
                palette,
                cx,
            )),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "The delogo handle needs locale, geometry, request ownership and render context."
)]
fn delogo_outline_rect(
    locale: Locale,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    request_epoch: u64,
    palette: &'static theme::ThemePalette,
    cx: &Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let outline = div()
        .id("preview-delogo-move-handle")
        .debug_selector(|| "preview-delogo-move-handle".into())
        .absolute()
        .left(relative(left.clamp(0.0, 1.0)))
        .top(relative(top.clamp(0.0, 1.0)))
        .w(relative(width.clamp(0.0, 1.0)))
        .h(relative(height.clamp(0.0, 1.0)))
        .border_1()
        .border_color(preview_selection_line_color())
        .cursor_grab()
        .on_drag(
            PreviewDelogoDrag {
                request_epoch,
                handle: DragHandle::Move,
            },
            |_drag, _position, _window, cx| cx.new(|_| PreviewTimelineDragPreview),
        );

    apply_accessible_button(
        outline,
        locale.text(delogo_handle_message(DragHandle::Move)),
        true,
        palette,
    )
    .aria_description(locale.text(Message::PreviewDelogoKeyboard))
    .on_key_down(delogo_handle_key_handler(DragHandle::Move, cx))
}

#[expect(
    clippy::too_many_arguments,
    reason = "The delogo handle needs locale, geometry, request ownership and render context."
)]
fn preview_delogo_handle(
    locale: Locale,
    handle: DragHandle,
    x: f32,
    y: f32,
    spacing: (f32, f32),
    request_epoch: u64,
    palette: &'static theme::ThemePalette,
    cx: &Context<FrameRoot>,
) -> gpui::Div {
    let handle_element = crop_handle_cursor(
        div()
            .id(format!("preview-delogo-handle-{}", crop_handle_id(handle)))
            .debug_selector(move || format!("preview-delogo-handle-{}", crop_handle_id(handle)))
            .flex()
            .items_center()
            .justify_center()
            .child(preview_resize_handle(CROP_HANDLE_SIZE, palette)),
        handle,
    )
    .on_drag(
        PreviewDelogoDrag {
            request_epoch,
            handle,
        },
        |_drag, _position, _window, cx| cx.new(|_| PreviewTimelineDragPreview),
    );

    let handle_element = apply_accessible_button(
        handle_element,
        locale.text(delogo_handle_message(handle)),
        true,
        palette,
    )
    .aria_description(locale.text(Message::PreviewDelogoKeyboard))
    .on_key_down(delogo_handle_key_handler(handle, cx));
    frame_handle_hit_region(x, y, spacing.0, spacing.1, handle_element)
}

fn delogo_handle_key_handler(
    handle: DragHandle,
    cx: &Context<FrameRoot>,
) -> impl Fn(&gpui::KeyDownEvent, &mut Window, &mut gpui::App) + 'static {
    cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
        let key = event.keystroke.key.as_str();
        let changed = match key {
            "enter" => {
                let changed = root.apply_selected_delogo();
                root.focus_registered_control("settings-video-delogo-edit", window, cx);
                changed
            }
            "escape" => {
                let changed = root.cancel_delogo_preview_mode();
                root.focus_registered_control("settings-video-delogo-edit", window, cx);
                changed
            }
            _ => root.adjust_preview_delogo_from_keyboard(
                handle,
                key,
                event.keystroke.modifiers.shift,
            ),
        };
        if changed {
            cx.notify();
        }
        if crop_keyboard_key_is_handled(handle, key) || matches!(key, "enter" | "escape") {
            cx.stop_propagation();
        }
    })
}

pub(in crate::app) fn preview_delogo_controls(
    state: &PreviewShellState,
    focuses: PreviewEditToolbarFocus<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> Option<gpui::Div> {
    if !state.delogo.delogo_mode {
        return None;
    }
    let draft = state.delogo.draft?;
    let palette = state.palette;
    let d = draft.delogo;
    let readout = format!("{}×{} ({}, {})", d.width, d.height, d.x, d.y);

    let bar = div()
        .id("preview-delogo-toolbar")
        .debug_selector(|| "preview-delogo-toolbar".into())
        .track_focus(focuses.panel)
        .tab_stop(false)
        .flex()
        .flex_wrap()
        .items_center()
        .justify_center()
        .gap_1()
        .min_w_0()
        .min_h_0()
        .max_w_full()
        .max_h_full()
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .popover_surface(palette)
        .p(theme::ui_rem(4.0))
        .shadow(theme::shadows::FLOATING.shadows())
        .child(delogo_toolbar_readout(readout, palette))
        .child(preview_toolbar_vertical_separator(palette))
        .child(
            delogo_toolbar_action_button(
                "preview-delogo-cancel",
                state.locale.text(Message::Cancel),
                ButtonVariant::Ghost,
                focuses.first,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if root.cancel_delogo_preview_mode() {
                    root.focus_registered_control("settings-video-delogo-edit", window, cx);
                    cx.notify();
                }
            })),
        )
        .child(
            delogo_toolbar_action_button(
                "preview-delogo-done",
                state.locale.text(Message::PreviewDone),
                ButtonVariant::Primary,
                focuses.last,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if root.apply_selected_delogo() {
                    root.focus_registered_control("settings-video-delogo-edit", window, cx);
                    cx.notify();
                }
            })),
        );

    Some(
        div()
            .absolute()
            .top(theme::ui_rem(16.0))
            .bottom(theme::ui_rem(16.0))
            .left_0()
            .right_0()
            .pl(theme::ui_rem(
                PREVIEW_TOOLBAR_OFFSET + preview_toolbar_width() + 8.0,
            ))
            .pr(theme::ui_rem(
                PREVIEW_TOOLBAR_OFFSET + preview_zoom_toolbar_width() + 8.0,
            ))
            .flex()
            .items_end()
            .justify_center()
            .child(bar),
    )
}

fn delogo_toolbar_readout(
    readout: String,
    palette: &'static theme::ThemePalette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id("preview-delogo-readout")
        .debug_selector(|| "preview-delogo-readout".into())
        .w(theme::ui_rem(172.0))
        .max_w_full()
        .flex_shrink_0()
        .h(theme::ui_rem(SETTINGS_CONTROL_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .px(theme::ui_rem(theme::metrics::CONTROL_PADDING_X))
        .whitespace_nowrap()
        .font_features(assets::frame_tabular_number_font_features())
        .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
        .text_color(color(palette.text_muted))
        .child(
            div()
                .debug_selector(|| "preview-delogo-readout-text".into())
                .whitespace_nowrap()
                .child(readout),
        )
}

fn delogo_toolbar_action_button(
    id: &'static str,
    label: String,
    variant: ButtonVariant,
    focus: &FocusHandle,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    frame_text_button_inner(
        id,
        label,
        variant,
        false,
        true,
        Some(focus),
        palette,
        window,
        cx,
    )
    .debug_selector(move || id.to_owned())
}

const fn delogo_handle_message(handle: DragHandle) -> Message {
    match handle {
        DragHandle::Move => Message::PreviewDelogoMove,
        DragHandle::North => Message::PreviewDelogoTop,
        DragHandle::South => Message::PreviewDelogoBottom,
        DragHandle::East => Message::PreviewDelogoRight,
        DragHandle::West => Message::PreviewDelogoLeft,
        DragHandle::NorthEast => Message::PreviewDelogoTopRight,
        DragHandle::NorthWest => Message::PreviewDelogoTopLeft,
        DragHandle::SouthEast => Message::PreviewDelogoBottomRight,
        DragHandle::SouthWest => Message::PreviewDelogoBottomLeft,
    }
}
