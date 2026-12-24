use crate::app::components::popover_state::PopoverState;
use crate::app::components::{
    FrameSelectItem, FrameSelectProps, frame_field, frame_select_control,
};
use crate::app::inspector::{settings_field_label, settings_hint_text, settings_section};
use crate::app::motion::{motion_is_hidden, surface_motion};
use crate::app::preferences::state::AppearancePopover;
use crate::app::preferences::view::{AppSettingsDrawerProps, AppSettingsSelectFocuses};
use crate::app::primitives::{ButtonVariant, color};
use crate::app::root::FrameRoot;
use crate::appearance::{ColorTheme, Locale, ScalePreset};
#[cfg(feature = "localization-preview")]
use crate::i18n::Language;
use crate::i18n::Message;
use crate::theme;
use gpui::prelude::{ParentElement, Styled};
use gpui::{
    Context, InteractiveElement, ScrollHandle, StatefulInteractiveElement, Window, div, px,
};
use std::borrow::Cow;

pub(in crate::app) fn app_settings_appearance_section(
    props: &AppSettingsDrawerProps<'_>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let appearance = props.appearance;
    let palette = props.palette;
    let locale = appearance.language.locale();
    let mut section = settings_section(&locale.text(Message::Appearance), palette)
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap_2()
                .child(app_settings_appearance_select(
                    AppSettingsAppearanceSelectProps {
                        selected: appearance.color_theme,
                        popover_state: props.theme_popover,
                        scroll_handle: props.theme_scroll_handle,
                        focuses: props.theme_focuses,
                        locale,
                        palette,
                    },
                    window,
                    cx,
                ))
                .child(app_settings_appearance_select(
                    AppSettingsAppearanceSelectProps {
                        selected: appearance.ui_scale,
                        popover_state: props.ui_scale_popover,
                        scroll_handle: props.ui_scale_scroll_handle,
                        focuses: props.ui_scale_focuses,
                        locale,
                        palette,
                    },
                    window,
                    cx,
                )),
        )
        .child(settings_hint_text(
            &locale.text(Message::AppearanceHint),
            palette,
        ));

    #[cfg(feature = "localization-preview")]
    {
        section = section.child(app_settings_appearance_select(
            AppSettingsAppearanceSelectProps {
                selected: appearance.language,
                popover_state: props.language_popover,
                scroll_handle: props.language_scroll_handle,
                focuses: props.language_focuses,
                locale,
                palette,
            },
            window,
            cx,
        ));
    }

    if let Some(error) = props.appearance_error {
        section = section.child(
            div()
                .id("app-settings-appearance-error")
                .role(gpui::Role::Alert)
                .aria_label(error.to_string())
                .text_color(color(palette.danger))
                .child(error.to_string()),
        );
    }

    section
}

pub(in crate::app) trait AppSettingsAppearanceValue: Copy + Eq + 'static {
    fn label(locale: Locale) -> Cow<'static, str>;
    const TRIGGER_ID: &'static str;
    const LIST_ID: &'static str;
    const PANEL_ID: &'static str;
    const SCROLLBAR_ID: &'static str;
    const MOTION_ID: &'static str;
    const POPOVER: AppearancePopover;

    fn options() -> &'static [Self];
    fn display(self, _: Locale) -> Cow<'static, str>;
    fn option_id(self) -> String;
    fn apply(self, root: &mut FrameRoot, window: &mut Window);
}

impl AppSettingsAppearanceValue for ColorTheme {
    fn label(locale: Locale) -> Cow<'static, str> {
        locale.text(Message::Theme).into()
    }
    const TRIGGER_ID: &'static str = "app-settings-theme";
    const LIST_ID: &'static str = "app-settings-theme-options-list";
    const PANEL_ID: &'static str = "app-settings-theme-options";
    const SCROLLBAR_ID: &'static str = "app-settings-theme-scrollbar";
    const MOTION_ID: &'static str = "app-settings-theme-motion";
    const POPOVER: AppearancePopover = AppearancePopover::Theme;

    fn options() -> &'static [Self] {
        &Self::ALL
    }

    fn display(self, locale: Locale) -> Cow<'static, str> {
        locale
            .text(match self {
                Self::Dark => Message::Dark,
                Self::Light => Message::Light,
            })
            .into()
    }

    fn option_id(self) -> String {
        format!("app-settings-theme-option-{}", self.persisted())
    }

    fn apply(self, root: &mut FrameRoot, _window: &mut Window) {
        root.set_color_theme(self);
    }
}

