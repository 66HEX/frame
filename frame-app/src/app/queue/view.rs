use crate::app::accessibility::apply_accessible_checkbox;
use crate::app::components::{
    FrameIconButtonSize, FrameIconButtonVariant, frame_checkbox_indicator,
    frame_icon_button_with_motion_key, frame_vertical_uniform_scrollbar,
};
use crate::app::components::{frame_empty, frame_panel_header};
use crate::app::layout::{FILE_ROW_HEIGHT, WORKSPACE_GAP};
use crate::app::primitives::{
    FrameSurface, button_mouse_down, color, element_id, panel_bottom_separator,
};
use crate::app::queue::results::ResultAction;
use crate::app::queue::state::{
    FILE_LIST_ACTION_BUTTON_SIZE, FILE_LIST_ACTION_ICON_SIZE, FILE_LIST_ACTIONS_WIDTH,
};
use crate::app::root::FrameRoot;
use crate::file_queue::{
    BatchSelectionState, FileItem, FileQueue, FileStateTone, RowPrimaryAction, RowSecondaryAction,
    format_file_size,
};
use crate::i18n::{Locale, Message};
use crate::numeric::usize_to_f32;
use crate::{assets, theme};
use gpui::prelude::{FluentBuilder, ParentElement, Styled};
use gpui::{
    ClickEvent, Context, ExternalPaths, InteractiveElement, IntoElement, MouseButton, Rgba,
    StatefulInteractiveElement, UniformListScrollHandle, Window, div, uniform_list,
};

#[derive(Clone, Copy)]
pub(in crate::app) struct QueueStyle {
    pub(in crate::app) locale: Locale,
    pub(in crate::app) palette: &'static theme::ThemePalette,
}

pub(in crate::app) fn file_list_panel(
    queue: &FileQueue,
    scroll_handle: &UniformListScrollHandle,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let palette = style.palette;
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .card_surface(palette)
        .on_drag_over::<ExternalPaths>(|style, _paths, _window, _cx| {
            style
                .bg(color(palette.surface_elevated))
                .shadow(theme::shadows::FLOATING.shadows())
        })
        .child(file_list_header(
            queue.batch_selection_state(),
            style,
            window,
            cx,
        ))
        .child(file_list_body(queue, scroll_handle, style, window, cx))
}

pub(in crate::app) fn file_list_header(
    selection: BatchSelectionState,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let QueueStyle { palette, locale } = style;
    let selection_enabled = selection.is_enabled;
    let header_checkbox = div()
        .id("file-list-header-checkbox-hit-area")
        .w(theme::ui_rem(theme::MIN_HIT_AREA))
        .h(theme::ui_rem(FILE_ROW_HEIGHT))
        .flex()
        .items_center()
        .justify_start()
        .when(selection_enabled, gpui::Styled::cursor_default)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            button_mouse_down(selection_enabled, window, cx);
        })
        .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
            cx.stop_propagation();
            if selection_enabled
                && !root.file_queue.files().is_empty()
                && root.toggle_all_file_batch_selection().is_some()
            {
                cx.notify();
            }
        }))
        .child(apply_accessible_checkbox(
            frame_checkbox_indicator(
                "file-list-header-checkbox",
                selection.is_checked,
                selection.is_indeterminate,
                !selection_enabled,
                palette,
                window,
                cx,
            )
            .id("file-list-header-checkbox")
            .on_key_down(cx.listener(
                move |root, event: &gpui::KeyDownEvent, _window, cx| {
                    if !matches!(event.keystroke.key.as_str(), "space" | "enter") {
                        return;
                    }
                    cx.stop_propagation();
                    if selection_enabled
                        && !root.file_queue.files().is_empty()
                        && root.toggle_all_file_batch_selection().is_some()
                    {
                        cx.notify();
                    }
                },
            )),
            locale.text(Message::QueueSelectAll),
            selection_enabled,
            selection.is_checked,
            selection.is_indeterminate,
            palette,
        ));

    frame_panel_header()
        .gap_0()
        .pl(theme::ui_rem(theme::metrics::CARD_PADDING))
        .pr(theme::ui_rem(crate::app::components::FRAME_SCROLLBAR_WIDTH))
        .child(
            file_list_columns_grid()
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .text_color(color(palette.text_muted))
                .child(
                    div()
                        .col_span(1)
                        .min_w_0()
                        .debug_selector(|| "file-list-header-col-checkbox".to_string())
                        .flex()
                        .items_center()
                        .child(header_checkbox),
                )
                .child(
                    header_label(&locale.text(Message::QueueName), 5, false)
                        .debug_selector(|| "file-list-header-col-name".to_string()),
                )
                .child(
                    header_label(&locale.text(Message::QueueSize), 2, true)
                        .debug_selector(|| "file-list-header-col-size".to_string()),
                )
                .child(
                    header_label(&locale.text(Message::QueueTarget), 2, true)
                        .debug_selector(|| "file-list-header-col-target".to_string()),
                )
                .child(
                    header_label(&locale.text(Message::QueueState), 2, true)
                        .debug_selector(|| "file-list-header-col-state".to_string()),
                ),
        )
        .child(
            div()
                .ml_4()
                .w(theme::ui_rem(FILE_LIST_ACTIONS_WIDTH))
                .flex_shrink_0()
                .debug_selector(|| "file-list-header-col-actions".to_string())
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .font_weight(theme::TEXT_WEIGHT_MEDIUM)
                .text_color(color(palette.text_muted))
                .text_right()
                .child(theme::ui_text(&locale.text(Message::QueueActions))),
        )
        .child(panel_bottom_separator(palette))
}

