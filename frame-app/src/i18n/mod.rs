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
    SubtitleType,
    SubtitleSelectable,
    SubtitleBurnIn,
    SubtitleExternalFiles,
    SubtitleAddFile,
    SubtitleAddFiles,
    SubtitleBurnFile,
    SubtitleBurnCopyDisabled,
    SubtitleBurnUnavailable,
    SubtitleBurnReencode,
    SubtitleClearFile,
    SubtitleDefaultFont,
    SubtitleEmbedded,
    SubtitleExternalFile,
    SubtitleFont,
    SubtitleForced,
    SubtitlePreserveHint,
    SubtitleNoExternalFiles,
    SubtitleNoSubtitles,
    SubtitleOutlineColor,
    SubtitlePosition,
    SubtitleSize,
    SubtitleStyleHint,
    SubtitleStyle,
    SubtitleFontHue,
    SubtitleFontSv,
    SubtitleFontSize,
    SubtitleFontA11y,
    SubtitleOutlineHue,
    SubtitleOutlineSv,
    SubtitleTextColor,
    SubtitleDvbEncoder,
    SubtitleFormatCannotEmbed,
    SubtitleUseBurn,
    SubtitleDvbTrack,
    SubtitleBottom,
    SubtitleMiddle,
    SubtitleTop,
    SubtitleLanguageA11y,
    SubtitleTitleA11y,
    SubtitleFontHex,
    SubtitleOutlineHex,
    SubtitleChooseFile,
    SubtitleChooseExternal,
    SubtitleFiles,
    SubtitleSpeedWarning {
        speed: String,
    },
    SubtitleSpeedHint {
        speed: String,
    },
    SubtitleRemoveExternal {
        index: String,
    },
    SubtitleSvValue {
        saturation: String,
        brightness: String,
    },
    SubtitleIncompatible {
        codec: String,
        container: String,
    },

    TrackExclude,
    TrackInclude,
    AudioFilterLevels,
    AudioFilterTone,
    AudioFilterCleanup,
    AudioFilterStereoHint,
    AudioFilterVolume,
    AudioFilterLimiter,
    AudioFilterBass,
    AudioFilterTreble,
    AudioFilterHighPass,
    AudioFilterLowPass,
    AudioFilterNoiseReduction,
    AudioFilterNoiseReductionA11y,
    AudioFilterDeclick,
    AudioFilterDeesser,
    AudioFilterTrimSilence,
    AudioFilterStereoWidth,
    AudioFilterStereoWidthA11y,
    AudioFilterNormalize,
    AudioFilterLoudnormUnavailable,
    AudioFilterLoudnessTarget,
    AudioFilterWeb14,
    AudioFilterStandard16,
    AudioFilterCompressor,
    AudioFilterCompressorUnavailable,
    AudioFilterCompressorControl,
    AudioFilterGentle,
    AudioFilterBalanced,
    AudioFilterStrong,
    AudioFilterLeveler,
    AudioFilterLevelerUnavailable,
    AudioFilterLevelerStrength,
    AudioFilterResetAll,

    AudioCodec,
    AudioCodecLabel,
    AudioChannels,
    AudioStreamCopyHint,
    AudioMp2Hint,
    AudioSourceTracks,
    AudioNoTracks,
    AudioBest,
    AudioQualityLevel,
    AudioVariableBitrate,
    AudioVariableChoice,
    AudioBitrate,
    AudioBitrateIgnored,
    AudioBitrateA11y,
    AudioQualityA11y,
    AudioNo,
    AudioYes,
    AudioOriginalChannels,
    AudioStereo,
    AudioMono,
    AudioOriginalRate,
    AudioAutomatic,
    AudioCustom,
    AudioSampleRate,
    AudioCustomRate,
    AudioCustomRateA11y,
    AudioTrackLanguage,
    AudioTrackTitle,
    AudioOptionalLabel,
    AudioLanguageExample,
    AudioLanguageA11y,
    AudioTitleA11y,
    AudioTrackPreserveHint,
    AudioDefaultTrack,
    AudioEditTrack,
    AudioAlacLossless,
    AudioFlacLossless,
    AudioBlurayLossless,
    AudioAacStereo,
    AudioOpusUnknown,
    AudioOpusMax,
    AudioOpusLayout,
    AudioTitleControl,
    AudioLanguageControl,
    AudioOneDefault,
    AudioSourceTrack,
    AudioTrackIndex {
        index: String,
    },
    AudioSourceRate {
        rate: String,
    },
    AudioRateUnsupported {
        rate: String,
    },
    AudioTrackReason {
        index: String,
        reason: String,
    },
    AudioTrackMetadataReason {
        index: String,
        reason: String,
    },
    AudioContainerOneTrack {
        container: String,
    },
    AudioOpusBitrate {
        maximum: String,
    },
    AudioContainerDefault {
        container: String,
    },
    AudioLanguageCode {
        container: String,
    },
    AudioMovLanguage {
        value: String,
    },
    AudioRateIncompatible {
        codec: String,
        container: String,
        rate: String,
    },
    AudioHeaderLimit {
        codec: String,
        rate: String,
        container: String,
        count: String,
    },
    AudioMp2Rate {
        rate: String,
    },
    AudioVorbisRate {
        count: String,
        rate: String,
        bitrate: String,
    },
    AudioRateValue {
        rate: String,
    },
    AudioChannelsCount {
        count: u32,
    },

    FilterColor,
    FilterDetail,
    FilterRestoration,
    FilterStyle,
    FilterLensWatermark,
    FilterMotion,
    FilterTiming,
    FilterSpeedSubtitleWarning,
    FilterSpeedCopiedAudio,
    FilterSpeedAtempoMissing,
    FilterSpeedAudioTempo,
    FilterBrightness,
    FilterContrast,
    FilterSaturation,
    FilterGamma,
    FilterHue,
    FilterTemperature,
    FilterSharpen,
    FilterGaussianBlur,
    FilterGaussianBlurA11y,
    FilterDeband,
    FilterDeblock,
    FilterVignette,
    FilterSpeed,
    FilterFadeIn,
    FilterFadeOut,
    FilterLensK1,
    FilterLensK2,
    FilterUnavailable,
    FilterStabilize,
    FilterReset,
    FilterLutEnable,
    FilterLutUnavailable,
    FilterLutChoose,
    FilterLutSelect,
    FilterLutClear,
    FilterLutNearest,
    FilterLutTrilinear,
    FilterLutTetrahedral,
    FilterLutPyramid,
    FilterLutPrism,
    FilterInterpolation,
    FilterLutInterpolation,
    FilterStandard,
    FilterAdaptive,
    FilterMode,
    FilterSharpenMode,
    FilterDenoise,
    FilterDenoiseUnavailable,
    FilterDenoiseMode,
    FilterStrength,
    FilterDenoiseControl,
    FilterTemporal,
    FilterHighQuality,
    FilterLow,
    FilterMedium,
    FilterHigh,
    FilterDetelecineRequired,
    FilterDetelecine,
    FilterLensCorrection,
    FilterLensUnavailable,
    FilterEditingPreview,
    FilterEditPreview,
    FilterRegion,
    FilterRemoveLogo,
    FilterDelogoUnavailable,
    FilterGrayscale,
    FilterOff,
    FilterOn,
    FilterDeinterlaceControl,
    FilterDeinterlace,
    FilterMutuallyExclusive,
    FilterResetAll,
    FilterLutDialog,

    VideoNvencOptions,
    ImageJxlCompression,
    ImageLossy,
    ImageLossless,
    ImageBmpEncoding,
    ImageBmpUncompressed,
    ImageEncoding,
    ImageSelectFormat,
    ImageJpegEncoding,
    ImageQuality,
    ImageJpegHuffman,
    ImageWebpEncoding,
    ImageEffort,
    ImageFastest,
    ImageCompressionEffort,
    ImageWebpPreset,
    ImagePngCompression,
    ImageCompressionLevel,
    ImagePngPrediction,
    ImageTiffCompression,
    ImageWebpCompressionMode,
    ImageJpegQuality,
    ImageWebpQuality,
    ImageWebpCompression,
    ImageOptimized,
    ImageDefault,
    ImageSmallerSlower,
    ImageStandardTables,
    ImageBalancedEncoder,
    ImagePicture,
    ImageIndoor,
    ImagePhoto,
    ImageOutdoor,
    ImageDrawing,
    ImageLines,
    ImageIcon,
    ImageColorful,
    ImageText,
    ImageTextLike,
    ImagePngDefault,
    ImageMixed,
    ImageAdaptive,
    ImageHorizontal,
    ImageVertical,
    ImageAverage,
    ImageAverageHint,
    ImageNoPrediction,
    ImageFastLossless,
    ImageBroadLossless,
    ImageSmallerLossless,
    ImageRaw,
    ImageUncompressed,

    VideoEncoder,
    VideoChecking,
    VideoCheckAgain,
    VideoNotChecked,
    VideoCouldNotStart,
    VideoCheckTimedOut,
    VideoCheckCancelled,
    VideoCheckStartFailed,
    VideoCheckIncomplete,
    VideoPreviousStopping,
    VideoEncoderListUnavailable,
    VideoNotIncluded,
    VideoPixelFormat,
    VideoEncodingSpeed,
    VideoAv1Preset,
    VideoQualityControl,
    VideoEncodingQuality,
    VideoQualityFactor,
    VideoLowQuality,
    VideoBestQuality,
    VideoSmallest,
    VideoTargetBitrate,
    VideoTwoPass,
    VideoTwoPassHint,
    VideoConstantQuality,
    VideoTargetBitrateChoice,
    VideoSpatialAq,
    VideoSpatialHint,
    VideoTemporalAq,
    VideoTemporalHint,
    VideoToolboxOptions,
    VideoSoftwareFallback,
    VideoSoftwareFallbackHint,
    VideoHardwareAcceleration,
    VideoHardwareDecode,
    VideoHardwareDecodeHint,
    VideoCrfA11y,
    VideoQualityA11y,
    VideoBitrateA11y,
    VideoAuto,
    VideoEncoderDefault,
    VideoIncompatibleCodec,
    VideoSlowest,
    VideoFastest,
    VideoDefaultSpeed,
    VideoSpeedRange,
    VideoBalancedSpeed,
    VideoIncompatiblePreset,
    VideoUltrafast,
    VideoSuperfast,
    VideoVeryFast,
    VideoFaster,
    VideoFast,
    VideoMedium,
    VideoSlow,
    VideoSlower,
    VideoVerySlow,
    VideoFastestLargest,
    VideoVeryFastHint,
    VideoFastHint,
    VideoFasterHint,
    VideoFastCompression,
    VideoSlowSmaller,
    VideoHighCompression,
    VideoSmallestSlowest,
    VideoBalancedDefault,
    VideoYuv420Eight,
    VideoYuv422Eight,
    VideoYuv444Eight,
    VideoYuv420Ten,
    VideoYuv422Ten,
    VideoYuv444Ten,
    VideoEncoderFallback {
        codec: String,
    },
    VideoEncoderHardware {
        codec: String,
    },
    VideoPresetIndex {
        index: String,
    },
    VideoSpeedIndex {
        index: String,
    },

    VideoResolution,
    VideoWidth,
    VideoHeight,
    VideoCustom,
    VideoOriginal,
    VideoScaling,
    VideoBilinear,
    VideoBicubic,
    VideoNearest,
    VideoFrameRate,
    VideoSameSource,
    VideoPaletteColors,
    VideoDithering,
    VideoDitherNone,
    VideoLoopCount,
    VideoLoopHint,
    VideoWidthA11y,
    VideoHeightA11y,
    VideoGifLoopA11y,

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
            Self::SubtitleType => "subtitle-type",
            Self::SubtitleSelectable => "subtitle-selectable",
            Self::SubtitleBurnIn => "subtitle-burn-in",
            Self::SubtitleExternalFiles => "subtitle-external-files",
            Self::SubtitleAddFile => "subtitle-add-file",
            Self::SubtitleAddFiles => "subtitle-add-files",
            Self::SubtitleBurnFile => "subtitle-burn-file",
            Self::SubtitleBurnCopyDisabled => "subtitle-burn-copy-disabled",
            Self::SubtitleBurnUnavailable => "subtitle-burn-unavailable",
            Self::SubtitleBurnReencode => "subtitle-burn-reencode",
            Self::SubtitleClearFile => "subtitle-clear-file",
            Self::SubtitleDefaultFont => "subtitle-default-font",
            Self::SubtitleEmbedded => "subtitle-embedded",
            Self::SubtitleExternalFile => "subtitle-external-file",
            Self::SubtitleFont => "subtitle-font",
            Self::SubtitleForced => "subtitle-forced",
            Self::SubtitlePreserveHint => "subtitle-preserve-hint",
            Self::SubtitleNoExternalFiles => "subtitle-no-external-files",
            Self::SubtitleNoSubtitles => "subtitle-no-subtitles",
            Self::SubtitleOutlineColor => "subtitle-outline-color",
            Self::SubtitlePosition => "subtitle-position",
            Self::SubtitleSize => "subtitle-size",
            Self::SubtitleStyleHint => "subtitle-style-hint",
            Self::SubtitleStyle => "subtitle-style",
            Self::SubtitleFontHue => "subtitle-font-hue",
            Self::SubtitleFontSv => "subtitle-font-sv",
            Self::SubtitleFontSize => "subtitle-font-size",
            Self::SubtitleFontA11y => "subtitle-font-a11y",
            Self::SubtitleOutlineHue => "subtitle-outline-hue",
            Self::SubtitleOutlineSv => "subtitle-outline-sv",
            Self::SubtitleTextColor => "subtitle-text-color",
            Self::SubtitleDvbEncoder => "subtitle-dvb-encoder",
            Self::SubtitleFormatCannotEmbed => "subtitle-format-cannot-embed",
            Self::SubtitleUseBurn => "subtitle-use-burn",
            Self::SubtitleDvbTrack => "subtitle-dvb-track",
            Self::SubtitleBottom => "subtitle-bottom",
            Self::SubtitleMiddle => "subtitle-middle",
            Self::SubtitleTop => "subtitle-top",
            Self::SubtitleLanguageA11y => "subtitle-language-a11y",
            Self::SubtitleTitleA11y => "subtitle-title-a11y",
            Self::SubtitleFontHex => "subtitle-font-hex",
            Self::SubtitleOutlineHex => "subtitle-outline-hex",
            Self::SubtitleChooseFile => "subtitle-choose-file",
            Self::SubtitleChooseExternal => "subtitle-choose-external",
            Self::SubtitleFiles => "subtitle-files",
            Self::SubtitleSpeedWarning { .. } => "subtitle-speed-warning",
            Self::SubtitleSpeedHint { .. } => "subtitle-speed-hint",
            Self::SubtitleRemoveExternal { .. } => "subtitle-remove-external",
            Self::SubtitleSvValue { .. } => "subtitle-sv-value",
            Self::SubtitleIncompatible { .. } => "subtitle-incompatible",
            Self::TrackExclude => "track-exclude",
            Self::TrackInclude => "track-include",
            Self::AudioFilterLevels => "audio-filter-levels",
            Self::AudioFilterTone => "audio-filter-tone",
            Self::AudioFilterCleanup => "audio-filter-cleanup",
            Self::AudioFilterStereoHint => "audio-filter-stereo-hint",
            Self::AudioFilterVolume => "audio-filter-volume",
            Self::AudioFilterLimiter => "audio-filter-limiter",
            Self::AudioFilterBass => "audio-filter-bass",
            Self::AudioFilterTreble => "audio-filter-treble",
            Self::AudioFilterHighPass => "audio-filter-high-pass",
            Self::AudioFilterLowPass => "audio-filter-low-pass",
            Self::AudioFilterNoiseReduction => "audio-filter-noise-reduction",
            Self::AudioFilterNoiseReductionA11y => "audio-filter-noise-reduction-a11y",
            Self::AudioFilterDeclick => "audio-filter-declick",
            Self::AudioFilterDeesser => "audio-filter-deesser",
            Self::AudioFilterTrimSilence => "audio-filter-trim-silence",
            Self::AudioFilterStereoWidth => "audio-filter-stereo-width",
            Self::AudioFilterStereoWidthA11y => "audio-filter-stereo-width-a11y",
            Self::AudioFilterNormalize => "audio-filter-normalize",
            Self::AudioFilterLoudnormUnavailable => "audio-filter-loudnorm-unavailable",
            Self::AudioFilterLoudnessTarget => "audio-filter-loudness-target",
            Self::AudioFilterWeb14 => "audio-filter-web14",
            Self::AudioFilterStandard16 => "audio-filter-standard16",
            Self::AudioFilterCompressor => "audio-filter-compressor",
            Self::AudioFilterCompressorUnavailable => "audio-filter-compressor-unavailable",
            Self::AudioFilterCompressorControl => "audio-filter-compressor-control",
            Self::AudioFilterGentle => "audio-filter-gentle",
            Self::AudioFilterBalanced => "audio-filter-balanced",
            Self::AudioFilterStrong => "audio-filter-strong",
            Self::AudioFilterLeveler => "audio-filter-leveler",
            Self::AudioFilterLevelerUnavailable => "audio-filter-leveler-unavailable",
            Self::AudioFilterLevelerStrength => "audio-filter-leveler-strength",
            Self::AudioFilterResetAll => "audio-filter-reset-all",
            Self::AudioCodec => "audio-codec",
            Self::AudioCodecLabel => "audio-codec-label",
            Self::AudioChannels => "audio-channels",
            Self::AudioStreamCopyHint => "audio-stream-copy-hint",
            Self::AudioMp2Hint => "audio-mp2-hint",
            Self::AudioSourceTracks => "audio-source-tracks",
            Self::AudioNoTracks => "audio-no-tracks",
            Self::AudioBest => "audio-best",
            Self::AudioQualityLevel => "audio-quality-level",
            Self::AudioVariableBitrate => "audio-variable-bitrate",
            Self::AudioVariableChoice => "audio-variable-choice",
            Self::AudioBitrate => "audio-bitrate",
            Self::AudioBitrateIgnored => "audio-bitrate-ignored",
            Self::AudioBitrateA11y => "audio-bitrate-a11y",
            Self::AudioQualityA11y => "audio-quality-a11y",
            Self::AudioNo => "audio-no",
            Self::AudioYes => "audio-yes",
            Self::AudioOriginalChannels => "audio-original-channels",
            Self::AudioStereo => "audio-stereo",
            Self::AudioMono => "audio-mono",
            Self::AudioOriginalRate => "audio-original-rate",
            Self::AudioAutomatic => "audio-automatic",
            Self::AudioCustom => "audio-custom",
            Self::AudioSampleRate => "audio-sample-rate",
            Self::AudioCustomRate => "audio-custom-rate",
            Self::AudioCustomRateA11y => "audio-custom-rate-a11y",
            Self::AudioTrackLanguage => "audio-track-language",
            Self::AudioTrackTitle => "audio-track-title",
            Self::AudioOptionalLabel => "audio-optional-label",
            Self::AudioLanguageExample => "audio-language-example",
            Self::AudioLanguageA11y => "audio-language-a11y",
            Self::AudioTitleA11y => "audio-title-a11y",
            Self::AudioTrackPreserveHint => "audio-track-preserve-hint",
            Self::AudioDefaultTrack => "audio-default-track",
            Self::AudioEditTrack => "audio-edit-track",
            Self::AudioAlacLossless => "audio-alac-lossless",
            Self::AudioFlacLossless => "audio-flac-lossless",
            Self::AudioBlurayLossless => "audio-bluray-lossless",
            Self::AudioAacStereo => "audio-aac-stereo",
            Self::AudioOpusUnknown => "audio-opus-unknown",
            Self::AudioOpusMax => "audio-opus-max",
            Self::AudioOpusLayout => "audio-opus-layout",
            Self::AudioTitleControl => "audio-title-control",
            Self::AudioLanguageControl => "audio-language-control",
            Self::AudioOneDefault => "audio-one-default",
            Self::AudioSourceTrack => "audio-source-track",
            Self::AudioTrackIndex { .. } => "audio-track-index",
            Self::AudioSourceRate { .. } => "audio-source-rate",
            Self::AudioRateUnsupported { .. } => "audio-rate-unsupported",
            Self::AudioTrackReason { .. } => "audio-track-reason",
            Self::AudioTrackMetadataReason { .. } => "audio-track-metadata-reason",
            Self::AudioContainerOneTrack { .. } => "audio-container-one-track",
            Self::AudioOpusBitrate { .. } => "audio-opus-bitrate",
            Self::AudioContainerDefault { .. } => "audio-container-default",
            Self::AudioLanguageCode { .. } => "audio-language-code",
            Self::AudioMovLanguage { .. } => "audio-mov-language",
            Self::AudioRateIncompatible { .. } => "audio-rate-incompatible",
            Self::AudioHeaderLimit { .. } => "audio-header-limit",
            Self::AudioMp2Rate { .. } => "audio-mp2-rate",
            Self::AudioVorbisRate { .. } => "audio-vorbis-rate",
            Self::AudioRateValue { .. } => "audio-rate-value",
            Self::AudioChannelsCount { .. } => "audio-channels-count",
            Self::FilterColor => "filter-color",
            Self::FilterDetail => "filter-detail",
            Self::FilterRestoration => "filter-restoration",
            Self::FilterStyle => "filter-style",
            Self::FilterLensWatermark => "filter-lens-watermark",
            Self::FilterMotion => "filter-motion",
            Self::FilterTiming => "filter-timing",
            Self::FilterSpeedSubtitleWarning => "filter-speed-subtitle-warning",
            Self::FilterSpeedCopiedAudio => "filter-speed-copied-audio",
            Self::FilterSpeedAtempoMissing => "filter-speed-atempo-missing",
            Self::FilterSpeedAudioTempo => "filter-speed-audio-tempo",
            Self::FilterBrightness => "filter-brightness",
            Self::FilterContrast => "filter-contrast",
            Self::FilterSaturation => "filter-saturation",
            Self::FilterGamma => "filter-gamma",
            Self::FilterHue => "filter-hue",
            Self::FilterTemperature => "filter-temperature",
            Self::FilterSharpen => "filter-sharpen",
            Self::FilterGaussianBlur => "filter-gaussian-blur",
            Self::FilterGaussianBlurA11y => "filter-gaussian-blur-a11y",
            Self::FilterDeband => "filter-deband",
            Self::FilterDeblock => "filter-deblock",
            Self::FilterVignette => "filter-vignette",
            Self::FilterSpeed => "filter-speed",
            Self::FilterFadeIn => "filter-fade-in",
            Self::FilterFadeOut => "filter-fade-out",
            Self::FilterLensK1 => "filter-lens-k1",
            Self::FilterLensK2 => "filter-lens-k2",
            Self::FilterUnavailable => "filter-unavailable",
            Self::FilterStabilize => "filter-stabilize",
            Self::FilterReset => "filter-reset",
            Self::FilterLutEnable => "filter-lut-enable",
            Self::FilterLutUnavailable => "filter-lut-unavailable",
            Self::FilterLutChoose => "filter-lut-choose",
            Self::FilterLutSelect => "filter-lut-select",
            Self::FilterLutClear => "filter-lut-clear",
            Self::FilterLutNearest => "filter-lut-nearest",
            Self::FilterLutTrilinear => "filter-lut-trilinear",
            Self::FilterLutTetrahedral => "filter-lut-tetrahedral",
            Self::FilterLutPyramid => "filter-lut-pyramid",
            Self::FilterLutPrism => "filter-lut-prism",
            Self::FilterInterpolation => "filter-interpolation",
            Self::FilterLutInterpolation => "filter-lut-interpolation",
            Self::FilterStandard => "filter-standard",
            Self::FilterAdaptive => "filter-adaptive",
            Self::FilterMode => "filter-mode",
            Self::FilterSharpenMode => "filter-sharpen-mode",
            Self::FilterDenoise => "filter-denoise",
            Self::FilterDenoiseUnavailable => "filter-denoise-unavailable",
            Self::FilterDenoiseMode => "filter-denoise-mode",
            Self::FilterStrength => "filter-strength",
            Self::FilterDenoiseControl => "filter-denoise-control",
            Self::FilterTemporal => "filter-temporal",
            Self::FilterHighQuality => "filter-high-quality",
            Self::FilterLow => "filter-low",
            Self::FilterMedium => "filter-medium",
            Self::FilterHigh => "filter-high",
            Self::FilterDetelecineRequired => "filter-detelecine-required",
            Self::FilterDetelecine => "filter-detelecine",
            Self::FilterLensCorrection => "filter-lens-correction",
            Self::FilterLensUnavailable => "filter-lens-unavailable",
            Self::FilterEditingPreview => "filter-editing-preview",
            Self::FilterEditPreview => "filter-edit-preview",
            Self::FilterRegion => "filter-region",
            Self::FilterRemoveLogo => "filter-remove-logo",
            Self::FilterDelogoUnavailable => "filter-delogo-unavailable",
            Self::FilterGrayscale => "filter-grayscale",
            Self::FilterOff => "filter-off",
            Self::FilterOn => "filter-on",
            Self::FilterDeinterlaceControl => "filter-deinterlace-control",
            Self::FilterDeinterlace => "filter-deinterlace",
            Self::FilterMutuallyExclusive => "filter-mutually-exclusive",
            Self::FilterResetAll => "filter-reset-all",
            Self::FilterLutDialog => "filter-lut-dialog",
            Self::VideoNvencOptions => "video-nvenc-options",
            Self::ImageJxlCompression => "image-jxl-compression",
            Self::ImageLossy => "image-lossy",
            Self::ImageLossless => "image-lossless",
            Self::ImageBmpEncoding => "image-bmp-encoding",
            Self::ImageBmpUncompressed => "image-bmp-uncompressed",
            Self::ImageEncoding => "image-encoding",
            Self::ImageSelectFormat => "image-select-format",
            Self::ImageJpegEncoding => "image-jpeg-encoding",
            Self::ImageQuality => "image-quality",
            Self::ImageJpegHuffman => "image-jpeg-huffman",
            Self::ImageWebpEncoding => "image-webp-encoding",
            Self::ImageEffort => "image-effort",
            Self::ImageFastest => "image-fastest",
            Self::ImageCompressionEffort => "image-compression-effort",
            Self::ImageWebpPreset => "image-webp-preset",
            Self::ImagePngCompression => "image-png-compression",
            Self::ImageCompressionLevel => "image-compression-level",
            Self::ImagePngPrediction => "image-png-prediction",
            Self::ImageTiffCompression => "image-tiff-compression",
            Self::ImageWebpCompressionMode => "image-webp-compression-mode",
            Self::ImageJpegQuality => "image-jpeg-quality",
            Self::ImageWebpQuality => "image-webp-quality",
            Self::ImageWebpCompression => "image-webp-compression",
            Self::ImageOptimized => "image-optimized",
            Self::ImageDefault => "image-default",
            Self::ImageSmallerSlower => "image-smaller-slower",
            Self::ImageStandardTables => "image-standard-tables",
            Self::ImageBalancedEncoder => "image-balanced-encoder",
            Self::ImagePicture => "image-picture",
            Self::ImageIndoor => "image-indoor",
            Self::ImagePhoto => "image-photo",
            Self::ImageOutdoor => "image-outdoor",
            Self::ImageDrawing => "image-drawing",
            Self::ImageLines => "image-lines",
            Self::ImageIcon => "image-icon",
            Self::ImageColorful => "image-colorful",
            Self::ImageText => "image-text",
            Self::ImageTextLike => "image-text-like",
            Self::ImagePngDefault => "image-png-default",
            Self::ImageMixed => "image-mixed",
            Self::ImageAdaptive => "image-adaptive",
            Self::ImageHorizontal => "image-horizontal",
            Self::ImageVertical => "image-vertical",
            Self::ImageAverage => "image-average",
            Self::ImageAverageHint => "image-average-hint",
            Self::ImageNoPrediction => "image-no-prediction",
            Self::ImageFastLossless => "image-fast-lossless",
            Self::ImageBroadLossless => "image-broad-lossless",
            Self::ImageSmallerLossless => "image-smaller-lossless",
            Self::ImageRaw => "image-raw",
            Self::ImageUncompressed => "image-uncompressed",
            Self::VideoEncoder => "video-encoder",
            Self::VideoChecking => "video-checking",
            Self::VideoCheckAgain => "video-check-again",
            Self::VideoNotChecked => "video-not-checked",
            Self::VideoCouldNotStart => "video-could-not-start",
            Self::VideoCheckTimedOut => "video-check-timed-out",
            Self::VideoCheckCancelled => "video-check-cancelled",
            Self::VideoCheckStartFailed => "video-check-start-failed",
            Self::VideoCheckIncomplete => "video-check-incomplete",
            Self::VideoPreviousStopping => "video-previous-stopping",
            Self::VideoEncoderListUnavailable => "video-encoder-list-unavailable",
            Self::VideoNotIncluded => "video-not-included",
            Self::VideoPixelFormat => "video-pixel-format",
            Self::VideoEncodingSpeed => "video-encoding-speed",
            Self::VideoAv1Preset => "video-av1-preset",
            Self::VideoQualityControl => "video-quality-control",
            Self::VideoEncodingQuality => "video-encoding-quality",
            Self::VideoQualityFactor => "video-quality-factor",
            Self::VideoLowQuality => "video-low-quality",
            Self::VideoBestQuality => "video-best-quality",
            Self::VideoSmallest => "video-smallest",
            Self::VideoTargetBitrate => "video-target-bitrate",
            Self::VideoTwoPass => "video-two-pass",
            Self::VideoTwoPassHint => "video-two-pass-hint",
            Self::VideoConstantQuality => "video-constant-quality",
            Self::VideoTargetBitrateChoice => "video-target-bitrate-choice",
            Self::VideoSpatialAq => "video-spatial-aq",
            Self::VideoSpatialHint => "video-spatial-hint",
            Self::VideoTemporalAq => "video-temporal-aq",
            Self::VideoTemporalHint => "video-temporal-hint",
            Self::VideoToolboxOptions => "video-toolbox-options",
            Self::VideoSoftwareFallback => "video-software-fallback",
            Self::VideoSoftwareFallbackHint => "video-software-fallback-hint",
            Self::VideoHardwareAcceleration => "video-hardware-acceleration",
            Self::VideoHardwareDecode => "video-hardware-decode",
            Self::VideoHardwareDecodeHint => "video-hardware-decode-hint",
            Self::VideoCrfA11y => "video-crf-a11y",
            Self::VideoQualityA11y => "video-quality-a11y",
            Self::VideoBitrateA11y => "video-bitrate-a11y",
            Self::VideoAuto => "video-auto",
            Self::VideoEncoderDefault => "video-encoder-default",
            Self::VideoIncompatibleCodec => "video-incompatible-codec",
            Self::VideoSlowest => "video-slowest",
            Self::VideoFastest => "video-fastest",
            Self::VideoDefaultSpeed => "video-default-speed",
            Self::VideoSpeedRange => "video-speed-range",
            Self::VideoBalancedSpeed => "video-balanced-speed",
            Self::VideoIncompatiblePreset => "video-incompatible-preset",
            Self::VideoUltrafast => "video-ultrafast",
            Self::VideoSuperfast => "video-superfast",
            Self::VideoVeryFast => "video-very-fast",
            Self::VideoFaster => "video-faster",
            Self::VideoFast => "video-fast",
            Self::VideoMedium => "video-medium",
            Self::VideoSlow => "video-slow",
            Self::VideoSlower => "video-slower",
            Self::VideoVerySlow => "video-very-slow",
            Self::VideoFastestLargest => "video-fastest-largest",
            Self::VideoVeryFastHint => "video-very-fast-hint",
            Self::VideoFastHint => "video-fast-hint",
            Self::VideoFasterHint => "video-faster-hint",
            Self::VideoFastCompression => "video-fast-compression",
            Self::VideoSlowSmaller => "video-slow-smaller",
            Self::VideoHighCompression => "video-high-compression",
            Self::VideoSmallestSlowest => "video-smallest-slowest",
            Self::VideoBalancedDefault => "video-balanced-default",
            Self::VideoYuv420Eight => "video-yuv420-eight",
            Self::VideoYuv422Eight => "video-yuv422-eight",
            Self::VideoYuv444Eight => "video-yuv444-eight",
            Self::VideoYuv420Ten => "video-yuv420-ten",
            Self::VideoYuv422Ten => "video-yuv422-ten",
            Self::VideoYuv444Ten => "video-yuv444-ten",
            Self::VideoEncoderFallback { .. } => "video-encoder-fallback",
            Self::VideoEncoderHardware { .. } => "video-encoder-hardware",
            Self::VideoPresetIndex { .. } => "video-preset-index",
            Self::VideoSpeedIndex { .. } => "video-speed-index",
            Self::VideoResolution => "video-resolution",
            Self::VideoWidth => "video-width",
            Self::VideoHeight => "video-height",
            Self::VideoCustom => "video-custom",
            Self::VideoOriginal => "video-original",
            Self::VideoScaling => "video-scaling",
            Self::VideoBilinear => "video-bilinear",
            Self::VideoBicubic => "video-bicubic",
            Self::VideoNearest => "video-nearest",
            Self::VideoFrameRate => "video-frame-rate",
            Self::VideoSameSource => "video-same-source",
            Self::VideoPaletteColors => "video-palette-colors",
            Self::VideoDithering => "video-dithering",
            Self::VideoDitherNone => "video-dither-none",
            Self::VideoLoopCount => "video-loop-count",
            Self::VideoLoopHint => "video-loop-hint",
            Self::VideoWidthA11y => "video-width-a11y",
            Self::VideoHeightA11y => "video-height-a11y",
            Self::VideoGifLoopA11y => "video-gif-loop-a11y",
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

    #[expect(
        clippy::too_many_lines,
        reason = "The typed message argument contract groups shared variables in one exhaustive match."
    )]
    fn arguments(&self) -> FluentArgs<'_> {
        let mut args = FluentArgs::new();
        match self {
            Self::SubtitleSpeedWarning { speed } | Self::SubtitleSpeedHint { speed } => {
                args.set("speed", speed.as_str());
            }
            Self::SubtitleSvValue {
                saturation,
                brightness,
            } => {
                args.set("saturation", saturation.as_str());
                args.set("brightness", brightness.as_str());
            }
            Self::SubtitleIncompatible { codec, container } => {
                args.set("codec", codec.as_str());
                args.set("container", container.as_str());
            }

            Self::SubtitleRemoveExternal { index }
            | Self::AudioTrackIndex { index }
            | Self::VideoPresetIndex { index }
            | Self::VideoSpeedIndex { index } => {
                args.set("index", index.as_str());
            }
            Self::AudioSourceRate { rate }
            | Self::AudioRateUnsupported { rate }
            | Self::AudioMp2Rate { rate }
            | Self::AudioRateValue { rate } => {
                args.set("rate", rate.as_str());
            }
            Self::AudioTrackReason { index, reason }
            | Self::AudioTrackMetadataReason { index, reason } => {
                args.set("index", index.as_str());
                args.set("reason", reason.as_str());
            }
            Self::AudioContainerOneTrack { container }
            | Self::AudioContainerDefault { container }
            | Self::AudioLanguageCode { container } => {
                args.set("container", container.as_str());
            }
            Self::AudioOpusBitrate { maximum } => {
                args.set("maximum", maximum.as_str());
            }
            Self::AudioMovLanguage { value } => {
                args.set("value", value.as_str());
            }
            Self::AudioRateIncompatible {
                codec,
                container,
                rate,
            } => {
                args.set("codec", codec.as_str());
                args.set("container", container.as_str());
                args.set("rate", rate.as_str());
            }
            Self::AudioHeaderLimit {
                codec,
                rate,
                container,
                count,
            } => {
                args.set("codec", codec.as_str());
                args.set("rate", rate.as_str());
                args.set("container", container.as_str());
                args.set("count", count.as_str());
            }
            Self::AudioVorbisRate {
                count,
                rate,
                bitrate,
            } => {
                args.set("count", count.as_str());
                args.set("rate", rate.as_str());
                args.set("bitrate", bitrate.as_str());
            }
            Self::AudioChannelsCount { count } => args.set("count", *count),

            Self::VideoEncoderFallback { codec } | Self::VideoEncoderHardware { codec } => {
                args.set("codec", codec.as_str());
            }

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
