use crate::app::components::{
    frame_dialog_close_button, frame_dialog_footer, frame_dialog_header, frame_dialog_overlay,
    frame_dialog_panel, frame_text_button,
};
use crate::app::motion::{motion_is_hidden, surface_motion};
use crate::app::primitives::{ButtonVariant, action_button, color};
use crate::app::root::FrameRoot;
use crate::app::updates::preferences::{update_download_detail, update_progress_bar};
use crate::app::updates::release_notes::{update_release_notes_block, update_release_notes_text};
use crate::app::updates::state::UpdateStatus;
use crate::i18n::{Locale, Message};
use crate::{assets, theme};
use frame_updater::UpdateInfo;
use gpui::prelude::{ParentElement, Styled};
use gpui::{
    ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, ScrollHandle,
    StatefulInteractiveElement, Window, div, relative,
};

#[derive(Clone, Copy)]
pub(in crate::app) struct UpdateDialogView<'a> {
    pub(in crate::app) locale: Locale,
    pub(in crate::app) status: &'a UpdateStatus,
    pub(in crate::app) info: Option<&'a UpdateInfo>,
    pub(in crate::app) install_ready: bool,
    pub(in crate::app) release_notes_scroll_handle: &'a ScrollHandle,
    pub(in crate::app) panel_focus: &'a FocusHandle,
    pub(in crate::app) close_focus: &'a FocusHandle,
    pub(in crate::app) palette: &'static theme::ThemePalette,
}

pub(in crate::app) fn update_dialog(
    is_open: bool,
    view: UpdateDialogView<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> impl IntoElement {
    let palette = view.palette;
    let scope = view.panel_focus.clone();
    let progress = surface_motion("update-dialog-motion", is_open, window, cx);

    if !is_open && motion_is_hidden(progress) {
        cx.defer_in(window, |root, _window, cx| {
            if root.finish_update_dialog_close() {
                cx.notify();
            }
        });
    }

    frame_dialog_overlay(
        "update-dialog",
        update_dialog_panel(0.0, view, window, cx),
        progress,
        is_open,
        palette,
        window,
    )
    .on_key_down(
        cx.listener(move |root, event: &gpui::KeyDownEvent, window, cx| {
            match event.keystroke.key.as_str() {
                "escape" if !root.update_ui.status.is_busy() => {
                    root.close_update_dialog();
                    root.restore_focus_after_update_dialog_close(window, cx);
                    cx.stop_propagation();
                    cx.notify();
                }
                "tab" => {
                    crate::app::accessibility::handle_focus_scope_tab_navigation(
                        event, &scope, window, cx,
                    );
                }
                _ => {}
            }
        }),
    )
    .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
        cx.stop_propagation();
        if !root.update_ui.status.is_busy() {
            root.close_update_dialog();
            root.restore_focus_after_update_dialog_close(window, cx);
            cx.notify();
        }
    }))
}

pub(in crate::app) fn update_dialog_panel(
    panel_offset: f32,
    view: UpdateDialogView<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    let palette = view.palette;
    let locale = view.locale;
    let mut panel = frame_dialog_panel(
        "update-dialog-panel",
        &update_dialog_title(locale, view.status),
        None,
        view.panel_focus,
        palette,
        window,
    )
    .role(gpui::Role::AlertDialog)
    .mt(theme::ui_rem(panel_offset))
    .max_h(relative(0.86))
    .overflow_y_scroll()
    .child(update_dialog_header(
        locale,
        view.status,
        view.close_focus,
        palette,
        window,
        cx,
    ))
    .child(update_dialog_body(
        locale,
        view.status,
        view.info,
        view.install_ready,
        view.release_notes_scroll_handle,
        palette,
    ));

    if matches!(view.status, UpdateStatus::Downloading { .. }) {
        panel = panel.child(update_dialog_download_state(locale, view.status, palette));
    }

    panel.child(update_dialog_footer(
        locale,
        view.status,
        view.install_ready,
        palette,
        window,
        cx,
    ))
}

