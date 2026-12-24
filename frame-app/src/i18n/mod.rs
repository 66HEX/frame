//! Typed UI messages. Only the view chooses the language, never the conversion layer.

use fluent_bundle::{FluentArgs, FluentResource, concurrent::FluentBundle};
use std::sync::LazyLock;

type Bundle = FluentBundle<FluentResource>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(test, derive(strum::EnumIter))]
pub enum Locale {
    #[default]
    English,
    Russian,
}

#[derive(Clone, Debug)]
#[cfg_attr(test, derive(strum::EnumIter))]
pub enum Message {
    Inspector,
    InspectorSource,
    InspectorOutput,
    InspectorPresets,
    InspectorGeneral,
    InspectorVideo,
    InspectorVideoFilters,
    InspectorImages,
    InspectorAudio,
    InspectorAudioFilters,
    InspectorSubtitles,
    InspectorMetadata,
    SourceAnalyzing,
    SourceFailed,
    SourceUnavailable,
    OutputName,
    OutputContainer,
    OutputFolderHint,
    OutputDimensions,
    OutputVideoMode,
    OutputAudioMode,
    OutputStreamCopy,
    OutputReencode,
    OutputKeyframes,
    OutputJxlUnavailable,
    OutputLocked,
    OutputVideoContainerUnavailable,
    OutputAudioContainerUnavailable,
    OutputSelectOneAudio,
    OutputMp4Rate,
    OutputIncompatibleContainer,
    OutputAudioCodecCopy,
    OutputMp4RateLong,
    OutputMkvCopy,

    QueueAdd,
    ImportTitle,
    ImportFolder,
    ImportMedia,
    ImportVideos,
    ImportAudio,
    ImportImages,
    ResultNotFile,
    ResultNotFound,
    ResultUnavailable,
    ResultNotFileHint,
    ResultNotFoundHint,
    ResultRetry,
    ResultAccessHint {
        path: String,
        error: String,
    },
    ResultCheck,

    WelcomeTitle,
    WelcomeSubtitle,
    WelcomeFile,
    WelcomeFolder,
    WelcomeDrop,
    QueueSelectionHint,
    QueueDrop,
    QueueSelectAll,
    QueueName,
    QueueSize,
    QueueTarget,
    QueueState,
    QueueActions,
    QueueLabel,
    QueueNavigation,
    QueueEmpty,
    QueueStats,
    QueuePause,
    QueueResume,
    QueueAgain,
    QueueCancel,
    QueueRemove,
    QueueResultOpen,
    QueueResultReveal,
    QueueSelectFile {
        name: String,
    },
    QueueReady,
    QueueQueued,
    QueueError,
    QueueIdle,

    #[cfg(any(test, feature = "localization-preview"))]
    Language,
    #[cfg(any(test, feature = "localization-preview"))]
    SystemLanguage,
    Settings,
    CloseSettings,
    Appearance,
    Theme,
    Dark,
    Light,
    UiScale,
    AppearanceHint,
    Conversions,
    OutputFolder,
    NoFolder,
    ChooseFolder,
    ChooseFolderTitle,
    ChangeFolder,
    ParallelConversions,
    ConcurrencyLabel,
    ConcurrencyHint,
    InvalidLimit,
    ConcurrencyFailure {
        detail: String,
    },
    SaveFailure {
        detail: String,
    },
    Apply,
    Presets,
    SourceAudio,
    SourceAudioHint,
    Updates,
    AutoCheck,
    AutoCheckHint,
    CheckNow,
    UpdateIdle,
    UpdateChecking,
    UpToDate,
    UpdateAvailable {
        version: String,
    },
    Downloading {
        version: String,
    },
    DownloadingPercent {
        version: String,
        percent: u8,
    },
    InstallWait,
    InstallReady {
        version: String,
    },
    Installing,
    UpdateFailure {
        detail: String,
    },
    UpdatesDisabled {
        detail: String,
    },
    UpdatesQa,
    UpdatesFlatpak,
    UpdatesAppImage,
    ProgressUnknown,
    ProgressLabel,
    ReceivedPercent {
        received: String,
        total: String,
        percent: u8,
    },
    ReceivedTotal {
        received: String,
        total: String,
    },
    Received {
        received: String,
    },
    Download,
    Skip,
    Install,
    RecoveryLoading,
    RecoveryChecking,
    RecoveryTitle,
    RecoveryDescription {
        count: usize,
    },
    RecoveryUnavailable,
    Cancel,
    RecoveryRestore,
    RecoveryDiscard,
    Later,
    Continue,
    RecoveryClose,
}