struct QueueNavigationState {
    focus: gpui::FocusHandle,
    was_focused: bool,
    pointer_entry: bool,
}

fn queue_navigation_state(
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Entity<QueueNavigationState> {
    window.use_keyed_state("file-list-navigation", cx, |_, cx| QueueNavigationState {
        focus: cx.focus_handle().tab_stop(true),
        was_focused: false,
        pointer_entry: false,
    })
}

#[derive(Clone)]
pub(in crate::app) struct QueueReturnFocus {
    list: gpui::FocusHandle,
    welcome: gpui::FocusHandle,
}

#[expect(
    clippy::too_many_lines,
    reason = "The virtual list keeps keyboard selection and visible-row rendering together."
)]
pub(in crate::app) fn file_list_body(
    queue: &FileQueue,
    scroll_handle: &UniformListScrollHandle,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> impl IntoElement {
    let QueueStyle { palette, locale } = style;
    let navigation = queue_navigation_state(window, cx);
    let (focus, reveal_selected) = navigation.update(cx, |state, _| {
        let focused = state.focus.is_focused(window);
        let entered = focused && !state.was_focused;
        let pointer_entry = std::mem::take(&mut state.pointer_entry);
        state.was_focused = focused;
        (state.focus.clone(), entered && !pointer_entry)
    });
    if reveal_selected
        && let Some(index) = queue
            .files()
            .iter()
            .position(|file| Some(file.id.as_str()) == queue.selected_file_id())
    {
        scroll_handle.scroll_to_item(index, gpui::ScrollStrategy::Nearest);
    }
    let keyboard_focus = focus.is_focused(window) && window.last_input_was_keyboard();
    let return_focus = QueueReturnFocus {
        list: focus.clone(),
        welcome: crate::app::accessibility::welcome_open_file_focus(window, cx),
    };
    let key_focus = focus.clone();
    let key_scroll = scroll_handle.clone();
    let body = div()
        .id("file-list-body")
        .debug_selector(|| "file-list-body".to_string())
        .role(gpui::Role::List)
        .aria_label(locale.text(Message::QueueLabel))
        .aria_description(locale.text(Message::QueueNavigation))
        .track_focus(&focus)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            // Child controls run first in GPUI's bubble phase. Its automatic
            // container focus runs after this handler; own that transfer so a
            // render before MouseUp cannot scroll away the pending click.
            if !window.default_prevented() {
                navigation.update(cx, |state, cx| {
                    if !state.focus.is_focused(window) {
                        state.focus.focus(window, cx);
                        state.pointer_entry = true;
                        window.prevent_default();
                    }
                });
            }
        })
        .on_key_down(
            cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
                let files = root.file_queue.files();
                if files.is_empty() {
                    return;
                }
                let current = files
                    .iter()
                    .position(|file| Some(file.id.as_str()) == root.file_queue.selected_file_id())
                    .unwrap_or(0);
                let next = match event.keystroke.key.as_str() {
                    "up" => current.saturating_sub(1),
                    "down" => (current + 1).min(files.len() - 1),
                    "home" => 0,
                    "end" => files.len() - 1,
                    "space" if key_focus.is_focused(window) => {
                        let id = files[current].id.clone();
                        root.toggle_file_batch_selection(&id);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    _ => return,
                };
                let id = files[next].id.clone();
                root.select_workspace_file(&id);
                key_scroll.scroll_to_item(next, gpui::ScrollStrategy::Nearest);
                key_focus.focus(window, cx);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .relative()
        .flex_1()
        .flex()
        .flex_col()
        .overflow_hidden();
    if queue.files().is_empty() {
        return body.child(frame_empty(
            theme::ui_text(&locale.text(Message::QueueEmpty)),
            palette,
        ));
    }

    let file_count = queue.files().len();
    let list = uniform_list(
        "file-list-rows",
        file_count,
        cx.processor(move |root, range: std::ops::Range<usize>, window, cx| {
            let selected_id = root.file_queue.selected_file_id();
            range
                .filter_map(|index| root.file_queue.files().get(index))
                .map(|file| {
                    file_list_row(
                        file,
                        selected_id == Some(file.id.as_str()),
                        &return_focus,
                        style,
                        window,
                        cx,
                    )
                    .when(
                        keyboard_focus && selected_id == Some(file.id.as_str()),
                        |row| {
                            row.inset_ring(gpui::px(theme::metrics::FOCUS_WIDTH))
                                .inset_ring_color(color(
                                    palette.focus_ring.with_opacity(theme::metrics::FOCUS_ALPHA),
                                ))
                                .aria_active_descendant()
                        },
                    )
                })
                .collect()
        }),
    )
    .track_scroll(scroll_handle)
    .size_full();

    body.child(list).child(frame_vertical_uniform_scrollbar(
        "file-list-scrollbar",
        scroll_handle,
        usize_to_f32(file_count) * FILE_ROW_HEIGHT,
        palette,
    ))
}

pub(in crate::app) fn file_list_row(
    file: &FileItem,
    is_selected: bool,
    return_focus: &QueueReturnFocus,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let QueueStyle { palette, locale } = style;
    let group_name = format!("file-list-row-{}", file.id);
    let select_id = file.id.clone();
    let row_accessible_label = format!(
        "{}, {}, {}, {}",
        file.name,
        format_file_size(file.size_bytes),
        file.original_format,
        queue_state_label(file, locale)
    );

    div()
        .h(theme::ui_rem(FILE_ROW_HEIGHT))
        .w_full()
        .id(element_id("file-list-row", &select_id))
        .debug_selector({
            let id = select_id.clone();
            move || format!("file-list-row-{id}")
        })
        .role(gpui::Role::ListItem)
        .aria_label(row_accessible_label)
        .aria_selected(is_selected)
        .group(group_name.clone())
        .flex()
        .items_center()
        .gap_0()
        .relative()
        .pl(theme::ui_rem(theme::metrics::CARD_PADDING))
        .pr(theme::ui_rem(crate::app::components::FRAME_SCROLLBAR_WIDTH))
        .bg(if is_selected {
            color(palette.fill_subtle)
        } else {
            color(palette.transparent)
        })
        .hover_style(|style| style.bg(color(palette.fill_subtle)).cursor_default())
        .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
            if root.select_workspace_file(&select_id) {
                cx.notify();
            }
        }))
        .child(file_list_row_columns(file, style, window, cx))
        .child(row_actions_cell(
            file,
            group_name,
            return_focus,
            style,
            window,
            cx,
        ))
        .child(panel_bottom_separator(palette))
}

