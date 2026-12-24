use crate::app::components::frame_toolbar;
use crate::app::components::{FrameTooltip, TooltipPlacement};
use crate::app::layout::{
    PREVIEW_TOOLBAR_BUTTON_SIZE, PREVIEW_TOOLBAR_ICON_SIZE, PREVIEW_TOOLBAR_OFFSET,
};
use crate::app::preview::crop_overlay::FlipAxis;
use crate::app::preview::panel::{PreviewShellState, PreviewToolFocuses};
use crate::app::preview::preview_visual_controls_enabled;
use crate::app::preview::source_export_toolbar::{
    SourceFrameExportControl, SourceFrameToolbarAction,
};
use crate::app::preview::state::PreviewCanvasZoomDirection;
use crate::app::primitives::{ButtonVariant, color};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::{assets, theme};
use gpui::prelude::{FluentBuilder, ParentElement, Styled};
use gpui::{
    ClickEvent, Context, FocusHandle, InteractiveElement, StatefulInteractiveElement, Window, div,
    px, relative,
};

const PREVIEW_TOOLBAR_PADDING: f32 = 4.0;
const PREVIEW_TOOLBAR_GAP: f32 = theme::metrics::CONTROL_GAP;
const PREVIEW_TOOLBAR_VERTICAL_SEPARATOR_HEIGHT: f32 = 18.0;
const PREVIEW_TOOLBAR_BUTTON_COUNT: f32 = 5.0;
const PREVIEW_TOOLBAR_GAP_COUNT: f32 = 4.0;

pub(in crate::app) const fn preview_toolbar_height() -> f32 {
    (PREVIEW_TOOLBAR_PADDING * 2.0)
        + (PREVIEW_TOOLBAR_BUTTON_SIZE * PREVIEW_TOOLBAR_BUTTON_COUNT)
        + (PREVIEW_TOOLBAR_GAP * PREVIEW_TOOLBAR_GAP_COUNT)
}

pub(in crate::app) const fn preview_toolbar_width() -> f32 {
    PREVIEW_TOOLBAR_PADDING * 2.0 + PREVIEW_TOOLBAR_BUTTON_SIZE
}

pub(in crate::app) const fn preview_zoom_toolbar_width() -> f32 {
    PREVIEW_TOOLBAR_PADDING * 2.0 + PREVIEW_TOOLBAR_BUTTON_SIZE * 2.0 + 8.0
}

pub(in crate::app) const fn preview_toolbar_center_margin() -> f32 {
    -(preview_toolbar_height() / 2.0)
}

