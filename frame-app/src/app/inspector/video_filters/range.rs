use crate::app::components::{
    frame_checkbox_row, frame_slider, frame_slider_fraction_from_bounds, frame_slider_handle,
};
use crate::app::inspector::shared::{
    settings_filter_slider_row, settings_filter_subcontrols, signed_range_fraction,
    signed_range_value_for_key, signed_range_value_from_fraction,
};
use crate::app::inspector::video_filters::controls::{
    localize_filter_text, settings_video_filter_reset,
};
use crate::app::inspector::video_filters::spec::{
    VideoFilterRangeSpec, apply_video_filter_range, video_handle_id, video_slider_id,
    video_slider_label, video_target_id,
};
use crate::app::root::FrameRoot;
use crate::i18n::{Locale, Message};
use crate::theme;
use gpui::prelude::*;
use gpui::{Context, DragMoveEvent, IntoElement, Render, Window, div};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum VideoFilterRangeTarget {
    Brightness,
    Contrast,
    Saturation,
    Gamma,
    Hue,
    Temperature,
    Sharpen,
    GaussianBlur,
    Deband,
    Deblock,
    Vignette,
    LensK1,
    LensK2,
    Speed,
    FadeIn,
    FadeOut,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct VideoFilterRangeDrag {
    pub(super) target: VideoFilterRangeTarget,
    pub(super) min: i32,
    pub(super) max: i32,
}

pub(super) struct VideoFilterRangeDragPreview;

impl Render for VideoFilterRangeDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(theme::ui_rem(0.0)).h(theme::ui_rem(0.0))
    }
}

pub(super) fn settings_video_filter_range_field(
    locale: Locale,
    spec: VideoFilterRangeSpec,
    settings_disabled: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let unavailable = !spec.available;
    let toggle_disabled = settings_disabled || (unavailable && !spec.enabled);
    let slider_disabled = settings_disabled || unavailable || !spec.enabled;

    let toggle = frame_checkbox_row(
        format!(
            "settings-video-filter-{}-toggle",
            video_target_id(spec.target)
        ),
        localize_filter_text(locale, spec.label),
        if unavailable {
            locale.text(Message::FilterUnavailable)
        } else {
            String::new()
        },
        spec.enabled,
        toggle_disabled,
        palette,
        window,
        cx,
        move |root, _event, _window, cx| {
            if toggle_disabled {
                return;
            }
            if root.update_selected_config(|config| {
                apply_video_filter_range(config, spec.target, !spec.enabled, spec.value)
            }) {
                cx.notify();
            }
        },
    );
    let slider = settings_video_filter_range_slider(
        locale,
        spec.value,
        spec.min,
        spec.max,
        slider_disabled,
        spec.target,
        palette,
        window,
        cx,
    );
    let reset = settings_video_filter_reset(
        locale,
        spec.target,
        spec.default_value,
        false,
        toggle_disabled,
        palette,
        window,
        cx,
    );
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(toggle)
        .child(
            settings_filter_subcontrols().child(settings_filter_slider_row(
                slider,
                spec.value_label,
                reset,
                palette,
            )),
        )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Range controls require domain limits, target, state and rendering context."
)]
pub(super) fn settings_video_filter_range_slider(
    locale: Locale,
    value: i32,
    min: i32,
    max: i32,
    disabled: bool,
    target: VideoFilterRangeTarget,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let fraction = signed_range_fraction(value, min, max);
    let drag = VideoFilterRangeDrag { target, min, max };
    let owner = cx.entity();
    let decrement_owner = owner.clone();

    frame_slider(
        video_slider_id(target),
        localize_filter_text(locale, video_slider_label(target)),
        fraction,
        disabled,
        palette,
        window,
        cx,
    )
    .on_a11y_action(gpui::AccessibleAction::Increment, move |_, _window, cx| {
        if disabled {
            return;
        }
        owner.update(cx, move |root, cx| {
            if let Some(next) = signed_range_value_for_key(value, min, max, "right")
                && root.update_selected_config(|config| {
                    apply_video_filter_range(config, target, true, next)
                })
            {
                root.defer_filter_preview_reconfigure(cx);
                cx.notify();
            }
        });
    })
    .on_a11y_action(gpui::AccessibleAction::Decrement, move |_, _window, cx| {
        if disabled {
            return;
        }
        decrement_owner.update(cx, move |root, cx| {
            if let Some(next) = signed_range_value_for_key(value, min, max, "left")
                && root.update_selected_config(|config| {
                    apply_video_filter_range(config, target, true, next)
                })
            {
                root.defer_filter_preview_reconfigure(cx);
                cx.notify();
            }
        });
    })
    .when(!disabled, |slider| {
        slider.on_drag(drag, |_drag, _position, _window, cx| {
            cx.new(|_| VideoFilterRangeDragPreview)
        })
    })
    .on_drag_move(cx.listener(
        |root, event: &DragMoveEvent<VideoFilterRangeDrag>, window, cx| {
            let drag = *event.drag(cx);
            let fraction = frame_slider_fraction_from_bounds(
                event.event.position,
                event.bounds,
                window.rem_size(),
            );
            let value = signed_range_value_from_fraction(fraction, drag.min, drag.max);
            if root.update_selected_config(|config| {
                apply_video_filter_range(config, drag.target, true, value)
            }) {
                root.defer_filter_preview_reconfigure(cx);
                cx.notify();
            }
        },
    ))
    .on_key_down(
        cx.listener(move |root, event: &gpui::KeyDownEvent, _window, cx| {
            let Some(value) =
                signed_range_value_for_key(value, min, max, event.keystroke.key.as_str())
            else {
                return;
            };
            if root.update_selected_config(|config| {
                apply_video_filter_range(config, target, true, value)
            }) {
                root.defer_filter_preview_reconfigure(cx);
                cx.notify();
            }
            cx.stop_propagation();
        }),
    )
    .child(
        frame_slider_handle(video_handle_id(target), fraction, !disabled).when(
            !disabled,
            |handle| {
                handle.on_drag(drag, |_drag, _position, _window, cx| {
                    cx.new(|_| VideoFilterRangeDragPreview)
                })
            },
        ),
    )
}
