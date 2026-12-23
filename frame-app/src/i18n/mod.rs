//! Typed UI messages. Only the view chooses the language, never the conversion layer.

use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use std::sync::LazyLock;

type Bundle = FluentBundle<FluentResource>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Locale {
    #[default]
    English,
    Russian,
}

#[derive(Clone, Copy)]
pub(crate) enum Message {
    RecoveryLoading,
    RecoveryChecking,
    RecoveryTitle,
    RecoveryDescription { count: usize },
    RecoveryUnavailable,
    Cancel,
    RecoveryRestore,
    RecoveryDiscard,
    Later,
    Continue,
    RecoveryClose,
}

impl Message {
    const fn id(self) -> &'static str {
        match self {
            Self::RecoveryLoading => "recovery-loading",
            Self::RecoveryChecking => "recovery-checking",
            Self::RecoveryTitle => "recovery-title",
            Self::RecoveryDescription { .. } => "recovery-description",
            Self::RecoveryUnavailable => "recovery-unavailable",
            Self::Cancel => "recovery-cancel",
            Self::RecoveryRestore => "recovery-restore",
            Self::RecoveryDiscard => "recovery-discard",
            Self::Later => "recovery-later",
            Self::Continue => "recovery-continue",
            Self::RecoveryClose => "recovery-close",
        }
    }

    fn format(self, bundle: &Bundle) -> Option<String> {
        let message = bundle.get_message(self.id())?;
        let mut args = FluentArgs::new();
        if let Self::RecoveryDescription { count } = self {
            args.set("count", count);
        }
        let mut errors = Vec::new();
        let text = bundle.format_pattern(message.value()?, Some(&args), &mut errors);
        errors.is_empty().then(|| text.into_owned())
    }
}

impl Locale {
    pub(crate) fn from_persisted(value: Option<&str>) -> Self {
        match value {
            Some("ru") => Self::Russian,
            _ => Self::English,
        }
    }

    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Russian => "ru",
        }
    }

    fn bundle(self) -> Option<&'static Bundle> {
        static EN: LazyLock<Option<Bundle>> =
            LazyLock::new(|| Locale::English.load(include_str!("en.ftl")));
        static RU: LazyLock<Option<Bundle>> =
            LazyLock::new(|| Locale::Russian.load(include_str!("ru.ftl")));
        match self {
            Self::English => EN.as_ref(),
            Self::Russian => RU.as_ref(),
        }
    }

    fn load(self, source: &str) -> Option<Bundle> {
        let mut bundle = Bundle::new_concurrent(vec![self.code().parse().ok()?]);
        // These LTR messages interpolate only numbers. Preserve exact English UI text.
        bundle.set_use_isolating(false);
        bundle
            .add_resource(FluentResource::try_new(source.to_owned()).ok()?)
            .ok()?;
        Some(bundle)
    }

    pub(crate) fn text(self, message: Message) -> String {
        // Keep the saved preference across builds, but hide incomplete translations.
        let preview = cfg!(feature = "localization-preview") && self != Self::English;
        let translation = if preview { self.bundle() } else { None };
        Self::resolve(translation, message)
    }

    fn resolve(translation: Option<&Bundle>, message: Message) -> String {
        translation
            .and_then(|bundle| message.format(bundle))
            .or_else(|| message.format(Self::English.bundle()?))
            .unwrap_or_else(|| message.id().to_owned())
    }
}

#[cfg(test)]
mod tests;
