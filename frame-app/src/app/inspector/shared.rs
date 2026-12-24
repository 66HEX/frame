use crate::app::components::{frame_badge, frame_description, frame_field, frame_label};
use crate::app::primitives::color;
use crate::numeric::{rounded_f64_to_u32, u32_to_f32};
use crate::settings::SettingsTab;
use crate::{assets, theme};
use gpui::div;
use gpui::prelude::{IntoElement, ParentElement, Styled};

pub(in crate::app) fn settings_field_label(
    label: &str,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    frame_label(theme::ui_text(label), palette)
}

pub(in crate::app::inspector) fn settings_sub_label(
    label: &str,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    settings_field_label(label, palette).text_color(color(palette.text_muted))
}

pub(in crate::app::inspector) fn settings_filter_group(
    title: &str,
    items: impl IntoIterator<Item = gpui::AnyElement>,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    super::panel::settings_section(title, palette)
        .child(crate::app::components::frame_field_group().children(items))
}

pub(in crate::app::inspector) fn settings_filter_subcontrols() -> gpui::Div {
    frame_field().min_w_0().pl(theme::ui_rem(
        theme::metrics::CHECKBOX_SIZE + theme::metrics::FIELD_GAP,
    ))
}

pub(in crate::app::inspector) fn settings_filter_slider_row(
    slider: impl IntoElement,
    value: String,
    reset: impl IntoElement,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(theme::ui_rem(theme::metrics::FIELD_GAP))
        .child(div().min_w_0().flex_1().child(slider))
        .child(
            div()
                .min_w(theme::ui_rem(60.0))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .child(settings_value_badge(value, palette)),
        )
        .child(reset)
}

pub(in crate::app) fn settings_value_badge(
    value: String,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    frame_badge(value, palette)
}

pub(in crate::app) fn settings_hint_text(
    text: &str,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    frame_description(theme::ui_text(text), palette)
}

pub(in crate::app) fn settings_warning_text(
    text: &str,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    frame_description(theme::ui_text(text), palette).text_color(color(palette.danger))
}

pub(in crate::app) fn settings_value_row(
    label: &str,
    value: impl Into<String>,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    div()
        .grid()
        .grid_cols(2)
        .gap_4()
        .child(
            div()
                .text_color(color(palette.text_muted))
                .child(theme::ui_text(label)),
        )
        .child(
            div()
                .text_right()
                .text_color(color(palette.text_primary))
                .child(value.into()),
        )
}

pub(in crate::app) const fn settings_tab_icon(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::Metadata => assets::ICON_FILE_UP,
        SettingsTab::Output => assets::ICON_FILE_DOWN,
        SettingsTab::Presets => assets::ICON_BOOKMARK,
    }
}

pub(in crate::app::inspector) fn format_tenths_seconds(tenths: i32) -> String {
    let clamped = tenths.clamp(1, 300);
    format!("{}.{} s", clamped / 10, clamped % 10)
}

pub(in crate::app::inspector) fn format_lens_coefficient(percent: i32) -> String {
    format!("{:.2}", f64::from(percent.clamp(-100, 100)) / 100.0)
}

pub(in crate::app) fn is_lossless_audio_codec(codec: &str) -> bool {
    matches!(codec, "flac" | "alac" | "pcm_s16le" | "pcm_bluray")
}

pub(in crate::app) fn parse_audio_value(value: &str, fallback: u32) -> u32 {
    value.trim().parse::<u32>().unwrap_or(fallback)
}

pub(in crate::app) fn range_fraction(value: u32, min: u32, max: u32) -> f32 {
    if max <= min {
        return 0.0;
    }
    let value = value.clamp(min, max) - min;
    u32_to_f32(value) / u32_to_f32(max - min)
}

pub(in crate::app) fn range_value_from_fraction(fraction: f64, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    let span = f64::from(max - min);
    rounded_f64_to_u32(fraction.clamp(0.0, 1.0).mul_add(span, f64::from(min)))
}

pub(in crate::app) fn range_value_for_key(
    value: u32,
    min: u32,
    max: u32,
    key: &str,
) -> Option<u32> {
    if max <= min {
        return None;
    }

    let value = value.clamp(min, max);
    let page_step = ((max - min) / 10).max(1);
    let next = match key {
        "left" | "down" => value.saturating_sub(1),
        "right" | "up" => value.saturating_add(1),
        "pageup" => value.saturating_add(page_step),
        "pagedown" => value.saturating_sub(page_step),
        "home" => min,
        "end" => max,
        _ => return None,
    };

    Some(next.clamp(min, max))
}

pub(in crate::app::inspector) fn signed_range_fraction(value: i32, min: i32, max: i32) -> f32 {
    if max <= min {
        return 0.0;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "Filter slider ranges are small bounded UI values."
    )]
    {
        ((value.clamp(min, max) - min) as f32) / ((max - min) as f32)
    }
}

pub(in crate::app::inspector) fn signed_range_value_from_fraction(
    fraction: f64,
    min: i32,
    max: i32,
) -> i32 {
    if max <= min {
        return min;
    }
    let span = f64::from(max - min);
    let value = fraction
        .clamp(0.0, 1.0)
        .mul_add(span, f64::from(min))
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Value is rounded and clamped into i32 range before casting."
    )]
    {
        value as i32
    }
}

pub(in crate::app::inspector) fn signed_range_value_for_key(
    value: i32,
    min: i32,
    max: i32,
    key: &str,
) -> Option<i32> {
    let offset = u32::try_from(value.clamp(min, max) - min).ok()?;
    let span = u32::try_from(max - min).ok()?;
    let next = range_value_for_key(offset, 0, span, key)?;
    i32::try_from(next).ok().map(|next| next + min)
}

/// Track inclusion retains multi-track export while using the same compact
/// binary Tabs pattern as every other two-option setting.
#[expect(
    clippy::too_many_arguments,
    reason = "Track fields receive their accessible identity, metadata, selection and render context explicitly."
)]
pub(in crate::app) fn settings_track_choice(
    locale: crate::i18n::Locale,
    id: String,
    title: String,
    detail: String,
    selected: bool,
    enabled: bool,
    on_change: impl Fn(
        &mut crate::app::root::FrameRoot,
        &mut gpui::Window,
        &mut gpui::Context<crate::app::root::FrameRoot>,
    ) + 'static,
    palette: &'static theme::ThemePalette,
    window: &mut gpui::Window,
    cx: &mut gpui::Context<crate::app::root::FrameRoot>,
) -> gpui::Div {
    let control = crate::app::components::frame_boolean_field(
        id,
        title.clone(),
        selected,
        enabled,
        [
            &locale.text(crate::i18n::Message::TrackExclude),
            &locale.text(crate::i18n::Message::TrackInclude),
        ],
        move |root, _, window, cx| on_change(root, window, cx),
        palette,
        window,
        cx,
    );
    div()
        .flex()
        .items_center()
        .gap(theme::ui_rem(8.0))
        .min_w_0()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(frame_label(title, palette))
                .child(frame_description(detail, palette)),
        )
        .child(div().w(theme::ui_rem(144.0)).flex_shrink_0().child(control))
}
