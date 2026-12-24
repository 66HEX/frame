use crate::app::components::{
    frame_checkbox_row_with_focus, frame_progress_track, frame_text_button_with_focus,
};
use crate::app::inspector::settings_section;
use crate::app::model::format_total_size;
use crate::app::preferences::view::AppSettingsDrawerProps;
use crate::app::primitives::{ButtonVariant, color};
use crate::app::root::FrameRoot;
use crate::app::updates::state::UpdateStatus;
use crate::i18n::{Locale, Message};
use crate::{assets, theme};
use gpui::prelude::{ParentElement, Styled};
use gpui::{
    ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, StatefulInteractiveElement,
    Window, div,
};

#[derive(Clone, Copy)]
pub(in crate::app) struct AppSettingsUpdateFocuses<'a> {
    pub(in crate::app) auto_update: &'a FocusHandle,
    pub(in crate::app) check_now: &'a FocusHandle,
    pub(in crate::app) download: &'a FocusHandle,
    pub(in crate::app) skip: &'a FocusHandle,
    pub(in crate::app) install: &'a FocusHandle,
}

pub(in crate::app) fn app_settings_updates_section(
    props: &AppSettingsDrawerProps<'_>,
    focuses: AppSettingsUpdateFocuses<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let locale = props.appearance.language.locale();
    let palette = props.palette;
    let update_status = props.update_status;
    let update_install_ready = props.update_install_ready;
    let busy = update_status.is_busy();
    let mut section = settings_section(&locale.text(Message::Updates), palette)
        .child(frame_checkbox_row_with_focus(
            "app-settings-auto-update-check",
            locale.text(Message::AutoCheck),
            locale.text(Message::AutoCheckHint),
            props.auto_update_check,
            false,
            focuses.auto_update,
            palette,
            window,
            cx,
            |root, _event, _window, cx| {
                if root.toggle_auto_update_check(cx) {
                    cx.notify();
                }
            },
        ))
        .child(update_check_now_button(
            locale,
            busy,
            focuses.check_now,
            palette,
            window,
            cx,
        ))
        .child(update_status_label(
            locale,
            update_status,
            update_install_ready,
            palette,
        ));

    if let UpdateStatus::Downloading {
        progress_percent,
        received_bytes,
        total_bytes,
        ..
    } = update_status
    {
        section = section.child(update_progress_bar(locale, *progress_percent, palette));
        section = section.child(update_download_detail(
            locale,
            *received_bytes,
            *total_bytes,
            *progress_percent,
            palette,
        ));
    }

    if let Some(row) = update_action_row(
        locale,
        update_status,
        update_install_ready,
        focuses,
        palette,
        window,
        cx,
    ) {
        section = section.child(row);
    }

    section
}

pub(in crate::app) fn update_status_label(
    locale: Locale,
    status: &UpdateStatus,
    update_install_ready: bool,
    palette: &'static theme::ThemePalette,
) -> gpui::Stateful<gpui::Div> {
    let tone = match status {
        UpdateStatus::Error(_) => palette.danger,
        UpdateStatus::Disabled(_) => palette.warning,
        _ => palette.text_muted,
    };
    let text = update_status_text(locale, status, update_install_ready);

    div()
        .id("app-settings-update-status")
        .role(gpui::Role::Status)
        .aria_label(text.clone())
        .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
        .text_color(color(tone))
        .child(theme::ui_text_owned(text))
}

pub(in crate::app) fn update_status_text(
    locale: Locale,
    status: &UpdateStatus,
    update_install_ready: bool,
) -> String {
    locale.text(match status {
        UpdateStatus::Idle => Message::UpdateIdle,
        UpdateStatus::Checking => Message::UpdateChecking,
        UpdateStatus::UpToDate => Message::UpToDate,
        UpdateStatus::Available(info) => Message::UpdateAvailable {
            version: info.version.to_string(),
        },
        UpdateStatus::Downloading {
            version,
            progress_percent,
            ..
        } => progress_percent.map_or_else(
            || Message::Downloading {
                version: version.clone(),
            },
            |percent| Message::DownloadingPercent {
                version: version.clone(),
                percent,
            },
        ),
        UpdateStatus::ReadyToInstall(_) if !update_install_ready => Message::InstallWait,
        UpdateStatus::ReadyToInstall(package) => Message::InstallReady {
            version: package.version.to_string(),
        },
        UpdateStatus::Installing => Message::Installing,
        UpdateStatus::Disabled(explanation) => return locale.text(explanation),
        UpdateStatus::Error(error) => Message::UpdateFailure {
            detail: error.clone(),
        },
    })
}