pub(in crate::app) fn update_dialog_header(
    locale: Locale,
    status: &UpdateStatus,
    close_focus: &FocusHandle,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    frame_dialog_header(
        &update_dialog_title(locale, status),
        update_dialog_kicker(locale, status).as_deref(),
        palette,
    )
    .child(
        frame_dialog_close_button(
            "update-dialog-close",
            &locale.text(Message::UpdateDialogClose),
            !status.is_busy(),
            close_focus,
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            if !root.update_ui.status.is_busy() {
                root.close_update_dialog();
                root.restore_focus_after_update_dialog_close(window, cx);
                cx.notify();
            }
        })),
    )
}

pub(in crate::app) fn update_dialog_body(
    locale: Locale,
    status: &UpdateStatus,
    info: Option<&UpdateInfo>,
    install_ready: bool,
    release_notes_scroll_handle: &ScrollHandle,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    let notes = update_release_notes_text(info);
    let mut body = div().flex().flex_col().gap_3();

    if let Some(summary) = update_dialog_summary(locale, status, notes.is_some(), install_ready) {
        body = body.child(
            div()
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .line_height(relative(1.625))
                .text_color(color(palette.text_muted))
                .child(theme::ui_text_owned(summary)),
        );
    }

    if let Some(notes) = notes.as_deref() {
        body = body.child(update_release_notes_block(
            locale,
            notes,
            release_notes_scroll_handle,
            palette,
        ));
    }

    if let UpdateStatus::Error(error) = status {
        body = body.child(
            div()
                .id("update-dialog-error-alert")
                .role(gpui::Role::Alert)
                .aria_label(error.clone())
                .rounded(theme::ui_rem(theme::RADIUS_MD))
                .bg(color(palette.danger_surface))
                .p_3()
                .text_size(theme::ui_rem(theme::TEXT_UI_BASE_SIZE))
                .line_height(relative(1.625))
                .text_color(color(palette.danger))
                .child(error.clone()),
        );
    }

    body
}

pub(in crate::app) fn update_dialog_download_state(
    locale: Locale,
    status: &UpdateStatus,
    palette: &'static theme::ThemePalette,
) -> gpui::Div {
    let UpdateStatus::Downloading {
        progress_percent,
        received_bytes,
        total_bytes,
        ..
    } = status
    else {
        return div();
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(update_progress_bar(locale, *progress_percent, palette))
        .child(update_download_detail(
            locale,
            *received_bytes,
            *total_bytes,
            *progress_percent,
            palette,
        ))
}

pub(in crate::app) fn update_dialog_footer(
    locale: Locale,
    status: &UpdateStatus,
    install_ready: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    frame_dialog_footer(palette, window)
        .children(
            [
                (
                    "update-dialog-cancel",
                    Message::Cancel,
                    ButtonVariant::Ghost,
                ),
                (
                    "update-dialog-later",
                    Message::Later,
                    ButtonVariant::Outline,
                ),
            ]
            .into_iter()
            .map(|(id, label, variant)| {
                frame_text_button(
                    id,
                    locale.text(label),
                    variant,
                    false,
                    !status.is_busy(),
                    palette,
                    window,
                    cx,
                )
                .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if !root.update_ui.status.is_busy() {
                        root.close_update_dialog();
                        root.restore_focus_after_update_dialog_close(window, cx);
                        cx.notify();
                    }
                }))
            }),
        )
        .child(update_dialog_primary_action(
            locale,
            status,
            install_ready,
            palette,
            window,
            cx,
        ))
}

pub(in crate::app) fn update_dialog_primary_action(
    locale: Locale,
    status: &UpdateStatus,
    install_ready: bool,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Stateful<gpui::Div> {
    match status {
        UpdateStatus::Available(_) => action_button(
            "update-dialog-download",
            assets::ICON_DOWNLOAD_02,
            Some(&locale.text(Message::Download)),
            locale.text(Message::Download),
            ButtonVariant::Primary,
            true,
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
            cx.stop_propagation();
            root.download_available_update(cx);
            cx.notify();
        })),
        UpdateStatus::ReadyToInstall(_) => frame_text_button(
            "update-dialog-install",
            locale.text(Message::Install),
            ButtonVariant::Primary,
            false,
            install_ready,
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(|root, _: &ClickEvent, _window, cx| {
            cx.stop_propagation();
            root.install_downloaded_update(cx);
            cx.notify();
        })),
        UpdateStatus::Error(_) => frame_text_button(
            "update-dialog-dismiss",
            locale.text(Message::UpdateDialogDismiss),
            ButtonVariant::Primary,
            false,
            true,
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            root.dismiss_update_status();
            root.restore_focus_after_update_dialog_close(window, cx);
            cx.notify();
        })),
        UpdateStatus::Downloading { .. } | UpdateStatus::Installing => frame_text_button(
            "update-dialog-busy",
            locale.text(Message::UpdateDialogWorking),
            ButtonVariant::Primary,
            false,
            false,
            palette,
            window,
            cx,
        ),
        UpdateStatus::Idle
        | UpdateStatus::Checking
        | UpdateStatus::UpToDate
        | UpdateStatus::Disabled(_) => frame_text_button(
            "update-dialog-close",
            locale.text(Message::UpdateDialogButtonClose),
            ButtonVariant::Primary,
            false,
            true,
            palette,
            window,
            cx,
        )
        .on_click(cx.listener(|root, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            root.close_update_dialog();
            root.restore_focus_after_update_dialog_close(window, cx);
            cx.notify();
        })),
    }
}