impl Message {
    #[expect(
        clippy::too_many_lines,
        reason = "An exhaustive mapping keeps every typed message paired with its Fluent key."
    )]
    const fn id(&self) -> &'static str {
        match self {
            Self::Inspector => "inspector",
            Self::InspectorSource => "inspector-source",
            Self::InspectorOutput => "inspector-output",
            Self::InspectorPresets => "inspector-presets",
            Self::InspectorGeneral => "inspector-general",
            Self::InspectorVideo => "inspector-video",
            Self::InspectorVideoFilters => "inspector-video-filters",
            Self::InspectorImages => "inspector-images",
            Self::InspectorAudio => "inspector-audio",
            Self::InspectorAudioFilters => "inspector-audio-filters",
            Self::InspectorSubtitles => "inspector-subtitles",
            Self::InspectorMetadata => "inspector-metadata",
            Self::SourceAnalyzing => "source-analyzing",
            Self::SourceFailed => "source-failed",
            Self::SourceUnavailable => "source-unavailable",
            Self::OutputName => "output-name",
            Self::OutputContainer => "output-container",
            Self::OutputFolderHint => "output-folder-hint",
            Self::OutputDimensions => "output-dimensions",
            Self::OutputVideoMode => "output-video-mode",
            Self::OutputAudioMode => "output-audio-mode",
            Self::OutputStreamCopy => "output-stream-copy",
            Self::OutputReencode => "output-reencode",
            Self::OutputKeyframes => "output-keyframes",
            Self::OutputJxlUnavailable => "output-jxl-unavailable",
            Self::OutputLocked => "output-locked",
            Self::OutputVideoContainerUnavailable => "output-video-container-unavailable",
            Self::OutputAudioContainerUnavailable => "output-audio-container-unavailable",
            Self::OutputSelectOneAudio => "output-select-one-audio",
            Self::OutputMp4Rate => "output-mp4-rate",
            Self::OutputIncompatibleContainer => "output-incompatible-container",
            Self::OutputAudioCodecCopy => "output-audio-codec-copy",
            Self::OutputMp4RateLong => "output-mp4-rate-long",
            Self::OutputMkvCopy => "output-mkv-copy",
            Self::QueueAdd => "queue-add",
            Self::ImportTitle => "import-title",
            Self::ImportFolder => "import-folder",
            Self::ImportMedia => "import-media",
            Self::ImportVideos => "import-videos",
            Self::ImportAudio => "import-audio",
            Self::ImportImages => "import-images",
            Self::ResultNotFile => "result-not-file",
            Self::ResultNotFound => "result-not-found",
            Self::ResultUnavailable => "result-unavailable",
            Self::ResultNotFileHint => "result-not-file-hint",
            Self::ResultNotFoundHint => "result-not-found-hint",
            Self::ResultRetry => "result-retry",
            Self::ResultAccessHint { .. } => "result-access-hint",
            Self::ResultCheck => "result-check",
            Self::WelcomeTitle => "welcome-title",
            Self::WelcomeSubtitle => "welcome-subtitle",
            Self::WelcomeFile => "welcome-file",
            Self::WelcomeFolder => "welcome-folder",
            Self::WelcomeDrop => "welcome-drop",
            Self::QueueSelectionHint => "queue-selection-hint",
            Self::QueueDrop => "queue-drop",
            Self::QueueSelectAll => "queue-select-all",
            Self::QueueName => "queue-name",
            Self::QueueSize => "queue-size",
            Self::QueueTarget => "queue-target",
            Self::QueueState => "queue-state",
            Self::QueueActions => "queue-actions",
            Self::QueueLabel => "queue-label",
            Self::QueueNavigation => "queue-navigation",
            Self::QueueEmpty => "queue-empty",
            Self::QueueStats => "queue-stats",
            Self::QueuePause => "queue-pause",
            Self::QueueResume => "queue-resume",
            Self::QueueAgain => "queue-again",
            Self::QueueCancel => "queue-cancel",
            Self::QueueRemove => "queue-remove",
            Self::QueueResultOpen => "queue-result-open",
            Self::QueueResultReveal => "queue-result-reveal",
            Self::QueueSelectFile { .. } => "queue-select-file",
            Self::QueueReady => "queue-ready",
            Self::QueueQueued => "queue-queued",
            Self::QueueError => "queue-error",
            Self::QueueIdle => "queue-idle",

            #[cfg(any(test, feature = "localization-preview"))]
            Self::Language => "appearance-language",
            #[cfg(any(test, feature = "localization-preview"))]
            Self::SystemLanguage => "appearance-language-system",
            Self::Settings => "settings-title",
            Self::CloseSettings => "settings-close",
            Self::Appearance => "appearance-title",
            Self::Theme => "appearance-theme",
            Self::Dark => "appearance-dark",
            Self::Light => "appearance-light",
            Self::UiScale => "appearance-scale",
            Self::AppearanceHint => "appearance-hint",
            Self::Conversions => "conversions-title",
            Self::OutputFolder => "conversions-folder",
            Self::NoFolder => "conversions-no-folder",
            Self::ChooseFolder => "conversions-choose-folder",
            Self::ChooseFolderTitle => "conversions-folder-title",
            Self::ChangeFolder => "conversions-change-folder",
            Self::ParallelConversions => "conversions-parallel",
            Self::ConcurrencyLabel => "conversions-limit",
            Self::ConcurrencyHint => "conversions-hint",
            Self::InvalidLimit => "conversions-invalid-limit",
            Self::ConcurrencyFailure { .. } => "conversions-error",
            Self::SaveFailure { .. } => "settings-save-error",
            Self::Apply => "settings-apply",
            Self::Presets => "presets-title",
            Self::SourceAudio => "presets-source-audio",
            Self::SourceAudioHint => "presets-source-audio-hint",
            Self::Updates => "updates-title",
            Self::AutoCheck => "updates-auto",
            Self::AutoCheckHint => "updates-auto-hint",
            Self::CheckNow => "updates-check",
            Self::UpdateIdle => "updates-idle",
            Self::UpdateChecking => "updates-checking",
            Self::UpToDate => "updates-current",
            Self::UpdateAvailable { .. } => "updates-available",
            Self::Downloading { .. } => "updates-downloading",
            Self::DownloadingPercent { .. } => "updates-downloading-percent",
            Self::InstallWait => "updates-wait",
            Self::InstallReady { .. } => "updates-ready",
            Self::Installing => "updates-installing",
            Self::UpdateFailure { .. } => "updates-error",
            Self::UpdatesDisabled { .. } => "updates-disabled",
            Self::UpdatesQa => "updates-qa",
            Self::UpdatesFlatpak => "updates-flatpak",
            Self::UpdatesAppImage => "updates-appimage",
            Self::ProgressUnknown => "updates-progress-unknown",
            Self::ProgressLabel => "updates-progress",
            Self::ReceivedPercent { .. } => "updates-received-percent",
            Self::ReceivedTotal { .. } => "updates-received-total",
            Self::Received { .. } => "updates-received",
            Self::Download => "updates-download",
            Self::Skip => "updates-skip",
            Self::Install => "updates-install",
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

    fn arguments(&self) -> FluentArgs<'_> {
        let mut args = FluentArgs::new();
        match self {
            Self::ResultAccessHint { path, error } => {
                args.set("path", path.as_str());
                args.set("error", error.as_str());
            }
            Self::QueueSelectFile { name } => args.set("name", name.as_str()),
            Self::RecoveryDescription { count } => args.set("count", *count),
            Self::SaveFailure { detail }
            | Self::ConcurrencyFailure { detail }
            | Self::UpdatesDisabled { detail }
            | Self::UpdateFailure { detail } => args.set("detail", detail.as_str()),
            Self::UpdateAvailable { version }
            | Self::Downloading { version }
            | Self::InstallReady { version } => args.set("version", version.as_str()),
            Self::DownloadingPercent { version, percent } => {
                args.set("version", version.as_str());
                args.set("percent", *percent);
            }
            Self::Received { received } => args.set("received", received.as_str()),
            Self::ReceivedTotal { received, total }
            | Self::ReceivedPercent {
                received, total, ..
            } => {
                args.set("received", received.as_str());
                args.set("total", total.as_str());
                if let Self::ReceivedPercent { percent, .. } = self {
                    args.set("percent", *percent);
                }
            }
            _ => {}
        }
        args
    }

    fn format(&self, bundle: &Bundle) -> Option<String> {
        let message = bundle.get_message(self.id())?;
        let args = self.arguments();
        let mut errors = Vec::new();
        let text = bundle.format_pattern(message.value()?, Some(&args), &mut errors);
        errors.is_empty().then(|| text.into_owned())
    }
}

