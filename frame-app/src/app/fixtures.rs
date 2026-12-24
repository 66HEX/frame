mod anamorphic;

use crate::app::inspector;
use crate::app::inspector::subtitles::state::{SettingsSubtitleMode, SettingsSubtitlePopover};
use crate::app::model::{ActiveView, VisualFixture};
use crate::app::preferences::state::AppearancePopover;
use crate::app::preview::state::CropSelect;
use crate::app::root::FrameRoot;
use crate::app::updates::state::UpdateStatus;
use crate::appearance::ScalePreset;
use crate::file_queue::{FileItem, FileQueue, FileStatus};
use crate::preview::CropRect;
use crate::settings::{
    ConversionConfig, DeinterlaceMode, FilterStrength, PresetDefinition, SettingsTab, SourceKind,
    SourceMetadata, SourceTags,
};
use crate::source_metadata::SourceMetadataStore;
use frame_core::events::ConversionEvent;
use frame_updater::{PlatformAssetKey, UpdateAsset, UpdateChannel, UpdateInfo};
use semver::Version;

const UPDATE_AVAILABLE_RELEASE_NOTES: &str = r"
# Frame 0.30.0

### Added

- **Native GPUI Application:** Rebuilt Frame as a Rust-native GPUI-CE desktop app, replacing the previous Tauri/Svelte shell while keeping the main workspace, preview, settings, queue, and logs workflows in a single native application.
- **Rust Workspace Architecture:** Added dedicated `frame-app`, `frame-core`, and `frame-updater` crates so FFmpeg argument generation, media probing, compatibility rules, queue control, and update logic can be tested and shipped outside the UI layer.
- **Native Packaging Pipeline:** Added Rust-based release tooling, macOS/Linux/Windows bundle scripts, Linux desktop metadata, Windows resource embedding, and generated GitHub Actions workflows for building release artifacts.
- **Signed Update System:** Added a signed-manifest updater with platform-specific assets, SHA-256 verification, Ed25519 manifest signatures, install planning, and a bundled update helper for replacing installed builds.
- **GPUI Preview and Editing Surface:** Added a native preview panel with crop, transform, trim timeline, overlay controls, zoom handling, and FFmpeg-backed frame extraction for video, image, and audio workflows.
- **Native Settings and Metadata Panels:** Added GPUI settings surfaces for source details, output selection, video, audio, images, subtitles, metadata, and presets using the shared media compatibility model.
- **Image Encoding Controls:** Added format-specific still-image encoding controls for JPEG, WebP, PNG, and TIFF, including JPEG quality/Huffman mode, WebP lossy/lossless mode, quality/compression/presets, PNG compression/prediction, and TIFF compression selection with Rust-side validation and FFmpeg argument mapping.

### Changed

- **Application Runtime:** Moved the production app from a webview-based Tauri runtime to a native Rust/GPUI runtime, reducing the JavaScript frontend boundary and making Rust the primary application layer.
- **Conversion Flow:** Reworked import, queue, progress, cancellation, pause/resume, logging, and notification handling around native Rust state and process controllers while preserving FFmpeg-based conversion behavior.
- **Media Compatibility:** Centralized container, codec, stream, pixel-format, image, subtitle, and metadata rules in `frame-core` so UI option availability and conversion validation use the same Rust model.
- **Documentation:** Updated the project documentation around the GPUI-CE stack, Rust workspace layout, native packaging scripts, bundled FFmpeg runtime setup, and signed update manifest flow.

### Removed

- **Tauri/Svelte Application Shell:** Removed the previous `src-tauri` backend, SvelteKit frontend, Tauri capabilities/configuration, webview services, stores, components, routes, and JavaScript build toolchain.
- **Frontend Localization System:** Removed the previous Svelte-era locale dictionaries and i18n extraction/sync guardrail scripts.
- **Legacy Web Preview Pipeline:** Removed the Pixi/WebGPU web preview implementation in favor of the GPUI/FFmpeg-backed native preview implementation.
- **FFmpeg Log Syntax Highlighting:** Removed the previous web-based FFmpeg log syntax highlighting from the Logs view during the native GPUI rewrite.
- **ML Upscaling Runtime:** Removed the bundled RealESRGAN model assets and Tauri upscaling worker path from the production app.
- **Legacy App Icon Sets:** Removed unused Tauri mobile/store icon resources, keeping the desktop package icon set consumed by the native bundle scripts.
";