fn file_list_row_columns(
    file: &FileItem,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let QueueStyle { palette, locale } = style;
    let row_col_selector = |column: &'static str| {
        let id = file.id.clone();
        move || format!("file-list-row-{id}-col-{column}")
    };

    file_list_columns_grid()
        .text_size(theme::ui_rem(theme::TEXT_ROW_BASE_SIZE))
        .child(
            div()
                .col_span(1)
                .min_w_0()
                .debug_selector(row_col_selector("checkbox"))
                .flex()
                .items_center()
                .child(row_checkbox_control(
                    file.id.as_str(),
                    file.name.as_str(),
                    file.is_selected_for_conversion,
                    style,
                    window,
                    cx,
                )),
        )
        .child(
            row_label(file.name.clone(), 5, false, color(palette.text_primary))
                .debug_selector(row_col_selector("name")),
        )
        .child(
            row_label(
                format_file_size(file.size_bytes),
                2,
                true,
                color(palette.text_muted),
            )
            .debug_selector(row_col_selector("size")),
        )
        .child(
            row_label(
                file.original_format.clone(),
                2,
                true,
                color(palette.text_muted),
            )
            .debug_selector(row_col_selector("target")),
        )
        .child(
            row_label(
                queue_state_label(file, locale),
                2,
                true,
                state_tone_color(file.row_state_tone(), palette),
            )
            .debug_selector(row_col_selector("state")),
        )
}

