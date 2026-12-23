#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::app) enum AppearancePopover {
    Theme,
    UiScale,
    #[cfg(feature = "localization-preview")]
    Language,
}

impl AppearancePopover {
    pub(in crate::app) const ALL: &'static [Self] = &[
        Self::Theme,
        Self::UiScale,
        #[cfg(feature = "localization-preview")]
        Self::Language,
    ];
}