impl FrameRoot {
    fn open_appearance_fixture(&mut self, popover: AppearancePopover) {
        self.open_app_settings();
        self.open_app_settings_appearance_popover(popover);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "The visual fixture dispatcher explicitly maps each synthetic scenario to its own state setup."
    )]
    pub(super) fn apply_visual_fixture(&mut self, fixture: Option<VisualFixture>) {
        match fixture {
            Some(VisualFixture::AppSettings) => self.open_app_settings(),
            Some(VisualFixture::AppSettingsThemeOpen) => {
                self.open_appearance_fixture(AppearancePopover::Theme);
            }
            #[cfg(feature = "localization-preview")]
            Some(VisualFixture::AppSettingsLanguageOpen) => {
                self.open_appearance_fixture(AppearancePopover::Language);
            }
            Some(VisualFixture::AppSettingsUiOpen) => {
                self.appearance.ui_scale = ScalePreset::Percent200;
                self.open_app_settings();
                self.toggle_app_settings_appearance_popover(AppearancePopover::UiScale);
            }
            Some(VisualFixture::LogsActive) => self.apply_logs_active_fixture(),
            Some(VisualFixture::PreviewCropOptions) => {
                self.apply_preview_crop_fixture();
                self.preview_ui.crop_options.popover = Some(CropSelect::Aspect);
                self.set_crop_custom_mode(true);
            }
            Some(VisualFixture::PreviewCropCustom) => {
                self.apply_preview_crop_fixture();
                self.settings_ui.active_tab = SettingsTab::Output;
                self.settings_ui
                    .expanded_output_sections
                    .insert(crate::settings::OutputSection::Video);
                self.preview_ui.crop_options.popover = None;
                self.preview_ui.crop_options.custom = true;
                self.set_crop_custom_mode(false);
            }
            Some(VisualFixture::SettingsVideoAv1) => {
                self.apply_settings_video_fixture();
                if let Some(file) = self.file_queue.selected_file_mut() {
                    file.config.video_codec = "libsvtav1".into();
                    file.config.preset = "4".into();
                    file.config.pixel_format = "yuv420p10le".into();
                }
            }
            Some(VisualFixture::SettingsVideoProres) => self.apply_settings_video_prores_fixture(),
            Some(VisualFixture::SettingsVideoVp9) => self.apply_settings_video_vp9_fixture(),
            Some(VisualFixture::SettingsVideoHardware) => {
                self.apply_settings_video_hardware_fixture();
            }
            Some(VisualFixture::PreviewAnamorphicCrop) => self.apply_anamorphic_fixture(false),
            Some(VisualFixture::PreviewAnamorphicOverlay) => self.apply_anamorphic_fixture(true),
            Some(VisualFixture::PreviewCrop) => self.apply_preview_crop_fixture(),
            Some(VisualFixture::PreviewReady) => self.apply_preview_ready_fixture(),
            Some(VisualFixture::PreviewSourceFrameSaved) => {
                self.apply_preview_source_frame_saved_fixture();
            }

            Some(VisualFixture::PreviewTransport | VisualFixture::PreviewTrim) => {
                self.apply_preview_ready_fixture();
                self.preview_ui.playback_file_id = Some("fixture-preview".into());
                self.preview_ui.playback = crate::app::preview::preview_playback_state(
                    crate::preview::PreviewMediaKind::Video,
                    90.4,
                    None,
                    None,
                );
                self.preview_ui.transport.hovered = true;
                self.preview_ui.transport.open = fixture == Some(VisualFixture::PreviewTrim);
            }
            Some(VisualFixture::SettingsAudioSampleRate) => {
                self.apply_settings_audio_fixture();
                let file = self.file_queue.selected_file_mut().unwrap();
                file.config.container = "wav".into();
                file.config.audio_codec = "pcm_s16le".into();
                file.config.selected_audio_tracks = vec![0];
                file.config
                    .audio_track_overrides
                    .entry(0)
                    .or_default()
                    .sample_rate = Some(44_100);
            }
            Some(VisualFixture::SettingsAudioTracks) => self.apply_audio_tracks_fixture(),
            Some(VisualFixture::SettingsAudio) => self.apply_settings_audio_fixture(),
            Some(VisualFixture::SettingsAudioFilters) => {
                self.apply_settings_audio_filters_fixture();
            }
            Some(VisualFixture::SettingsImages) => self.apply_settings_images_fixture(),
            Some(VisualFixture::SettingsImagesWebp) => {
                self.apply_settings_images_fixture();
                if let Some(file) = self.file_queue.selected_file_mut() {
                    file.config.container = "webp".into();
                    file.config.image_webp_lossless = true;
                }
            }
            Some(VisualFixture::SettingsMetadata) => self.apply_settings_metadata_fixture(),
            Some(VisualFixture::SettingsOutput) => self.apply_settings_output_fixture(),
            Some(VisualFixture::SettingsPresets) => self.apply_settings_presets_fixture(),
            Some(VisualFixture::SettingsSource) => self.apply_settings_source_fixture(),
            Some(VisualFixture::SettingsSubtitles) => self.apply_settings_subtitles_fixture(),
            Some(VisualFixture::SettingsSubtitlesPopover) => {
                self.apply_settings_subtitles_popover_fixture();
            }
            Some(VisualFixture::SettingsVideo) => self.apply_settings_video_fixture(),
            Some(VisualFixture::SettingsVideoFilters) => {
                self.apply_settings_video_filters_fixture();
            }
            Some(VisualFixture::UpdateAvailable) => self.apply_update_available_fixture(),
            Some(VisualFixture::WorkspaceEncodingStats) => self.apply_encoding_stats_fixture(),
            Some(VisualFixture::WorkspaceAudio) => self.apply_workspace_audio_fixture(),
            Some(VisualFixture::WorkspaceEmpty) => self.apply_workspace_empty_fixture(),
            Some(VisualFixture::WorkspaceImage) => self.apply_workspace_image_fixture(),
            Some(VisualFixture::WorkspaceLargeQueue) => {
                self.apply_workspace_large_queue_fixture();
            }
            None => {}
        }
    }

    pub(super) fn apply_update_available_fixture(&mut self) {
        let Ok(asset_key) = PlatformAssetKey::current() else {
            return;
        };
        let update = Box::new(UpdateInfo {
            version: Version::new(0, 30, 0),
            channel: UpdateChannel::Stable,
            asset_key,
            asset: update_available_fixture_asset(asset_key),
            release_notes_url: Some(
                "https://github.com/66HEX/frame/releases/tag/v0.30.0".to_string(),
            ),
            release_notes_markdown: Some(UPDATE_AVAILABLE_RELEASE_NOTES.to_string()),
        });

        self.update_ui.status = UpdateStatus::Available(update.clone());
        self.update_ui.dialog_info = Some(update);
        self.update_ui.dialog_open = true;
        self.update_ui.dialog_present = true;
    }

    pub(super) fn apply_workspace_empty_fixture(&mut self) {
        self.active_view = ActiveView::Workspace;
        self.file_queue = FileQueue::new();
        self.source_metadata = SourceMetadataStore::default();
        self.settings_ui.active_tab = SettingsTab::Metadata;
    }
    pub(super) fn apply_workspace_audio_fixture(&mut self) {
        self.seed_audio_source_fixture();
        self.settings_ui.active_tab = SettingsTab::Metadata;
    }
    fn apply_encoding_stats_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.is_processing = true;
        let id = "fixture-preview";
        self.file_queue
            .update_status(id, crate::file_queue::FileStatus::Queued, 0);
        self.conversion_events.apply_conversion_event(
            &mut self.file_queue,
            frame_core::events::ConversionEvent::started(id),
        );
        self.conversion_events.apply_conversion_event(
            &mut self.file_queue,
            frame_core::events::ConversionEvent::Progress(frame_core::types::ProgressPayload {
                id: id.into(),
                progress: 64.0,
                stats: Some(frame_core::types::EncodingStats {
                    frame: Some(1389),
                    fps: Some(48.2),
                    size_bytes: Some(42_110_976),
                    bitrate_kbps: Some(5_820.4),
                    speed: Some(2.01),
                    media_seconds: 57.86,
                    elapsed_seconds: 28.8,
                    eta_seconds: Some(16.2),
                    duration_seconds: Some(90.4),
                    pass: None,
                }),
            }),
        );
    }

    pub(super) fn apply_workspace_image_fixture(&mut self) {
        self.seed_image_source_fixture();
        self.settings_ui.active_tab = SettingsTab::Metadata;
    }
    pub(super) fn apply_workspace_large_queue_fixture(&mut self) {
        const FILE_COUNT: usize = 500;

        self.apply_preview_ready_fixture();
        self.file_queue.add_files((1..FILE_COUNT).map(|index| {
            FileItem::from_path(
                format!("fixture-queue-{index:03}"),
                format!("/tmp/render_queue_item_{index:03}.mov"),
                32_000_000 + index as u64 * 1_250_000,
            )
        }));
    }
    pub(super) fn apply_logs_active_fixture(&mut self) {
        self.active_view = ActiveView::Logs;
        self.file_queue.add_file(FileItem::from_path(
            "fixture-video",
            "/tmp/source_render.mov",
            1_572_864_000,
        ));
        self.file_queue
            .update_status("fixture-video", FileStatus::Converting, 64);

        for line in [
            "ffmpeg version 7.1.1 Copyright (c) 2000-2025 the FFmpeg developers",
            "Input #0, mov,mp4,m4a,3gp,3g2,mj2, from 'source_render.mov':",
            "Stream #0:0: Video: prores (HQ), yuv422p10le, 3840x2160, 24 fps",
            "Stream mapping:",
            "frame=  148 fps= 27 q=-0.0 size=   65536kB time=00:00:06.16 bitrate=87145.2kbits/s speed=1.12x",
            "frame=  296 fps= 28 q=-0.0 size=  131072kB time=00:00:12.33 bitrate=87042.7kbits/s speed=1.14x",
            "frame=  444 fps= 29 q=-0.0 size=  196608kB time=00:00:18.50 bitrate=87054.9kbits/s speed=1.16x",
        ] {
            self.conversion_events.apply_conversion_event(
                &mut self.file_queue,
                ConversionEvent::log("fixture-video", line),
            );
        }
    }
    fn apply_preview_source_frame_saved_fixture(&mut self) {
        use crate::app::preview::actions::source_export::{
            SourceFrameExportResult, SourceFrameExportStatus,
        };
        self.apply_preview_ready_fixture();
        self.preview_ui.source_export.status = SourceFrameExportStatus::Saved;
        self.preview_ui.source_export.result = Some(SourceFrameExportResult {
            source_id: "fixture-preview".into(),
            path: "/tmp/source_render_00-00-05.png".into(),
        });
        self.preview_ui.source_export.dialog.open();
    }

    pub(super) fn apply_preview_ready_fixture(&mut self) {
        self.active_view = ActiveView::Workspace;
        self.file_queue.add_file(FileItem::from_path(
            "fixture-preview",
            "/tmp/source_render.mov",
            1_572_864_000,
        ));
        self.source_metadata.mark_ready(
            "fixture-preview".to_string(),
            SourceMetadata {
                media_kind: Some(SourceKind::Video),
                duration: Some("90.400000".to_string()),
                bitrate: Some("12000000".to_string()),
                video_codec: Some("prores".to_string()),
                audio_codec: Some("aac".to_string()),
                audio_tracks: vec![crate::settings::AudioTrack {
                    index: 1,
                    codec: "aac".into(),
                    channels: Some("2".into()),
                    sample_rate: Some("48000".into()),
                    ..Default::default()
                }],
                resolution: Some("3840x2160".to_string()),
                frame_rate: Some(24.0),
                width: Some(3840),
                height: Some(2160),
                video_bitrate_kbps: Some(12_000.0),
                ..SourceMetadata::default()
            },
        );
    }
    pub(super) fn apply_preview_crop_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.preview_ui.crop_file_id = Some("fixture-preview".to_string());
        self.preview_ui.crop_mode = true;
        self.preview_ui.draft_crop = Some(CropRect {
            x: 0.18,
            y: 0.16,
            width: 0.64,
            height: 0.64,
        });
        self.preview_ui.crop_aspect = "1:1".to_string();
    }
    pub(super) fn apply_settings_source_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui.active_tab = SettingsTab::Metadata;
    }
    pub(super) fn apply_settings_output_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::General);
        self.settings_ui.active_tab = SettingsTab::Output;
        self.file_queue
            .update_selected_output_name("source_render_review.mov");
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.container = "mov".to_string();
        }
    }
    pub(super) fn apply_settings_video_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Video);
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.resolution = "custom".to_string();
            file.config.custom_width = Some("1920".to_string());
            file.config.custom_height = Some("1080".to_string());
            file.config.video_bitrate_mode = "crf".to_string();
            file.config.crf = 18;
        }
    }
    fn apply_settings_video_prores_fixture(&mut self) {
        self.apply_settings_video_fixture();
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.container = "mov".into();
            file.config.video_codec = "prores".into();
            file.config.pixel_format = "yuv422p10le".into();
            file.config.preset = "slow".into();
            file.config.video_bitrate_mode = "bitrate".into();
            file.config.video_bitrate = "7500".into();
        }
    }

    fn apply_settings_video_vp9_fixture(&mut self) {
        self.apply_settings_video_fixture();
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.container = "webm".into();
            file.config.video_codec = "vp9".into();
            file.config.audio_codec = "libopus".into();
            file.config.preset = "3".into();
            file.config.pixel_format = "yuv420p".into();
            file.config.crf = 0;
        }
    }

    fn apply_settings_video_hardware_fixture(&mut self) {
        use crate::capabilities::{
            EncoderInventory, HardwareCapabilities, HardwareEncoder, HardwareProbePolicy,
            HardwareProbeReport, HardwareReason, HardwareStatus,
        };
        self.apply_settings_video_fixture();
        self.available_encoders.h264_nvenc = true;
        self.available_encoders.h264_videotoolbox = true;
        self.runtime_capabilities_loading = false;
        self.hardware_capabilities = HardwareCapabilities {
            inventory: EncoderInventory::Complete,
            reports: [
                (HardwareEncoder::H264Nvenc, false, false),
                (HardwareEncoder::H264Videotoolbox, false, false),
                (HardwareEncoder::H264Videotoolbox, true, true),
            ]
            .map(|(encoder, allow_software, available)| HardwareProbeReport {
                policy: HardwareProbePolicy::new(encoder, allow_software),
                status: if available {
                    HardwareStatus::Available
                } else {
                    HardwareStatus::Unavailable
                },
                reason: (!available).then_some(HardwareReason::InitializationFailed),
                diagnostics: String::new(),
                checked_at: std::time::SystemTime::UNIX_EPOCH,
            })
            .into(),
        };
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.video_codec = "h264_nvenc".into();
            file.config.hw_decode = true;
            file.config.nvenc_spatial_aq = true;
        }
    }

    pub(super) fn apply_settings_video_filters_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::VideoFilters);
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.video_filters.color.brightness.enabled = true;
            file.config.video_filters.color.brightness.value = 18;
            file.config.video_filters.color.contrast.enabled = true;
            file.config.video_filters.color.contrast.value = 112;
            file.config.video_filters.temperature.enabled = true;
            file.config.video_filters.temperature.value = 5200;
            file.config.video_filters.sharpen.enabled = true;
            file.config.video_filters.sharpen.value = 35;
            file.config.video_filters.denoise_enabled = true;
            file.config.video_filters.denoise_strength = FilterStrength::Medium;
            file.config.video_filters.deband.enabled = true;
            file.config.video_filters.deband.value = 28;
            file.config.video_filters.vignette.enabled = true;
            file.config.video_filters.vignette.value = 18;
            file.config.video_filters.deinterlace = DeinterlaceMode::Auto;
        }
    }
    pub(super) fn apply_settings_audio_fixture(&mut self) {
        self.seed_audio_source_fixture();
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Audio);
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.container = "mp3".to_string();
            file.config.audio_codec = "mp3".to_string();
            file.config.audio_bitrate_mode = "vbr".to_string();
            file.config.audio_quality = "2".to_string();
            file.config.audio_channels = "stereo".to_string();
            file.config.audio_volume = 145;
            file.config.audio_normalize = true;
            file.config.selected_audio_tracks = vec![1];
        }
    }
    fn apply_audio_tracks_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Audio);
        let mut metadata = self.selected_source_metadata().unwrap();
        let mut mix = metadata.audio_tracks[0].clone();
        mix.language = Some("eng".into());
        mix.metadata_title = Some("Main mix".into());
        mix.label.clone_from(&mix.metadata_title);
        mix.is_default = true;
        let commentary = crate::settings::AudioTrack {
            index: 2,
            language: Some("pol".into()),
            metadata_title: Some("Director commentary".into()),
            label: Some("Director commentary".into()),
            is_default: false,
            ..mix.clone()
        };
        metadata.audio_tracks = vec![mix, commentary];
        self.source_metadata.mark_ready("fixture-preview", metadata);
        let file = self.file_queue.selected_file_mut().unwrap();
        file.config.container = "mkv".into();
        file.config.processing_mode = crate::settings::ProcessingMode::CopyAudio;
        file.config.selected_audio_tracks = vec![1, 2];
    }

    pub(super) fn apply_settings_audio_filters_fixture(&mut self) {
        self.seed_audio_source_fixture();
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::AudioFilters);
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.audio_volume = 132;
            file.config.audio_normalize = true;
            file.config.audio_filters.compressor_enabled = true;
            file.config.audio_filters.compressor_strength = FilterStrength::Medium;
            file.config.audio_filters.limiter.enabled = true;
            file.config.audio_filters.limiter.value = -3;
            file.config.audio_filters.bass.enabled = true;
            file.config.audio_filters.bass.value = 4;
            file.config.audio_filters.treble.enabled = true;
            file.config.audio_filters.treble.value = 3;
            file.config.audio_filters.high_pass.enabled = true;
            file.config.audio_filters.high_pass.value = 80;
            file.config.audio_filters.low_pass.enabled = true;
            file.config.audio_filters.low_pass.value = 16_000;
            file.config.audio_filters.noise_reduction.enabled = true;
            file.config.audio_filters.noise_reduction.value = 12;
            file.config.audio_filters.de_esser.enabled = true;
            file.config.audio_filters.de_esser.value = 35;
            file.config.audio_filters.stereo_width.enabled = true;
            file.config.audio_filters.stereo_width.value = 118;
        }
    }
    pub(super) fn apply_settings_images_fixture(&mut self) {
        self.seed_image_source_fixture();
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.container = "png".to_string();
            file.config.resolution = "custom".to_string();
            file.config.custom_width = Some("2048".to_string());
            file.config.custom_height = Some("1080".to_string());
        }
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Images);
    }
    pub(super) fn apply_settings_metadata_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Metadata);
        self.source_metadata.mark_ready(
            "fixture-preview".to_string(),
            SourceMetadata {
                media_kind: Some(SourceKind::Video),
                duration: Some("90.400000".to_string()),
                bitrate: Some("12000000".to_string()),
                video_codec: Some("prores".to_string()),
                audio_codec: Some("aac".to_string()),
                resolution: Some("3840x2160".to_string()),
                frame_rate: Some(24.0),
                width: Some(3840),
                height: Some(2160),
                video_bitrate_kbps: Some(12_000.0),
                tags: Some(SourceTags {
                    title: Some("Original Scene 24A".to_string()),
                    artist: Some("Frame Camera".to_string()),
                    album: Some("Dailies".to_string()),
                    genre: Some("Editorial".to_string()),
                    date: Some("2026".to_string()),
                    comment: Some("Camera roll A014".to_string()),
                }),
                ..SourceMetadata::default()
            },
        );
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.metadata.title = Some("Render Scene 24A".to_string());
            file.config.metadata.comment = Some("Color pass".to_string());
        }
    }
    pub(super) fn apply_settings_subtitles_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.available_filters.subtitles = true;
        self.settings_ui.active_tab = SettingsTab::Output;
        self.settings_ui
            .expanded_output_sections
            .insert(crate::settings::OutputSection::Subtitles);
        self.subtitle_font_families = vec![
            "Arial".to_string(),
            "Helvetica Neue".to_string(),
            "Inter".to_string(),
            "Noto Sans".to_string(),
            "SF Pro".to_string(),
        ];
        self.source_metadata.mark_ready(
            "fixture-preview".to_string(),
            SourceMetadata {
                media_kind: Some(SourceKind::Video),
                duration: Some("90.400000".to_string()),
                bitrate: Some("12000000".to_string()),
                video_codec: Some("h264".to_string()),
                audio_codec: Some("aac".to_string()),
                resolution: Some("1920x1080".to_string()),
                frame_rate: Some(24.0),
                width: Some(1920),
                height: Some(1080),
                subtitle_tracks: vec![
                    crate::settings::SubtitleTrack {
                        index: 2,
                        codec: "subrip".to_string(),
                        language: Some("eng".to_string()),
                        label: Some("Dialogue".to_string()),
                    },
                    crate::settings::SubtitleTrack {
                        index: 3,
                        codec: "ass".to_string(),
                        language: Some("jpn".to_string()),
                        label: Some("Signs".to_string()),
                    },
                ],
                ..SourceMetadata::default()
            },
        );
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.external_subtitle_tracks = vec![
                crate::settings::ExternalSubtitleTrack {
                    path: "/tmp/english-selectable.srt".to_string(),
                    language: Some("eng".to_string()),
                    title: Some("English".to_string()),
                    is_default: true,
                    is_forced: false,
                },
                crate::settings::ExternalSubtitleTrack {
                    path: "/tmp/signs-and-songs.ass".to_string(),
                    language: Some("eng".to_string()),
                    title: Some("Signs & songs".to_string()),
                    is_default: false,
                    is_forced: true,
                },
            ];
            file.config.subtitle_burn_path = Some("/tmp/dialogue-final.srt".to_string());
            file.config.subtitle_font_name = Some("Arial".to_string());
            file.config.subtitle_font_size = Some("24".to_string());
            file.config.subtitle_font_color = Some("#ffd166".to_string());
            file.config.subtitle_outline_color = Some("#1d3557".to_string());
            file.config.subtitle_position = Some("bottom".to_string());
            file.config.selected_subtitle_tracks = vec![2];
        }
        self.subtitle_ui.external_track_index = Some(0);
    }
    pub(super) fn apply_settings_subtitles_popover_fixture(&mut self) {
        self.apply_settings_subtitles_fixture();
        self.subtitle_ui.mode = SettingsSubtitleMode::BurnIn;
        self.subtitle_ui.popover = Some(SettingsSubtitlePopover::FontColor);
        self.subtitle_ui.rendered_popover = Some(SettingsSubtitlePopover::FontColor);
        self.subtitle_ui.font_color_draft = "#FFD166".to_string();
        self.subtitle_ui.font_color_hsv_draft = inspector::hex_to_subtitle_hsv("#ffd166");
    }
    pub(super) fn apply_settings_presets_fixture(&mut self) {
        self.apply_preview_ready_fixture();
        self.settings_ui.active_tab = SettingsTab::Presets;
        self.settings_ui.preset_name_draft = "Client Review MP4".to_string();
        self.presets.push(PresetDefinition::custom(
            "custom-review".to_string(),
            "Client Review MP4".to_string(),
            ConversionConfig {
                video_bitrate_mode: "bitrate".to_string(),
                video_bitrate: "7500".to_string(),
                audio_bitrate: "192".to_string(),
                audio_channels: "stereo".to_string(),
                resolution: "1080p".to_string(),
                preset: "fast".to_string(),
                ..ConversionConfig::default()
            },
        ));
    }

    fn seed_audio_source_fixture(&mut self) {
        self.active_view = ActiveView::Workspace;
        self.file_queue.add_file(FileItem::from_path(
            "fixture-audio",
            "/tmp/source_mix.wav",
            96_468_480,
        ));
        self.source_metadata.mark_ready(
            "fixture-audio",
            SourceMetadata {
                media_kind: Some(SourceKind::Audio),
                duration: Some("184.250000".to_string()),
                bitrate: Some("1536000".to_string()),
                audio_codec: Some("pcm_s16le".to_string()),
                audio_tracks: vec![
                    crate::settings::AudioTrack {
                        index: 0,
                        codec: "pcm_s16le".to_string(),
                        codec_tag: None,
                        channels: Some("2".to_string()),
                        channel_layout: Some("stereo".to_string()),
                        language: Some("eng".to_string()),
                        metadata_title: Some("Main mix".to_string()),
                        is_default: true,
                        label: Some("Main mix".to_string()),
                        bitrate_kbps: Some(1536.0),
                        sample_rate: Some("48000".to_string()),
                    },
                    crate::settings::AudioTrack {
                        index: 1,
                        codec: "aac".to_string(),
                        codec_tag: None,
                        channels: Some("2".to_string()),
                        channel_layout: Some("stereo".to_string()),
                        language: Some("eng".to_string()),
                        metadata_title: Some("Reference".to_string()),
                        is_default: false,
                        label: Some("Reference".to_string()),
                        bitrate_kbps: Some(192.0),
                        sample_rate: Some("48000".to_string()),
                    },
                ],
                tags: Some(SourceTags {
                    title: Some("Source Mix".to_string()),
                    artist: Some("Frame Audio".to_string()),
                    album: None,
                    genre: None,
                    date: Some("2026".to_string()),
                    comment: Some("Stereo master".to_string()),
                }),
                ..SourceMetadata::default()
            },
        );
        if let Some(file) = self.file_queue.selected_file_mut() {
            file.config.container = "mp3".to_string();
            file.config.audio_codec = "mp3".to_string();
        }
    }

    fn seed_image_source_fixture(&mut self) {
        self.active_view = ActiveView::Workspace;
        self.file_queue.add_file(FileItem::from_path(
            "fixture-image",
            "/tmp/source_frame.png",
            8_388_608,
        ));
        self.source_metadata.mark_ready(
            "fixture-image",
            SourceMetadata {
                media_kind: Some(SourceKind::Image),
                video_codec: Some("png".to_string()),
                resolution: Some("4096x2160".to_string()),
                width: Some(4096),
                height: Some(2160),
                pixel_format: Some("rgba".to_string()),
                color_space: Some("bt709".to_string()),
                color_range: Some("pc".to_string()),
                ..SourceMetadata::default()
            },
        );
    }
}

fn update_available_fixture_asset(asset_key: PlatformAssetKey) -> UpdateAsset {
    let file_name = match asset_key {
        PlatformAssetKey::MacosAarch64 | PlatformAssetKey::MacosX8664 => "Frame-fixture.app.zip",
        PlatformAssetKey::WindowsX8664 => "Frame-fixture.exe",
        PlatformAssetKey::LinuxX8664 | PlatformAssetKey::LinuxAarch64 => {
            "frame-fixture-linux.tar.gz"
        }
    };

    UpdateAsset {
        target_triple: asset_key.target_triple().to_string(),
        kind: asset_key.asset_kind(),
        file_name: file_name.to_string(),
        url: format!("https://example.com/{file_name}"),
        size_bytes: 1,
        sha256: "0".repeat(64),
        installer_args: Vec::new(),
    }
}