#[expect(
    clippy::too_many_lines,
    reason = "The declarative toolbar layout keeps its mutually dependent controls in visual order."
)]
pub(in crate::app) fn preview_toolbar(
    state: &PreviewShellState,
    focuses: PreviewToolFocuses<'_>,
    source_frame_export: Option<SourceFrameExportControl<'_>>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let palette = state.palette;
    let transform_enabled = preview_visual_controls_enabled(state);
    let crop_enabled = transform_enabled && state.crop.has_crop_dimensions;
    let overlay_visible = state.availability.media_kind != crate::preview::PreviewMediaKind::Image;
    let overlay_enabled = transform_enabled && state.availability.overlay_available;
    let center_margin = preview_toolbar_center_margin()
        + if overlay_visible {
            0.0
        } else {
            f32::midpoint(PREVIEW_TOOLBAR_BUTTON_SIZE, PREVIEW_TOOLBAR_GAP)
        }
        - if source_frame_export.is_some() {
            f32::midpoint(PREVIEW_TOOLBAR_BUTTON_SIZE, PREVIEW_TOOLBAR_GAP)
        } else {
            0.0
        };
    let ui_scale = f64::from(window.rem_size().as_f32() / crate::appearance::BASE_REM_PX);
    let horizontal = state.canvas.viewport_height > 0.0
        && state.canvas.viewport_height
            < f64::from((-center_margin).mul_add(2.0, PREVIEW_TOOLBAR_OFFSET * 2.0)) * ui_scale;

    frame_toolbar(palette)
        .absolute()
        .top(relative(0.5))
        .mt(theme::ui_rem(center_margin))
        .left(theme::ui_rem(PREVIEW_TOOLBAR_OFFSET))
        .flex()
        .flex_col()
        .when(horizontal, |toolbar| {
            toolbar
                .flex_row()
                .top(theme::ui_rem(PREVIEW_TOOLBAR_OFFSET))
                .mt_0()
        })
        .gap(theme::ui_rem(PREVIEW_TOOLBAR_GAP))
        .child(
            preview_tool_button(
                "preview-tool-rotate",
                assets::ICON_ROTATE_CW,
                state.locale.text(Message::PreviewRotate),
                None,
                transform_enabled,
                TooltipPlacement::Right,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                if root.rotate_selected_preview() {
                    cx.notify();
                }
            })),
        )
        .child(
            preview_tool_button(
                "preview-tool-flip-horizontal",
                assets::ICON_FLIP_HORIZONTAL,
                state.locale.text(Message::PreviewFlipHorizontal),
                Some(state.crop.flip_horizontal),
                transform_enabled,
                TooltipPlacement::Right,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                if root.toggle_selected_flip(FlipAxis::Horizontal) {
                    cx.notify();
                }
            })),
        )
        .child(
            preview_tool_button(
                "preview-tool-flip-vertical",
                assets::ICON_FLIP_VERTICAL,
                state.locale.text(Message::PreviewFlipVertical),
                Some(state.crop.flip_vertical),
                transform_enabled,
                TooltipPlacement::Right,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                if root.toggle_selected_flip(FlipAxis::Vertical) {
                    cx.notify();
                }
            })),
        )
        .child(
            preview_tool_button_with_focus(
                "preview-tool-crop",
                assets::ICON_CROP,
                state.locale.text(Message::PreviewCrop),
                Some(state.crop.crop_mode || state.crop.applied_crop.is_some()),
                crop_enabled,
                focuses.crop,
                TooltipPlacement::Right,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                if root.toggle_selected_crop_mode() {
                    cx.notify();
                }
            })),
        )
        .when(overlay_visible, |toolbar| {
            toolbar.child(
                preview_tool_button_with_focus(
                    "preview-tool-overlay",
                    assets::ICON_FILE_IMAGE,
                    state.locale.text(Message::PreviewOverlay),
                    Some(state.overlay.overlay_mode || state.overlay.has_overlay),
                    overlay_enabled,
                    focuses.overlay,
                    TooltipPlacement::Right,
                    palette,
                    window,
                    cx,
                )
                .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
                    if root.trigger_selected_overlay(window, cx) {
                        cx.notify();
                    }
                })),
            )
        })
        .when_some(source_frame_export, |toolbar, control| {
            toolbar.child(source_frame_export_button(
                state.locale,
                control,
                palette,
                window,
                cx,
            ))
        })
}

pub(in crate::app) fn source_frame_only_toolbar(
    locale: Locale,
    control: SourceFrameExportControl<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    frame_toolbar(palette)
        .absolute()
        .top(theme::ui_rem(PREVIEW_TOOLBAR_OFFSET))
        .left(theme::ui_rem(PREVIEW_TOOLBAR_OFFSET))
        .child(source_frame_export_button(
            locale, control, palette, window, cx,
        ))
}

fn source_frame_export_button(
    locale: Locale,
    control: SourceFrameExportControl<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let action = control.action;
    let (icon, label, description) = match action {
        SourceFrameToolbarAction::Export => (
            assets::ICON_CAMERA_FRAME,
            Message::ExportSourceFrame,
            Message::ExportSourceDescription,
        ),
        SourceFrameToolbarAction::Cancel => (
            assets::ICON_CLOSE,
            if control.enabled {
                Message::ExportCancel
            } else {
                Message::ExportCancelling
            },
            Message::ExportCancelHint,
        ),
    };
    preview_tool_button_with_focus(
        "source-frame-export",
        icon,
        locale.text(label),
        None,
        control.enabled,
        control.focus,
        TooltipPlacement::Right,
        palette,
        window,
        cx,
    )
    .aria_description(locale.text(description))
    .on_click(
        cx.listener(move |root, _: &ClickEvent, _, cx| match action {
            SourceFrameToolbarAction::Export => root.start_source_frame_export(cx),
            SourceFrameToolbarAction::Cancel => root.cancel_source_frame_export(cx),
        }),
    )
}

pub(in crate::app) fn source_frame_cancel_button(
    locale: Locale,
    focus: &FocusHandle,
    enabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    source_frame_export_button(
        locale,
        SourceFrameExportControl {
            focus,
            enabled,
            action: SourceFrameToolbarAction::Cancel,
        },
        palette,
        window,
        cx,
    )
}