fn file_list_columns_grid() -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .grid()
        .grid_cols(12)
        .gap(theme::ui_rem(WORKSPACE_GAP))
        .items_center()
}

pub(in crate::app) fn header_label(label: &str, span: u16, align_right: bool) -> gpui::Div {
    let cell = div()
        .col_span(span)
        .min_w_0()
        .truncate()
        .font_weight(theme::TEXT_WEIGHT_MEDIUM);
    let cell = if align_right { cell.text_right() } else { cell };
    cell.child(theme::ui_text(label))
}

pub(in crate::app) fn row_label(
    label: String,
    span: u16,
    align_right: bool,
    text_color: Rgba,
) -> gpui::Div {
    let cell = div()
        .col_span(span)
        .min_w_0()
        .truncate()
        .whitespace_nowrap()
        .text_color(text_color);
    let cell = if align_right { cell.text_right() } else { cell };
    cell.child(label)
}

pub(in crate::app) fn row_actions_cell(
    file: &FileItem,
    group_name: String,
    return_focus: &QueueReturnFocus,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> impl IntoElement {
    let file_id = file.id.clone();
    let actions = file.row_actions();
    let mut cell = div()
        .id(element_id("file-row-actions", &file_id))
        .debug_selector({
            let id = file_id.clone();
            move || format!("file-list-row-{id}-col-actions")
        })
        .ml_4()
        .w(theme::ui_rem(FILE_LIST_ACTIONS_WIDTH))
        .flex_shrink_0()
        .h_full()
        .flex()
        .items_center()
        .justify_end()
        .gap_2()
        .opacity(0.0)
        .group_hover_style(group_name, |style| style.opacity(1.0))
        .focusable()
        .tab_stop(false)
        .contains_focus(|style| style.opacity(1.0))
        .on_click(cx.listener(|_, _: &ClickEvent, _window, cx| {
            cx.stop_propagation();
        }));

    if let Some(button) = row_stats_button(file, return_focus, style, window, cx) {
        cell = cell.child(button);
    }
    for action in [ResultAction::Open, ResultAction::Reveal] {
        if let Some(button) = row_result_action_button(
            &file_id,
            file.completed_output_path().is_some(),
            action,
            style,
            window,
            cx,
        ) {
            cell = cell.child(button);
        }
    }

    if let Some(primary) =
        row_primary_action_button(file_id.clone(), actions.primary, style, window, cx)
    {
        cell = cell.child(primary);
    }
    if let Some(secondary) =
        row_secondary_action_button(file_id, actions.secondary, return_focus, style, window, cx)
    {
        cell = cell.child(secondary);
    }

    cell
}

fn row_stats_button(
    file: &FileItem,
    return_focus: &QueueReturnFocus,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> Option<gpui::Stateful<gpui::Div>> {
    let QueueStyle { palette, locale } = style;
    let focus = row_action_focus(&file.id, "stats", window, cx);
    if !file.status.has_encoding_statistics() {
        if focus.is_focused(window) {
            return_focus.list.focus(window, cx);
        }
        return None;
    }
    let id = file.id.clone();
    let button_id = element_id("file-row-action-stats", &id);
    let list_focus = return_focus.list.clone();
    Some(
        row_action_button(
            button_id.clone(),
            button_id,
            assets::ICON_LAYOUT_LIST,
            locale.text(Message::QueueStats),
            true,
            RowActionTone::Normal,
            Some(&focus),
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(move |root, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            focus.focus(window, cx);
            root.open_encoding_stats(&id, &list_focus, window, cx);
        })),
    )
}

fn row_result_action_button(
    file_id: &str,
    available: bool,
    action: ResultAction,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> Option<gpui::Stateful<gpui::Div>> {
    let QueueStyle { palette, locale } = style;
    let focus = row_action_focus(file_id, action.key(), window, cx);
    if !available {
        if focus.is_focused(window) {
            row_action_focus(file_id, "secondary", window, cx).focus(window, cx);
        }
        return None;
    }
    let id = file_id.to_string();
    let key = format!("file-row-action-{}", action.key());
    Some(
        row_action_button(
            element_id(&key, file_id),
            element_id(&key, file_id),
            match action {
                ResultAction::Open => assets::ICON_FILE,
                ResultAction::Reveal => assets::ICON_FOLDER_IMPORT,
            },
            locale.text(action.message()),
            true,
            RowActionTone::Normal,
            Some(&focus),
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(move |root, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            root.open_completed_result(&id, action, window, cx);
        })),
    )
}

fn row_primary_action_button(
    file_id: String,
    action: RowPrimaryAction,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> Option<gpui::Stateful<gpui::Div>> {
    let QueueStyle { palette, locale } = style;
    // Pause, Resume and Convert again occupy one keyboard position even when
    // a conversion event changes their label or removes the primary action.
    let focus = row_action_focus(&file_id, "primary", window, cx);
    let (id_prefix, icon, label) = match action {
        RowPrimaryAction::None => {
            if focus.is_focused(window) {
                row_action_focus(&file_id, "secondary", window, cx).focus(window, cx);
            }
            return None;
        }
        RowPrimaryAction::Pause => (
            "file-row-action-pause",
            assets::ICON_PAUSE,
            locale.text(Message::QueuePause),
        ),
        RowPrimaryAction::Resume => (
            "file-row-action-resume",
            assets::ICON_PLAY,
            locale.text(Message::QueueResume),
        ),
        RowPrimaryAction::Reconvert => (
            "file-row-action-reconvert",
            assets::ICON_REFRESH,
            locale.text(Message::QueueAgain),
        ),
    };
    let id = file_id;
    Some(
        row_action_button(
            element_id(id_prefix, &id),
            element_id("file-row-action-primary", &id),
            icon,
            label,
            true,
            RowActionTone::Normal,
            Some(&focus),
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
            cx.stop_propagation();
            let changed = match action {
                RowPrimaryAction::None => false,
                RowPrimaryAction::Pause => root.pause_conversion_task(&id),
                RowPrimaryAction::Resume => root.resume_conversion_task(&id),
                RowPrimaryAction::Reconvert => root.prepare_file_for_reconversion(&id),
            };
            if changed {
                cx.notify();
            }
        })),
    )
}

