use crate::app::accessibility::FrameFocusKey;
use crate::app::input::FrameTextInputKind;
use crate::app::preferences::appearance::AppSettingsAppearanceValue;
use crate::app::preferences::view::{
    AppSettingsDrawerProps, AppSettingsSelectFocuses, PresetAudioControl, app_settings_drawer,
};
use crate::app::queue::drop_overlay::drag_drop_overlay;
use crate::app::root::FrameRoot;
use crate::app::updates::dialog::{UpdateDialogView, update_dialog};
use crate::app::updates::state::UpdateStatus;
use crate::appearance::{ColorTheme, ScalePreset};
use crate::theme;
use gpui::prelude::*;
use gpui::{Context, Window};

impl FrameRoot {
    fn appearance_select_focuses<T: AppSettingsAppearanceValue>(
        &mut self,
        cx: &Context<Self>,
    ) -> AppSettingsSelectFocuses {
        let active = self.appearance_popover_state(T::POPOVER).is_open();
        AppSettingsSelectFocuses {
            trigger: self.ensure_focus(FrameFocusKey::Control(T::TRIGGER_ID.into()), true, cx),
            panel: self.ensure_focus(FrameFocusKey::Control(T::PANEL_ID.into()), false, cx),
            options: T::options()
                .iter()
                .map(|option| {
                    self.ensure_focus(FrameFocusKey::Control(option.option_id()), active, cx)
                })
                .collect(),
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Keep the existing focus registration and element append order explicit during structural extraction."
    )]
    pub(super) fn render_overlays(
        &mut self,
        mut root: gpui::Stateful<gpui::Div>,
        palette: &'static theme::ThemePalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        if window.has_active_prompt() {
            return root;
        }
        if let Some(recovery) = self.render_recovery_overlay(palette, window, cx) {
            return root.child(recovery);
        }
        if let Some(source_export) = self.render_source_frame_export_overlay(palette, window, cx) {
            return root.child(source_export);
        }

        if let Some(statistics) = self.render_encoding_stats_overlay(palette, window, cx) {
            return root.child(statistics);
        }