pub(in crate::app) fn update_progress_bar(
    locale: Locale,
    progress_percent: Option<u8>,
    palette: &'static theme::ThemePalette,
) -> gpui::Stateful<gpui::Div> {
    let fraction = progress_percent.map_or(0.0, |percent| f32::from(percent) / 100.0);
    let numeric_percent = progress_percent.map_or(0.0, f64::from);
    let value_text = progress_percent.map_or_else(
        || locale.text(Message::ProgressUnknown),
        |percent| format!("{percent}%"),
    );

    frame_progress_track(fraction, palette)
        .id("app-settings-update-progress")
        .role(gpui::Role::ProgressIndicator)
        .aria_label(locale.text(Message::ProgressLabel))
        .aria_numeric_value(numeric_percent)
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(100.0)
        .aria_value(value_text)
}

pub(in crate::app) fn update_download_detail(
    locale: Locale,
    received_bytes: u64,
    total_bytes: Option<u64>,
    progress_percent: Option<u8>,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    let received = format_total_size(received_bytes);
    let detail = locale.text(
        match (total_bytes.map(format_total_size), progress_percent) {
            (Some(total), Some(percent)) => Message::ReceivedPercent {
                received,
                total,
                percent,
            },
            (Some(total), None) => Message::ReceivedTotal { received, total },
            (None, _) => Message::Received { received },
        },
    );

    div()
        .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
        .text_color(color(palette.text_muted))
        .font_features(assets::frame_tabular_number_font_features())
        .child(detail)
}

pub(in crate::app) fn update_action_row(
    locale: Locale,
    status: &UpdateStatus,
    update_install_ready: bool,
    focuses: AppSettingsUpdateFocuses<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> Option<gpui::Div> {
    match status {
        UpdateStatus::Available(_) => Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    frame_text_button_with_focus(
                        "app-settings-update-download",
                        locale.text(Message::Download),
                        if palette.is_light() {
                            ButtonVariant::Accent
                        } else {
                            ButtonVariant::Primary
                        },
                        false,
                        true,
                        focuses.download,
                        palette,
                        window,
                        cx,
                    )
                    .on_click(cx.listener(
                        |root, _: &ClickEvent, _window, cx| {
                            cx.stop_propagation();
                            root.download_available_update(cx);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    frame_text_button_with_focus(
                        "app-settings-update-skip",
                        locale.text(Message::Skip),
                        if palette.is_light() {
                            ButtonVariant::Accent
                        } else {
                            ButtonVariant::Secondary
                        },
                        false,
                        true,
                        focuses.skip,
                        palette,
                        window,
                        cx,
                    )
                    .on_click(cx.listener(
                        |root, _: &ClickEvent, _window, cx| {
                            cx.stop_propagation();
                            if root.skip_available_update(cx) {
                                cx.notify();
                            }
                        },
                    )),
                ),
        ),
        UpdateStatus::ReadyToInstall(_) => Some(
            div().flex().items_center().gap_2().child(
                frame_text_button_with_focus(
                    "app-settings-update-install",
                    locale.text(Message::Install),
                    if palette.is_light() {
                        ButtonVariant::Accent
                    } else {
                        ButtonVariant::Primary
                    },
                    false,
                    update_install_ready,
                    focuses.install,
                    palette,
                    window,
                    cx,
                )
                .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
                    cx.stop_propagation();
                    root.install_downloaded_update(cx);
                    cx.notify();
                })),
            ),
        ),
        UpdateStatus::UpToDate
        | UpdateStatus::Disabled(_)
        | UpdateStatus::Error(_)
        | UpdateStatus::Idle
        | UpdateStatus::Checking
        | UpdateStatus::Downloading { .. }
        | UpdateStatus::Installing => None,
    }
}

pub(in crate::app) fn update_check_now_button(
    locale: Locale,
    busy: bool,
    focus: &FocusHandle,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> impl IntoElement {
    frame_text_button_with_focus(
        "app-settings-update-check-now",
        locale.text(Message::CheckNow),
        if palette.is_light() {
            ButtonVariant::Accent
        } else {
            ButtonVariant::Secondary
        },
        false,
        !busy,
        focus,
        palette,
        window,
        cx,
    )
    .w_full()
    .on_click(cx.listener(move |root, _: &ClickEvent, _window, cx| {
        cx.stop_propagation();
        if !busy {
            root.check_for_updates(true, cx);
            cx.notify();
        }
    }))
}