/// The saved preference is independent of the language resolved on this machine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Language {
    System,
    Fixed(Locale),
}

impl Default for Language {
    fn default() -> Self {
        Self::Fixed(Locale::English)
    }
}

impl Language {
    pub(crate) fn from_persisted(value: Option<&str>) -> Self {
        match value {
            Some("system") => Self::System,
            _ => Self::Fixed(Locale::from_persisted(value)),
        }
    }

    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Fixed(locale) => locale.code(),
        }
    }

    pub(crate) fn locale(self) -> Locale {
        self.resolve(|| {
            #[cfg(feature = "localization-preview")]
            {
                static SYSTEM: LazyLock<Locale> =
                    LazyLock::new(|| Locale::preferred(sys_locale::get_locales()));
                *SYSTEM
            }
            #[cfg(not(feature = "localization-preview"))]
            Locale::English
        })
    }

    fn resolve(self, system: impl FnOnce() -> Locale) -> Locale {
        match self {
            Self::System => system(),
            Self::Fixed(locale) => locale,
        }
    }
}

impl Locale {
    #[cfg(any(test, feature = "localization-preview"))]
    fn preferred(tags: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        tags.into_iter()
            .find_map(|tag| {
                let primary = tag.as_ref().split(['-', '_', '.', '@']).next()?;
                if primary.eq_ignore_ascii_case("ru") {
                    Some(Self::Russian)
                } else if primary.eq_ignore_ascii_case("en") {
                    Some(Self::English)
                } else {
                    None
                }
            })
            .unwrap_or_default()
    }