pub(in crate::app) fn preview_zoom_toolbar(
    state: &PreviewShellState,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let palette = state.palette;
    let enabled = preview_visual_controls_enabled(state);

    frame_toolbar(palette)
        .absolute()
        .right(theme::ui_rem(PREVIEW_TOOLBAR_OFFSET))
        .bottom(theme::ui_rem(PREVIEW_TOOLBAR_OFFSET))
        .flex()
        .gap_2()
        .rounded(theme::ui_rem(theme::RADIUS_MD + PREVIEW_TOOLBAR_PADDING))
        .p(theme::ui_rem(4.0))
        .shadow(theme::shadows::FLOATING.shadows())
        .child(
            preview_tool_button(
                "preview-zoom-out",
                assets::ICON_MINUS,
                state.locale.text(Message::PreviewZoomOut),
                None,
                enabled,
                TooltipPlacement::Above,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                if root.zoom_preview_canvas(PreviewCanvasZoomDirection::Out, cx) {
                    cx.notify();
                }
            })),
        )
        .child(
            preview_tool_button(
                "preview-zoom-in",
                assets::ICON_PLUS,
                state.locale.text(Message::PreviewZoomIn),
                None,
                enabled,
                TooltipPlacement::Above,
                palette,
                window,
                cx,
            )
            .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                if root.zoom_preview_canvas(PreviewCanvasZoomDirection::In, cx) {
                    cx.notify();
                }
            })),
        )
}

pub(in crate::app) fn preview_toolbar_vertical_separator(
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    div()
        .flex_none()
        .h(theme::ui_rem(PREVIEW_TOOLBAR_VERTICAL_SEPARATOR_HEIGHT))
        .w(px(theme::shadows::EDGE_WIDTH))
        .bg(color(palette.fill_selected))
}

#[expect(
    clippy::too_many_arguments,
    reason = "Toolbar buttons keep semantics, interaction state, palette, and render context explicit."
)]
pub(in crate::app) fn preview_tool_button(
    id: impl Into<String>,
    icon: &'static str,
    label: impl Into<String>,
    selected: Option<bool>,
    enabled: bool,
    tooltip_placement: TooltipPlacement,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    preview_tool_button_inner(
        id,
        icon,
        label,
        selected,
        enabled,
        None,
        tooltip_placement,
        palette,
        window,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Preview tool buttons need explicit focus handles for modal focus restoration."
)]
pub(in crate::app) fn preview_tool_button_with_focus(
    id: impl Into<String>,
    icon: &'static str,
    label: impl Into<String>,
    selected: Option<bool>,
    enabled: bool,
    focus: &FocusHandle,
    tooltip_placement: TooltipPlacement,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    preview_tool_button_inner(
        id,
        icon,
        label,
        selected,
        enabled,
        Some(focus),
        tooltip_placement,
        palette,
        window,
        cx,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "The shared tool button builder preserves the existing visual contract and optionally wires a focus handle."
)]
fn preview_tool_button_inner(
    id: impl Into<String>,
    icon: &'static str,
    label: impl Into<String>,
    selected: Option<bool>,
    enabled: bool,
    focus: Option<&FocusHandle>,
    tooltip_placement: TooltipPlacement,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let button_id = id.into();
    let label = label.into();
    let button = crate::app::components::frame_button_base(
        button_id.clone(),
        &label,
        ButtonVariant::Ghost,
        selected.unwrap_or(false),
        enabled,
        theme::metrics::ControlSize::Default,
        palette,
        window,
        cx,
    )
    .when_some(selected, |button, selected| {
        button.aria_toggled(gpui::Toggled::from(selected))
    })
    .w(theme::ui_rem(PREVIEW_TOOLBAR_BUTTON_SIZE))
    .px_0()
    .child(crate::app::components::frame_animated_icon(
        button_id.clone(),
        Some(icon),
        PREVIEW_TOOLBAR_ICON_SIZE,
        None,
        window,
        cx,
    ));
    let button = if let Some(focus) = focus {
        button.track_focus(focus)
    } else {
        button
    };
    FrameTooltip::new(button_id, label)
        .placement(tooltip_placement)
        .for_control(button, focus, enabled, palette, window, cx)
}