        if self.settings_ui.is_present {
            let update_install_ready = self.can_install_downloaded_update();
            let theme_focuses = self.appearance_select_focuses::<ColorTheme>(cx);
            let ui_scale_focuses = self.appearance_select_focuses::<ScalePreset>(cx);
            #[cfg(feature = "localization-preview")]
            let language_focuses =
                self.appearance_select_focuses::<crate::appearance::Language>(cx);
            let value_focus = self.ensure_text_input_focus(FrameTextInputKind::MaxConcurrency, cx);
            let output_directory_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-output-directory".to_string()),
                true,
                cx,
            );
            let preset_audio_disabled = self.update_installation_in_progress();
            let preset_audio_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-preset-source-audio".to_string()),
                !preset_audio_disabled,
                cx,
            );
            let auto_update_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-auto-update-check".to_string()),
                true,
                cx,
            );
            let check_now_enabled = !self.update_ui.status.is_busy();
            let check_now_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-update-check-now".to_string()),
                check_now_enabled,
                cx,
            );
            let download_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-update-download".to_string()),
                matches!(&self.update_ui.status, UpdateStatus::Available(_)),
                cx,
            );
            let skip_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-update-skip".to_string()),
                matches!(&self.update_ui.status, UpdateStatus::Available(_)),
                cx,
            );
            let install_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-update-install".to_string()),
                update_install_ready,
                cx,
            );
            let last_focus = match &self.update_ui.status {
                UpdateStatus::Available(_) => &skip_focus,
                UpdateStatus::ReadyToInstall(_) if update_install_ready => &install_focus,
                UpdateStatus::ReadyToInstall(_)
                | UpdateStatus::UpToDate
                | UpdateStatus::Disabled(_)
                | UpdateStatus::Error(_)
                | UpdateStatus::Idle => &check_now_focus,
                UpdateStatus::Checking
                | UpdateStatus::Downloading { .. }
                | UpdateStatus::Installing => &auto_update_focus,
            };
            let panel_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-panel".to_string()),
                false,
                cx,
            );
            let close_focus = self.ensure_focus(
                FrameFocusKey::Control("app-settings-close".to_string()),
                true,
                cx,
            );
            if self.settings_ui.is_open
                && self.active_appearance_popover().is_none()
                && !panel_focus.contains_focused(window, cx)
            {
                close_focus.focus(window, cx);
            }
            let locale = self.appearance.language.locale();
            let error_text = |error: &Option<crate::i18n::Message>| {
                error.as_ref().map(|message| locale.text(message))
            };
            root = root.child(app_settings_drawer(
                AppSettingsDrawerProps {
                    is_open: self.settings_ui.is_open,
                    current_max_concurrency: self.max_concurrency,
                    draft_max_concurrency: &self.settings_ui.max_concurrency_draft,
                    error: error_text(&self.settings_ui.max_concurrency_error).as_deref(),
                    default_output_directory: self
                        .default_output_directory
                        .as_deref()
                        .and_then(std::path::Path::to_str),
                    output_directory_error: error_text(&self.settings_ui.output_directory_error)
                        .as_deref(),
                    appearance: self.appearance,
                    palette,
                    appearance_error: error_text(&self.settings_ui.appearance_error).as_deref(),
                    theme_popover: self.settings_ui.theme_popover,
                    ui_scale_popover: self.settings_ui.ui_scale_popover,
                    scroll_handle: &self.settings_ui.app_settings_scroll_handle,
                    theme_scroll_handle: &self.settings_ui.theme_scroll_handle,
                    ui_scale_scroll_handle: &self.settings_ui.ui_scale_scroll_handle,
                    theme_focuses: &theme_focuses,
                    ui_scale_focuses: &ui_scale_focuses,
                    #[cfg(feature = "localization-preview")]
                    language_focuses: &language_focuses,
                    #[cfg(feature = "localization-preview")]
                    language_popover: self.settings_ui.language_popover,
                    #[cfg(feature = "localization-preview")]
                    language_scroll_handle: &self.settings_ui.language_scroll_handle,
                    preset_audio: PresetAudioControl {
                        checked: self.new_presets_enable_source_audio,
                        disabled: preset_audio_disabled,
                        error: error_text(&self.settings_ui.preset_audio_error).as_deref(),
                        focus: &preset_audio_focus,
                    },
                    auto_update_check: self.auto_update_check,
                    update_status: &self.update_ui.status,
                    update_install_ready,
                    value_focus: &value_focus,
                    output_directory_focus: &output_directory_focus,
                    auto_update_focus: &auto_update_focus,
                    check_now_focus: &check_now_focus,
                    download_focus: &download_focus,
                    skip_focus: &skip_focus,
                    install_focus: &install_focus,
                    panel_focus: &panel_focus,
                    close_focus: &close_focus,
                    last_focus,
                },
                window,
                cx,
            ));
        }

        if self.drag_drop_ui.is_present {
            root = root.child(drag_drop_overlay(
                self.appearance.language.locale(),
                self.drag_drop_ui.is_open,
                palette,
                window,
                cx,
            ));
        }

        if self.update_ui.dialog_present {
            let update_install_ready = self.can_install_downloaded_update();
            let panel_focus = self.ensure_focus(
                FrameFocusKey::Control("update-dialog-panel".to_string()),
                false,
                cx,
            );
            let close_focus = self.ensure_focus(
                FrameFocusKey::Control("update-dialog-close".to_string()),
                !self.update_ui.status.is_busy(),
                cx,
            );
            if self.update_ui.dialog_open && !panel_focus.contains_focused(window, cx) {
                close_focus.focus(window, cx);
            }
            root = root.child(update_dialog(
                self.update_ui.dialog_open,
                UpdateDialogView {
                    locale: self.appearance.language.locale(),
                    status: &self.update_ui.status,
                    info: self.update_ui.dialog_info.as_deref(),
                    install_ready: update_install_ready,
                    release_notes_scroll_handle: &self.update_ui.release_notes_scroll_handle,
                    panel_focus: &panel_focus,
                    close_focus: &close_focus,
                    palette,
                },
                window,
                cx,
            ));
        }

        root
    }
}