fn row_secondary_action_button(
    file_id: String,
    action: RowSecondaryAction,
    return_focus: &QueueReturnFocus,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> Option<gpui::Stateful<gpui::Div>> {
    let QueueStyle { palette, locale } = style;
    let focus = row_action_focus(&file_id, "secondary", window, cx);
    let queue_focus = return_focus.list.clone();
    let welcome_focus = return_focus.welcome.clone();
    let (id_prefix, icon, label) = match action {
        RowSecondaryAction::None => {
            if focus.is_focused(window) {
                queue_focus.focus(window, cx);
            }
            return None;
        }
        RowSecondaryAction::Cancel => (
            "file-row-action-cancel",
            assets::ICON_SQUARE,
            locale.text(Message::QueueCancel),
        ),
        RowSecondaryAction::Delete => (
            "file-row-action-delete",
            assets::ICON_TRASH,
            locale.text(Message::QueueRemove),
        ),
    };
    let id = file_id;
    Some(
        row_action_button(
            element_id(id_prefix, &id),
            element_id("file-row-action-secondary", &id),
            icon,
            label,
            true,
            RowActionTone::Destructive,
            Some(&focus),
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(move |root, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            let changed = match action {
                RowSecondaryAction::None => false,
                RowSecondaryAction::Cancel => root.cancel_conversion_task(&id),
                RowSecondaryAction::Delete => root.remove_file_from_queue(&id),
            };
            if changed {
                if action == RowSecondaryAction::Delete && focus.is_focused(window) {
                    if root.file_queue.files().is_empty() {
                        welcome_focus.focus(window, cx);
                    } else {
                        queue_focus.focus(window, cx);
                    }
                }
                cx.notify();
            }
        })),
    )
}