    fn from_persisted(value: Option<&str>) -> Self {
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

    const fn source(self) -> &'static str {
        match self {
            Self::English => include_str!("en.ftl"),
            Self::Russian => include_str!("ru.ftl"),
        }
    }

    fn bundle(self) -> Option<&'static Bundle> {
        static EN: LazyLock<Option<Bundle>> =
            LazyLock::new(|| Locale::English.load(Locale::English.source()));
        static RU: LazyLock<Option<Bundle>> =
            LazyLock::new(|| Locale::Russian.load(Locale::Russian.source()));
        match self {
            Self::English => EN.as_ref(),
            Self::Russian => RU.as_ref(),
        }
    }

    fn load(self, source: &str) -> Option<Bundle> {
        let mut bundle = Bundle::new_concurrent(vec![self.code().parse().ok()?]);
        // Preserve literal text in the LTR catalogs, including diagnostic details.
        bundle.set_use_isolating(false);
        bundle
            .add_resource(FluentResource::try_new(source.to_owned()).ok()?)
            .ok()?;
        Some(bundle)
    }

    pub(crate) fn text(self, message: impl std::borrow::Borrow<Message>) -> String {
        // Keep the saved preference across builds, but hide incomplete translations.
        let preview = cfg!(feature = "localization-preview") && self != Self::English;
        let translation = if preview { self.bundle() } else { None };
        Self::resolve(translation, message.borrow())
    }

    fn resolve(translation: Option<&Bundle>, message: &Message) -> String {
        translation
            .and_then(|bundle| message.format(bundle))
            .or_else(|| message.format(Self::English.bundle()?))
            .unwrap_or_else(|| message.id().to_owned())
    }
}

#[cfg(test)]
mod tests;