pub(in crate::app) fn update_dialog_kicker(
    locale: Locale,
    status: &UpdateStatus,
) -> Option<String> {
    match status {
        UpdateStatus::Available(_) => None,
        UpdateStatus::Downloading { .. } => Some(locale.text(Message::UpdateDialogDownloading)),
        UpdateStatus::ReadyToInstall(_) => Some(locale.text(Message::UpdateDialogReady)),
        UpdateStatus::Installing => Some(locale.text(Message::UpdateDialogInstalling)),
        UpdateStatus::Error(_) => Some(locale.text(Message::UpdateDialogError)),
        UpdateStatus::Checking => Some(locale.text(Message::UpdateDialogChecking)),
        UpdateStatus::UpToDate => Some(locale.text(Message::UpdateDialogNoUpdate)),
        UpdateStatus::Disabled(_) => Some(locale.text(Message::UpdateDialogDisabled)),
        UpdateStatus::Idle => Some(locale.text(Message::Updates)),
    }
}

pub(in crate::app) fn update_dialog_title(locale: Locale, status: &UpdateStatus) -> String {
    match status {
        UpdateStatus::Available(info) => locale.text(Message::UpdateDialogAvailable {
            version: info.version.to_string(),
        }),
        UpdateStatus::Downloading { version, .. } => locale.text(Message::UpdateDialogFetching {
            version: version.clone(),
        }),
        UpdateStatus::ReadyToInstall(package) => locale.text(Message::UpdateDialogInstallReady {
            version: package.version.to_string(),
        }),
        UpdateStatus::Installing => locale.text(Message::UpdateDialogRestart),
        UpdateStatus::Error(_) => locale.text(Message::UpdateDialogFailed),
        UpdateStatus::Checking => locale.text(Message::UpdateDialogChecking),
        UpdateStatus::UpToDate => locale.text(Message::UpdateDialogCurrent),
        UpdateStatus::Disabled(explanation) => locale.text(explanation),
        UpdateStatus::Idle => locale.text(Message::UpdateDialogTitle),
    }
}

pub(in crate::app) fn update_dialog_summary(
    locale: Locale,
    status: &UpdateStatus,
    has_notes: bool,
    install_ready: bool,
) -> Option<String> {
    match status {
        UpdateStatus::Available(_) if has_notes => None,
        UpdateStatus::Available(_) => Some(locale.text(Message::UpdateDialogNoNotes)),
        UpdateStatus::Downloading { .. } => Some(locale.text(Message::UpdateDialogKeepOpen)),
        UpdateStatus::ReadyToInstall(_) if !install_ready => {
            Some(locale.text(Message::InstallWait))
        }
        UpdateStatus::ReadyToInstall(_) => Some(locale.text(Message::UpdateDialogVerified)),
        UpdateStatus::Installing => Some(locale.text(Message::UpdateDialogHelper)),
        UpdateStatus::Error(_) => Some(locale.text(Message::UpdateDialogStopped)),
        UpdateStatus::Checking => Some(locale.text(Message::UpdateDialogCheckingManifest)),
        UpdateStatus::UpToDate => Some(locale.text(Message::UpdateDialogNoNewer)),
        UpdateStatus::Disabled(explanation) => Some(locale.text(explanation)),
        UpdateStatus::Idle => Some(locale.text(Message::UpdateIdle)),
    }
}