fn row_action_focus(
    file_id: &str,
    slot: &str,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::FocusHandle {
    window
        .use_keyed_state(format!("file-row-{slot}-focus-{file_id}"), cx, |_, cx| {
            cx.focus_handle().tab_stop(true)
        })
        .read(cx)
        .clone()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) enum RowActionTone {
    Normal,
    Destructive,
}

#[expect(
    clippy::too_many_arguments,
    reason = "Row actions keep their semantic tone, state, palette, and render context explicit."
)]
pub(in crate::app) fn row_action_button(
    id: String,
    motion_key: String,
    icon: &'static str,
    label: String,
    enabled: bool,
    tone: RowActionTone,
    focus: Option<&gpui::FocusHandle>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let variant = match tone {
        RowActionTone::Normal => FrameIconButtonVariant::Ghost,
        RowActionTone::Destructive => FrameIconButtonVariant::DestructiveGhost,
    };

    frame_icon_button_with_motion_key(
        id,
        motion_key,
        icon,
        label,
        variant,
        enabled,
        FrameIconButtonSize {
            button: FILE_LIST_ACTION_BUTTON_SIZE,
            icon: FILE_LIST_ACTION_ICON_SIZE,
        },
        focus,
        palette,
        window,
        cx,
    )
}
pub(in crate::app) fn row_checkbox_control(
    file_id: &str,
    file_name: &str,
    is_checked: bool,
    style: QueueStyle,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> impl IntoElement {
    let QueueStyle { palette, locale } = style;
    let label = locale.text(Message::QueueSelectFile {
        name: file_name.to_owned(),
    });
    let click_id = file_id.to_string();
    let key_id = file_id.to_string();

    div()
        .id(element_id("file-row-checkbox-hit-area", file_id))
        .w(theme::ui_rem(theme::MIN_HIT_AREA))
        .h(theme::ui_rem(FILE_ROW_HEIGHT))
        .flex()
        .items_center()
        .justify_start()
        .cursor_default()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            button_mouse_down(true, window, cx);
        })
        .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
            cx.stop_propagation();
            let mut changed = root.select_workspace_file(&click_id);
            changed |= root.toggle_file_batch_selection(&click_id).is_some();
            if changed {
                cx.notify();
            }
        }))
        .child(apply_accessible_checkbox(
            frame_checkbox_indicator(
                format!("file-row-checkbox-{file_id}"),
                is_checked,
                false,
                false,
                palette,
                window,
                cx,
            )
            .id(element_id("file-row-checkbox", file_id))
            .on_key_down(cx.listener(
                move |root, event: &gpui::KeyDownEvent, _window, cx| {
                    if !matches!(event.keystroke.key.as_str(), "space" | "enter") {
                        return;
                    }
                    cx.stop_propagation();
                    let mut changed = root.select_workspace_file(&key_id);
                    changed |= root.toggle_file_batch_selection(&key_id).is_some();
                    if changed {
                        cx.notify();
                    }
                },
            )),
            label,
            true,
            is_checked,
            false,
            palette,
        ))
}

pub(in crate::app) const fn state_tone_color(
    tone: FileStateTone,
    palette: &theme::ThemePalette,
) -> Rgba {
    match tone {
        FileStateTone::Foreground => color(palette.text_primary),
        FileStateTone::Muted => color(palette.text_muted),
        FileStateTone::Blue => color(palette.accent),
        FileStateTone::Amber => color(palette.warning),
        FileStateTone::Red => color(palette.danger),
    }
}

fn queue_state_label(file: &FileItem, locale: Locale) -> String {
    use crate::file_queue::FileStatus;
    locale.text(match file.status {
        FileStatus::Idle => Message::QueueIdle,
        FileStatus::Completed => Message::QueueReady,
        FileStatus::Queued => Message::QueueQueued,
        FileStatus::Error => Message::QueueError,
        FileStatus::Converting | FileStatus::Paused | FileStatus::Cancelling => {
            return file.row_state_label();
        }
    })
}