impl AppSettingsAppearanceValue for ScalePreset {
    fn label(locale: Locale) -> Cow<'static, str> {
        locale.text(Message::UiScale).into()
    }
    const TRIGGER_ID: &'static str = "app-settings-ui-scale";
    const LIST_ID: &'static str = "app-settings-ui-scale-options-list";
    const PANEL_ID: &'static str = "app-settings-ui-scale-options";
    const SCROLLBAR_ID: &'static str = "app-settings-ui-scale-scrollbar";
    const MOTION_ID: &'static str = "app-settings-ui-scale-motion";
    const POPOVER: AppearancePopover = AppearancePopover::UiScale;

    fn options() -> &'static [Self] {
        &Self::ALL
    }

    fn display(self, _: Locale) -> Cow<'static, str> {
        self.display().into()
    }

    fn option_id(self) -> String {
        format!("app-settings-ui-scale-option-{}", self.percent())
    }

    fn apply(self, root: &mut FrameRoot, window: &mut Window) {
        apply_app_settings_ui_scale(root, self, window);
    }
}

#[cfg(feature = "localization-preview")]
impl AppSettingsAppearanceValue for Language {
    const TRIGGER_ID: &'static str = "app-settings-language";
    const LIST_ID: &'static str = "app-settings-language-options-list";
    const PANEL_ID: &'static str = "app-settings-language-options";
    const SCROLLBAR_ID: &'static str = "app-settings-language-scrollbar";
    const MOTION_ID: &'static str = "app-settings-language-motion";
    const POPOVER: AppearancePopover = AppearancePopover::Language;

    fn options() -> &'static [Self] {
        &[
            Self::System,
            Self::Fixed(Locale::English),
            Self::Fixed(Locale::Russian),
        ]
    }

    fn label(locale: Locale) -> Cow<'static, str> {
        locale.text(Message::Language).into()
    }

    fn display(self, locale: Locale) -> Cow<'static, str> {
        match self {
            Self::System => locale.text(Message::SystemLanguage).into(),
            Self::Fixed(Locale::English) => "English".into(),
            Self::Fixed(Locale::Russian) => "Русский".into(),
        }
    }

    fn option_id(self) -> String {
        format!("app-settings-language-option-{}", self.code())
    }

    fn apply(self, root: &mut FrameRoot, _window: &mut Window) {
        root.set_language(self);
    }
}

#[derive(Clone, Copy)]
pub(in crate::app) struct AppSettingsAppearanceSelectProps<'a, T> {
    pub(in crate::app) selected: T,
    pub(in crate::app) popover_state: PopoverState,
    pub(in crate::app) scroll_handle: &'a ScrollHandle,
    pub(in crate::app) focuses: &'a AppSettingsSelectFocuses,
    pub(in crate::app) locale: Locale,
    pub(in crate::app) palette: &'static theme::ThemePalette,
}

pub(in crate::app) fn app_settings_appearance_select<T: AppSettingsAppearanceValue>(
    props: AppSettingsAppearanceSelectProps<'_, T>,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let AppSettingsAppearanceSelectProps {
        selected,
        popover_state,
        scroll_handle,
        focuses,
        locale,
        palette,
    } = props;
    let label = T::label(locale);
    let items = T::options()
        .iter()
        .enumerate()
        .map(|(index, option)| FrameSelectItem {
            id: option.option_id(),
            label: option.display(locale).into_owned(),
            selected: *option == selected,
            enabled: true,
            focus: focuses.options.get(index).cloned(),
        })
        .collect();
    let progress =
        app_settings_appearance_popover_progress::<T>(popover_state.is_open(), window, cx);
    frame_field()
        .child(settings_field_label(&label, palette))
        .child(frame_select_control(
            FrameSelectProps {
                id: T::TRIGGER_ID,
                panel_id: T::PANEL_ID,
                list_id: T::LIST_ID,
                scrollbar_id: T::SCROLLBAR_ID,
                label: &label,
                display: &selected.display(locale),
                items,
                enabled: true,
                open: popover_state.is_open(),
                rendered: popover_state.is_rendered(),
                progress,
                trigger_variant: if palette.is_light() {
                    ButtonVariant::Accent
                } else {
                    ButtonVariant::Outline
                },
                trigger_focus: Some(&focuses.trigger),
                panel_focus: Some(&focuses.panel),
                scroll: scroll_handle,
                palette,
            },
            |root, open, _, _| {
                if open {
                    root.open_app_settings_appearance_popover(T::POPOVER);
                } else {
                    root.close_app_settings_appearance_popover(T::POPOVER);
                }
            },
            |root, index, window, _| T::options()[index].apply(root, window),
            window,
            cx,
        ))
}

pub(in crate::app) fn app_settings_appearance_popover_progress<T: AppSettingsAppearanceValue>(
    is_open: bool,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> f32 {
    let progress = surface_motion(T::MOTION_ID, is_open, window, cx);
    if !is_open && motion_is_hidden(progress) {
        cx.defer_in(window, move |root, _window, cx| {
            if root.finish_app_settings_appearance_popover_close(T::POPOVER) {
                cx.notify();
            }
        });
    }
    progress
}

pub(in crate::app) fn apply_app_settings_ui_scale(
    root: &mut FrameRoot,
    scale: ScalePreset,
    window: &mut Window,
) {
    if root.set_ui_scale(scale) {
        window.set_rem_size(px(crate::appearance::BASE_REM_PX * scale.factor()));
    }
}
