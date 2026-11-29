use std::{
    env,
    ffi::OsStr,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use frame_core::{
    args::{build_ffmpeg_args, validate_task_input},
    filters::{VisualFilterContext, VisualFilterProfile, build_visual_filter_chain_with_context},
    preview::{
        PreviewAudioFfmpegOptions, PreviewFfmpegOptions, build_ffmpeg_preview_args,
        build_ffmpeg_preview_audio_args,
    },
    probe::{ffprobe_json_args, parse_ffprobe_stdout},
    types::{
        ConversionConfig, CropConfig, ExternalSubtitleTrack, MetadataConfig, MetadataMode,
        OverlayConfig, ProbeMetadata,
    },
};

type TestResult<T = ()> = Result<T, String>;

#[path = "media_integration/adpcm.rs"]
mod adpcm;
#[path = "media_integration/audio_titles.rs"]
mod audio_titles;
#[path = "media_integration/cadence_clock.rs"]
mod cadence_clock;
#[path = "media_integration/decode_recovery.rs"]
mod decode_recovery;
#[path = "media_integration/effects.rs"]
mod effects;
#[path = "media_integration/gif_frames.rs"]
mod gif_frames;
#[path = "media_integration/jxl.rs"]
mod jxl;
#[path = "media_integration/mixed_modes.rs"]
mod mixed_modes;
#[path = "media_integration/overlay_depth.rs"]
mod overlay_depth;
#[path = "media_integration/registry.rs"]
mod registry;
#[path = "media_integration/sample_rates.rs"]
mod sample_rates;
#[path = "media_integration/subtitle_trim.rs"]
mod subtitle_trim;
#[path = "media_integration/tiff.rs"]
mod tiff;
#[path = "media_integration/time_grammar.rs"]
mod time_grammar;

#[derive(Clone, Debug)]
struct Toolchain {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    worker: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug)]
struct Rgb {
    red: u8,
    green: u8,
    blue: u8,
}

#[derive(Debug)]
struct RgbFrame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

#[derive(Debug)]
struct Sandbox {
    root: PathBuf,
    keep: bool,
}

impl Toolchain {
    fn discover() -> TestResult<Self> {
        Self::discover_tools(true)
    }

    fn discover_tools(require_worker: bool) -> TestResult<Self> {
        let ffmpeg = discover_tool("ffmpeg", "FRAME_TEST_FFMPEG")?;
        let ffprobe = discover_tool("ffprobe", "FRAME_TEST_FFPROBE")?;
        if !require_worker {
            return Ok(Self {
                ffmpeg,
                ffprobe,
                worker: None,
            });
        }
        let worker = match env::var_os("FRAME_TEST_MEDIA_WORKER") {
            Some(path) => PathBuf::from(path),
            None => env::current_exe()
                .map_err(|e| e.to_string())?
                .parent()
                .and_then(Path::parent)
                .ok_or("test binary has no profile directory")?
                .join(format!("frame-media{}", env::consts::EXE_SUFFIX)),
        };
        if !worker.is_file() {
            return Err(format!(
                "Build frame-media first or set FRAME_TEST_MEDIA_WORKER (looked for {})",
                worker.display()
            ));
        }
        Ok(Self {
            ffmpeg,
            ffprobe,
            worker: Some(worker),
        })
    }

    fn native(&self, operation: &str, args: &[String]) -> TestResult<Vec<u8>> {
        let mut request = Vec::with_capacity(args.len() + 1);
        request.push(operation.to_string());
        request.extend_from_slice(args);
        run_tool_output(
            self.worker
                .as_ref()
                .ok_or("No native worker for a historical CLI comparison")?,
            &request,
        )
    }
}

impl Rgb {
    const BLACK: Self = Self::new(0, 0, 0);
    const BLUE: Self = Self::new(0, 0, 255);
    const GREEN: Self = Self::new(0, 255, 0);
    const RED: Self = Self::new(255, 0, 0);
    const YELLOW: Self = Self::new(255, 255, 0);

    const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }
}

impl RgbFrame {
    fn pixel(&self, x: u32, y: u32) -> TestResult<Rgb> {
        if x >= self.width || y >= self.height {
            return Err(format!(
                "pixel coordinate {x},{y} is outside {}x{} frame",
                self.width, self.height
            ));
        }

        let offset = usize::try_from((y * self.width + x) * 3)
            .map_err(|error| format!("pixel offset overflow: {error}"))?;
        Ok(Rgb {
            red: self.pixels[offset],
            green: self.pixels[offset + 1],
            blue: self.pixels[offset + 2],
        })
    }
}

impl Sandbox {
    fn new(name: &str) -> TestResult<Self> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| format!("system clock is before unix epoch: {error}"))?
            .as_nanos();
        let root = env::temp_dir().join(format!(
            "frame-media-test-{}-{}-{now}",
            std::process::id(),
            sanitize_name(name)
        ));
        fs::create_dir_all(&root)
            .map_err(|error| format!("failed to create {}: {error}", root.display()))?;
        Ok(Self {
            root,
            keep: env::var_os("FRAME_KEEP_MEDIA_TESTS").is_some(),
        })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if self.keep {
            eprintln!("keeping media test artifacts in {}", self.root.display());
            return;
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_reencode_matrix_should_write_packets_streams_and_service_metadata() -> TestResult
{
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_reencode_matrix")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 1.0, 160, 90)?;

    for (container, video_codec, audio_codec, packet_size) in [
        ("m2t", "mpeg2video", "mp2", 188_u16),
        ("mts", "libx264", "ac3", 192_u16),
        ("m2ts", "libx264", "ac3", 192_u16),
    ] {
        let output = sandbox.path(&format!("reencoded.{container}"));
        let mut config = video_config(container, video_codec, audio_codec);
        config.video_bitrate_mode = "bitrate".to_string();
        config.video_bitrate = "2500".to_string();
        config.audio_bitrate = "192".to_string();
        config.metadata.mode = MetadataMode::Replace;
        config.metadata.service_name = Some(format!("Frame {container}"));
        config.metadata.service_provider = Some("Frame Integration".to_string());
        convert(&tools, &input, &output, &config)?;

        let metadata = probe_media(&tools, &output)?;
        let transport = metadata
            .transport_stream
            .ok_or_else(|| format!("{container} did not probe as a transport stream"))?;
        assert_eq!(transport.packet_size, Some(packet_size));
        assert_eq!(
            transport.service_name.as_deref(),
            Some(format!("Frame {container}").as_str())
        );
        assert_eq!(
            transport.service_provider.as_deref(),
            Some("Frame Integration")
        );
        assert_eq!(metadata.subtitle_tracks.len(), 0);
        let file_size = fs::metadata(&output)
            .map_err(|error| format!("failed to stat {}: {error}", output.display()))?
            .len();
        assert_eq!(file_size % u64::from(packet_size), 0);
        decode_media(&tools, &output)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_audio_encoder_matrix_should_write_standard_stream_types() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_audio_encoder_matrix")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.5, 160, 90)?;

    for (container, audio_encoder, expected_codec) in [
        ("m2t", "mp2", "mp2"),
        ("m2t", "aac", "aac"),
        ("m2t", "ac3", "ac3"),
        ("m2t", "mp3", "mp3"),
        ("m2t", "libopus", "opus"),
        ("m2ts", "ac3", "ac3"),
        ("m2ts", "pcm_bluray", "pcm_bluray"),
    ] {
        let capability_encoder = if audio_encoder == "mp3" {
            "libmp3lame"
        } else {
            audio_encoder
        };
        if !encoder_available(&tools, capability_encoder)? {
            eprintln!("skipping unavailable encoder {audio_encoder}");
            continue;
        }
        let output = sandbox.path(&format!("audio-{audio_encoder}.{container}"));
        let mut config = video_config(container, "libx264", audio_encoder);
        config.selected_audio_tracks = vec![1];
        config.video_bitrate_mode = "bitrate".to_string();
        config.video_bitrate = "1500".to_string();
        config.audio_bitrate = "192".to_string();
        convert(&tools, &input, &output, &config)?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata.audio_codec.as_deref(),
            Some(expected_codec),
            "unexpected audio codec for {audio_encoder} in {container}"
        );
        decode_media(&tools, &output)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_video_encoder_matrix_should_write_standard_stream_types() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_video_encoder_matrix")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.25, 160, 90)?;

    for (container, video_encoder, expected_codec, audio_encoder) in [
        ("m2t", "mpeg2video", "mpeg2video", "mp2"),
        ("m2t", "libx264", "h264", "aac"),
        ("m2t", "libx265", "hevc", "aac"),
        ("m2ts", "mpeg2video", "mpeg2video", "ac3"),
        ("m2ts", "libx264", "h264", "ac3"),
        ("m2ts", "libx265", "hevc", "ac3"),
    ] {
        if !encoder_available(&tools, video_encoder)? {
            eprintln!("skipping unavailable encoder {video_encoder}");
            continue;
        }
        let output = sandbox.path(&format!("video-{video_encoder}.{container}"));
        let mut config = video_config(container, video_encoder, audio_encoder);
        config.audio_bitrate = "192".to_string();
        if video_encoder == "mpeg2video" {
            config.video_bitrate_mode = "bitrate".to_string();
            config.video_bitrate = "2500".to_string();
        }
        convert(&tools, &input, &output, &config)?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata.video_codec.as_deref(),
            Some(expected_codec),
            "unexpected video codec for {video_encoder} in {container}"
        );
        decode_media(&tools, &output)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_copy_should_preserve_compatible_video_and_audio() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_copy")?;
    let standard_input = sandbox.path("h264-aac.mp4");
    generate_h264_aac_source(&tools, &standard_input, 1.0, 160, 90)?;

    let m2t_output = sandbox.path("copied.m2t");
    let mut m2t_config = video_config("m2t", "libx264", "aac");
    m2t_config.processing_mode = "copy".to_string();
    m2t_config.selected_audio_tracks = vec![1];
    convert(&tools, &standard_input, &m2t_output, &m2t_config)?;
    let m2t_metadata = probe_media(&tools, &m2t_output)?;
    assert_eq!(m2t_metadata.video_codec.as_deref(), Some("h264"));
    assert_eq!(m2t_metadata.audio_codec.as_deref(), Some("aac"));
    assert_eq!(
        m2t_metadata.transport_stream.unwrap().packet_size,
        Some(188)
    );

    let bluray_input = sandbox.path("h264-ac3.mkv");
    generate_h264_ac3_source(&tools, &bluray_input)?;
    for container in ["mts", "m2ts"] {
        let output = sandbox.path(&format!("copied.{container}"));
        let mut config = video_config(container, "libx264", "ac3");
        config.processing_mode = "copy".to_string();
        config.selected_audio_tracks = vec![1];
        convert(&tools, &bluray_input, &output, &config)?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(metadata.video_codec.as_deref(), Some("h264"));
        assert_eq!(metadata.audio_codec.as_deref(), Some("ac3"));
        assert_eq!(metadata.transport_stream.unwrap().packet_size, Some(192));
        decode_media(&tools, &output)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_metadata_modes_should_round_trip_program_tags() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_metadata_modes")?;
    let input = sandbox.path("source.mp4");
    let tagged_source = sandbox.path("tagged-source.m2t");
    generate_h264_aac_source(&tools, &input, 1.0, 160, 90)?;

    let mut source_config = video_config("m2t", "mpeg2video", "mp2");
    source_config.video_bitrate_mode = "bitrate".to_string();
    source_config.video_bitrate = "2500".to_string();
    source_config.audio_bitrate = "192".to_string();
    source_config.metadata.mode = MetadataMode::Replace;
    source_config.metadata.service_name = Some("Original Service".to_string());
    source_config.metadata.service_provider = Some("Original Provider".to_string());
    convert(&tools, &input, &tagged_source, &source_config)?;

    for (mode, expected_name, expected_provider) in [
        (
            MetadataMode::Preserve,
            "Original Service",
            "Original Provider",
        ),
        (MetadataMode::Clean, "Service01", "Frame"),
        (MetadataMode::Replace, "Replacement", "Replacement Provider"),
    ] {
        let output = sandbox.path(&format!(
            "metadata-{}.m2t",
            match mode {
                MetadataMode::Preserve => "preserve",
                MetadataMode::Clean => "clean",
                MetadataMode::Replace => "replace",
            }
        ));
        let mut config = video_config("m2t", "mpeg2video", "mp2");
        config.processing_mode = "copy".to_string();
        config.metadata.mode = mode.clone();
        if mode == MetadataMode::Replace {
            config.metadata.service_name = Some("Replacement".to_string());
            config.metadata.service_provider = Some("Replacement Provider".to_string());
        }
        convert(&tools, &tagged_source, &output, &config)?;
        let transport = probe_media(&tools, &output)?
            .transport_stream
            .ok_or_else(|| "metadata output did not expose program tags".to_string())?;
        assert_eq!(transport.service_name.as_deref(), Some(expected_name));
        assert_eq!(
            transport.service_provider.as_deref(),
            Some(expected_provider)
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_burn_in_should_support_srt_ass_and_vtt_for_every_suffix() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_burn_in")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 1.0, 160, 90)?;
    let subtitle_cases = [
        ("srt", "1\n00:00:00,000 --> 00:00:00,900\nFrame SRT\n"),
        ("vtt", "WEBVTT\n\n00:00.000 --> 00:00.900\nFrame VTT\n"),
        (
            "ass",
            "[Script Info]\nScriptType: v4.00+\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.00,0:00:00.90,Default,,0,0,0,,Frame ASS\n",
        ),
    ];
    for (extension, contents) in subtitle_cases {
        let subtitle = sandbox.path(&format!("captions.{extension}"));
        fs::write(&subtitle, contents)
            .map_err(|error| format!("failed to write {}: {error}", subtitle.display()))?;
        for container in ["m2t", "mts", "m2ts"] {
            let output = sandbox.path(&format!("burned-{extension}.{container}"));
            let mut config = video_config(
                container,
                if container == "m2t" {
                    "mpeg2video"
                } else {
                    "libx264"
                },
                if container == "m2t" { "mp2" } else { "ac3" },
            );
            config.video_bitrate_mode = "bitrate".to_string();
            config.video_bitrate = "2500".to_string();
            config.audio_bitrate = "192".to_string();
            config.subtitle_burn_path = Some(path_arg(&subtitle));
            convert(&tools, &input, &output, &config)?;
            let metadata = probe_media(&tools, &output)?;
            assert!(metadata.video_codec.is_some());
            assert!(metadata.subtitle_tracks.is_empty());
            decode_media(&tools, &output)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn transport_stream_combined_processing_graph_should_preserve_existing_features() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("transport_stream_combined_graph")?;
    let input = sandbox.path("source.mp4");
    let overlay = sandbox.path("overlay.ppm");
    let subtitle = sandbox.path("burn.srt");
    generate_h264_aac_source(&tools, &input, 1.0, 160, 90)?;
    write_solid_ppm(&overlay, 24, 16, Rgb::RED)?;
    write_srt(&subtitle)?;

    for container in ["m2t", "m2ts"] {
        let output = sandbox.path(&format!("combined.{container}"));
        let mut config = video_config(
            container,
            if container == "m2t" {
                "mpeg2video"
            } else {
                "libx264"
            },
            if container == "m2t" { "mp2" } else { "ac3" },
        );
        config.video_bitrate_mode = "bitrate".to_string();
        config.video_bitrate = "2500".to_string();
        config.audio_bitrate = "192".to_string();
        config.start_time = Some("00:00:00.100".to_string());
        config.end_time = Some("00:00:00.800".to_string());
        config.crop = Some(CropConfig {
            enabled: true,
            x: 8.0,
            y: 4.0,
            width: 144.0,
            height: 80.0,
            source_width: Some(160.0),
            source_height: Some(90.0),
            aspect_ratio: None,
        });
        config.resolution = "custom".to_string();
        config.custom_width = Some("128".to_string());
        config.custom_height = Some("72".to_string());
        config.rotation = "180".to_string();
        config.flip_horizontal = true;
        config.video_filters.color.brightness = frame_core::types::FilterValue {
            enabled: true,
            value: 5,
        };
        config.video_filters.sharpen = frame_core::types::FilterValue {
            enabled: true,
            value: 15,
        };
        config.audio_filters.bass = frame_core::types::FilterValue {
            enabled: true,
            value: 2,
        };
        config.audio_filters.limiter = frame_core::types::FilterValue {
            enabled: true,
            value: -1,
        };
        config.overlay = Some(OverlayConfig {
            enabled: true,
            path: path_arg(&overlay),
            x: 0.5,
            y: 0.5,
            width: 0.2,
            opacity: 0.75,
            anchor: "center".to_string(),
        });
        config.subtitle_burn_path = Some(path_arg(&subtitle));
        config.subtitle_font_size = Some("18".to_string());
        config.subtitle_position = Some("bottom".to_string());

        convert(&tools, &input, &output, &config)?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!((metadata.width, metadata.height), (Some(128), Some(72)));
        let duration = duration_seconds(&metadata)?;
        assert!((0.4..=1.0).contains(&duration));
        decode_media(&tools, &output)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe fixture tools; run with --ignored"]
fn pgs_sidecar_should_copy_to_m2ts_and_transcode_to_dvb_for_m2t() -> TestResult {
    // A synthetic 8x8 white bitmap followed by a clear display set at one second.
    let pgs_fixture = env::var_os("FRAME_TEST_PGS_FIXTURE").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/caption.sup"),
        PathBuf::from,
    );
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("pgs_transport_stream")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 2.0, 160, 90)?;

    for (container, expected_codec) in [("m2t", "dvb_subtitle"), ("m2ts", "hdmv_pgs_subtitle")] {
        let output = sandbox.path(&format!("subtitled.{container}"));
        let mut config = video_config(
            container,
            if container == "m2t" {
                "mpeg2video"
            } else {
                "libx264"
            },
            if container == "m2t" { "mp2" } else { "ac3" },
        );
        config.video_bitrate_mode = "bitrate".to_string();
        config.video_bitrate = "2500".to_string();
        config.audio_bitrate = "192".to_string();
        config.external_subtitle_tracks = vec![ExternalSubtitleTrack {
            path: path_arg(&pgs_fixture),
            language: (container == "m2t").then(|| "eng".to_string()),
            ..ExternalSubtitleTrack::default()
        }];
        convert(&tools, &input, &output, &config)?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(metadata.subtitle_tracks.len(), 1);
        assert_eq!(metadata.subtitle_tracks[0].codec, expected_codec);
        assert_eq!(
            metadata.subtitle_tracks[0].language.as_deref(),
            (container == "m2t").then_some("eng")
        );
    }

    let pgs_source = sandbox.path("embedded-pgs.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &path_arg(&input),
            "-i",
            &path_arg(&pgs_fixture),
            "-map",
            "0:v:0",
            "-map",
            "0:a:0",
            "-map",
            "1:s:0",
            "-c",
            "copy",
            "-metadata:s:s:0",
            "language=eng",
            "-y",
            &path_arg(&pgs_source),
        ]),
    )?;
    let subtitle_index = probe_media(&tools, &pgs_source)?
        .subtitle_tracks
        .first()
        .map(|track| track.index)
        .ok_or_else(|| "generated PGS source has no subtitle stream".to_string())?;

    let dvb_output = sandbox.path("mixed-copy-pgs-to-dvb.m2t");
    let mut dvb_config = video_config("m2t", "libx264", "aac");
    dvb_config.processing_mode = "copy".to_string();
    dvb_config.selected_audio_tracks = vec![1];
    dvb_config.selected_subtitle_tracks = vec![subtitle_index];
    convert(&tools, &pgs_source, &dvb_output, &dvb_config)?;
    let dvb_probe = probe_media(&tools, &dvb_output)?;
    assert_eq!(dvb_probe.video_codec.as_deref(), Some("h264"));
    assert_eq!(dvb_probe.audio_codec.as_deref(), Some("aac"));
    assert_eq!(dvb_probe.subtitle_tracks[0].codec, "dvb_subtitle");
    assert_eq!(
        dvb_probe.subtitle_tracks[0].language.as_deref(),
        Some("eng")
    );

    let pgs_output = sandbox.path("mixed-reencode-pgs-copy.m2ts");
    let mut pgs_config = video_config("m2ts", "libx264", "ac3");
    pgs_config.selected_audio_tracks = vec![1];
    pgs_config.selected_subtitle_tracks = vec![subtitle_index];
    pgs_config.audio_bitrate = "192".to_string();
    convert(&tools, &pgs_source, &pgs_output, &pgs_config)?;
    let pgs_probe = probe_media(&tools, &pgs_output)?;
    assert_eq!(pgs_probe.video_codec.as_deref(), Some("h264"));
    assert_eq!(pgs_probe.audio_codec.as_deref(), Some("ac3"));
    assert_eq!(pgs_probe.subtitle_tracks[0].codec, "hdmv_pgs_subtitle");
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn h264_mp4_reencode_should_write_h264_video_and_aac_audio() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("h264_mp4_reencode")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("output.mp4");

    generate_h264_aac_source(&tools, &input, 1.0, 64, 48)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.selected_audio_tracks = vec![1];
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("h264"));
    assert_eq!(metadata.audio_codec.as_deref(), Some("aac"));
    assert_eq!(metadata.width, Some(64));
    assert_eq!(metadata.height, Some(48));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn hevc_mkv_reencode_should_write_hevc_video() -> TestResult {
    assert_hevc_mkv_reencode(false)
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn hevc_mkv_vflip_reencode_should_write_hevc_video() -> TestResult {
    assert_hevc_mkv_reencode(true)
}

fn assert_hevc_mkv_reencode(flip_vertical: bool) -> TestResult {
    let historical = env::var_os("FRAME_TEST_HISTORICAL_HEVC").is_some();
    let tools = Toolchain::discover_tools(!historical)?;
    let sandbox = Sandbox::new("hevc_mkv_reencode")?;
    let input = sandbox.path("source.mp4");

    // Runtime comparisons must use identical bytes, independent of the muxer version.
    if let Some(source) = env::var_os("FRAME_TEST_HEVC_SOURCE") {
        fs::copy(&source, &input)
            .map_err(|error| format!("failed to copy HEVC comparison source: {error}"))?;
    } else {
        generate_h264_aac_source(&tools, &input, 0.5, 48, 32)?;
    }
    let output = sandbox.path(&format!("output-vflip-{flip_vertical}.mkv"));
    let mut config = video_config("mkv", "libx265", "aac");
    config.flip_vertical = flip_vertical;
    if historical {
        let metadata = probe_media(&tools, &input)?;
        let args = build_ffmpeg_args(&path_arg(&input), &path_arg(&output), &config, &metadata)
            .map_err(|error| error.to_string())?;
        run_tool(&tools.ffmpeg, &args)?;
    } else {
        convert(&tools, &input, &output, &config)?;
    }

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("hevc"));
    assert_eq!(metadata.width, Some(48));
    assert_eq!(metadata.height, Some(32));
    decode_media(&tools, &output)?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn hevc_mp4_mov_reencode_should_write_hvc1_video_and_aac_audio() -> TestResult {
    assert_hevc_mp4_mov_tags("libx265")
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "requires macOS HEVC VideoToolbox hardware and FFmpeg/FFprobe; run with --ignored"]
fn hevc_videotoolbox_mp4_mov_reencode_should_write_hvc1_video_and_aac_audio() -> TestResult {
    assert_hevc_mp4_mov_tags("hevc_videotoolbox")
}

fn assert_hevc_mp4_mov_tags(encoder: &str) -> TestResult {
    let tools = Toolchain::discover()?;
    if encoder.ends_with("_videotoolbox") && !registry::hardware_encoder_available(&tools, encoder)?
    {
        return Ok(());
    }
    let sandbox = Sandbox::new(&format!("hevc_mp4_mov_{encoder}"))?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 1.0, 640, 360)?;

    for container in ["mp4", "mov"] {
        for pixel_format in ["yuv420p", "yuv420p10le"] {
            let output = sandbox.path(&format!("output-{pixel_format}.{container}"));
            let mut config = video_config(container, encoder, "aac");
            if encoder.ends_with("_videotoolbox") {
                config.video_bitrate_mode = "bitrate".into();
            }
            config.selected_audio_tracks = vec![1];
            config.pixel_format = pixel_format.to_string();
            convert(&tools, &input, &output, &config)?;

            let metadata = probe_media(&tools, &output)?;
            assert_eq!(metadata.video_codec.as_deref(), Some("hevc"));
            assert_eq!(metadata.audio_codec.as_deref(), Some("aac"));
            assert_eq!(metadata.pixel_format.as_deref(), Some(pixel_format));
            assert_eq!(metadata.width, Some(640));
            assert_eq!(metadata.height, Some(360));
            let tag = run_tool_output(
                &tools.ffprobe,
                &args(&[
                    "-v",
                    "error",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=codec_tag_string",
                    "-of",
                    "default=noprint_wrappers=1:nokey=1",
                    &path_arg(&output),
                ]),
            )?;
            let tag = String::from_utf8(tag)
                .map_err(|error| format!("ffprobe video tag was not utf8: {error}"))?;
            assert_eq!(tag.trim(), "hvc1", "{encoder}/{container}/{pixel_format}");
            decode_media(&tools, &output)?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn vp9_webm_reencode_should_write_vp9_video_and_opus_audio() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("vp9_webm_reencode")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("output.webm");

    generate_h264_aac_source(&tools, &input, 0.5, 48, 32)?;
    let mut config = video_config("webm", "vp9", "libopus");
    config.selected_audio_tracks = vec![1];
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("vp9"));
    assert_eq!(metadata.audio_codec.as_deref(), Some("opus"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn svt_av1_mp4_reencode_should_accept_frame_preset_and_write_av1_video() -> TestResult {
    let tools = Toolchain::discover()?;
    if !encoder_available(&tools, "libsvtav1")? {
        eprintln!("skipping libsvtav1 media integration test: encoder is unavailable");
        return Ok(());
    }

    let sandbox = Sandbox::new("svt_av1_mp4_reencode")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("output.mp4");

    generate_h264_aac_source(&tools, &input, 0.25, 32, 24)?;
    let mut config = video_config("mp4", "libsvtav1", "aac");
    config.preset = "ultrafast".to_string();
    config.crf = 38;
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("av1"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn prores_mov_reencode_should_write_prores_422_10bit_video() -> TestResult {
    let tools = Toolchain::discover()?;
    if !encoder_available(&tools, "prores")? {
        eprintln!("skipping prores media integration test: encoder is unavailable");
        return Ok(());
    }

    let sandbox = Sandbox::new("prores_mov_reencode")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("output.mov");

    generate_h264_aac_source(&tools, &input, 0.5, 48, 32)?;
    let config = video_config("mov", "prores", "aac");
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("prores"));
    assert_eq!(metadata.pixel_format.as_deref(), Some("yuv422p10le"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn x264_pixel_format_matrix_should_write_requested_formats() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("x264_pixel_format_matrix")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.5, 48, 32)?;

    for pixel_format in ["yuv420p", "yuv422p", "yuv444p", "yuv420p10le"] {
        let output = sandbox.path(&format!("output-{pixel_format}.mp4"));
        let mut config = video_config("mp4", "libx264", "aac");
        config.pixel_format = pixel_format.to_string();
        convert(&tools, &input, &output, &config)
            .map_err(|error| format!("x264 {pixel_format} output failed: {error}"))?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata.pixel_format.as_deref(),
            Some(pixel_format),
            "x264 should write requested {pixel_format} pixel format"
        );
    }

    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn audio_container_matrix_should_write_supported_audio_outputs() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("audio_container_matrix")?;
    let input = sandbox.path("source.wav");
    generate_audio_source(&tools, &input)?;

    for case in [
        ("mp3", "mp3", "mp3"),
        ("m4a", "aac", "aac"),
        ("wav", "pcm_s16le", "pcm_s16le"),
        ("flac", "flac", "flac"),
    ] {
        let output = sandbox.path(&format!("output.{}", case.0));
        let mut config = audio_config(case.0, case.1);
        config.selected_audio_tracks = vec![0];
        convert(&tools, &input, &output, &config)
            .map_err(|error| format!("{} audio output failed: {error}", case.0))?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata.audio_codec.as_deref(),
            Some(case.2),
            "{} should produce {} audio",
            case.0,
            case.2
        );
    }

    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn image_container_matrix_should_write_single_frame_outputs() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("image_container_matrix")?;
    let input = sandbox.path("quadrants.ppm");
    write_quadrant_ppm(&input, 64, 48)?;

    for case in [
        ("png", "png", "png"),
        ("jpg", "mjpeg", "mjpeg"),
        ("webp", "libwebp", "webp"),
        ("bmp", "bmp", "bmp"),
        ("tiff", "tiff", "tiff"),
    ] {
        let output = sandbox.path(&format!("output.{}", case.0));
        let config = image_config(case.0, case.1);
        convert(&tools, &input, &output, &config)
            .map_err(|error| format!("{} image output failed: {error}", case.0))?;
        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata.media_kind, "image",
            "{} should probe as image",
            case.0
        );
        assert_eq!(
            metadata.video_codec.as_deref(),
            Some(case.2),
            "{} should produce {} image codec",
            case.0,
            case.2
        );
    }

    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn gif_output_should_write_palette_gif_video() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("gif_output")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("output.gif");

    generate_h264_aac_source(&tools, &input, 0.75, 48, 32)?;
    let mut config = video_config("gif", "gif", "aac");
    config.fps = "6".to_string();
    config.gif_colors = 32;
    config.gif_dither = "bayer".to_string();
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("gif"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
#[expect(
    clippy::too_many_lines,
    clippy::suboptimal_flops,
    clippy::manual_midpoint,
    reason = "The numerical oracle keeps the documented operation order while checking every plane, range tag, and control combination at both high bit depths."
)]
fn color_lut_should_preserve_high_depth_and_match_plane_values() -> TestResult {
    use frame_core::types::FilterValue;
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("color_lut_depth")?;
    for bits in [10_u32, 16] {
        let maximum = (1_u32 << bits) - 1;
        let samples: Vec<u16> = (0..6144_u32)
            .map(|index| u16::try_from((index * 13) % (maximum + 1)).unwrap())
            .collect();
        let raw = sandbox.path(&format!("gradient-{bits}.raw"));
        fs::write(
            &raw,
            samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect::<Vec<_>>(),
        )
        .map_err(|error| error.to_string())?;
        for range in ["limited", "full"] {
            for gamma_enabled in [false, true] {
                let mut config = video_config("mkv", "libx264", "aac");
                config.video_filters.color.brightness = FilterValue {
                    enabled: true,
                    value: 10,
                };
                config.video_filters.color.contrast = FilterValue {
                    enabled: true,
                    value: 120,
                };
                config.video_filters.color.gamma = FilterValue {
                    enabled: gamma_enabled,
                    value: 130,
                };
                config.video_filters.color.saturation = FilterValue {
                    enabled: gamma_enabled,
                    value: 120,
                };
                let graph = build_visual_filter_chain_with_context(
                    &config,
                    VisualFilterProfile::ExportVideo,
                    VisualFilterContext::new(Some(128), Some(32)),
                )
                .join(",");
                let graph = format!("setparams=range={range},{graph}");
                let pixel_format = format!("yuv420p{bits}le");
                let output = run_tool_output(
                    &tools.ffmpeg,
                    &args(&[
                        "-v",
                        "error",
                        "-f",
                        "rawvideo",
                        "-pixel_format",
                        &pixel_format,
                        "-video_size",
                        "128x32",
                        "-i",
                        &path_arg(&raw),
                        "-vf",
                        &graph,
                        "-frames:v",
                        "1",
                        "-pix_fmt",
                        &pixel_format,
                        "-f",
                        "rawvideo",
                        "-",
                    ]),
                )?;
                assert_eq!(output.len(), samples.len() * 2);
                let values: Vec<u16> = output
                    .chunks_exact(2)
                    .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
                    .collect();
                let max = f64::from(maximum);
                let mut levels = std::collections::HashSet::new();
                for (index, (&source, &actual)) in samples.iter().zip(&values).enumerate() {
                    let source = f64::from(source);
                    let expected = if index < 4096 {
                        levels.insert(actual);
                        let linear = source * 1.2 + max * (0.1 + 0.5 * (1.0 - 1.2));
                        if gamma_enabled {
                            max * (linear / max).clamp(0.0, 1.0).powf(1.0 / 1.3)
                        } else {
                            linear
                        }
                    } else if gamma_enabled {
                        (source - (max + 1.0) / 2.0) * 1.2 + (max + 1.0) / 2.0
                    } else {
                        source
                    }
                    .round()
                    .clamp(0.0, max);
                    assert!(u32::from(actual) <= maximum);
                    assert!(
                        (f64::from(actual) - expected).abs() <= 1.0,
                        "{bits}-bit/{range}/gamma{gamma_enabled}/sample{index}: {actual} vs {expected}"
                    );
                    if index >= 4096 && !gamma_enabled {
                        assert_eq!(actual, samples[index], "untouched chroma must be exact");
                    }
                }
                assert!(
                    levels.len() > 256,
                    "color control narrowed {bits}-bit luma to eight bits"
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn color_lut_should_preserve_neutral_rgba16_and_active_png_alpha() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("color_lut_rgba16")?;
    let raw = sandbox.path("source.rgba64");
    let input = sandbox.path("source.png");
    let pixels: Vec<u8> = (0..2048_u32)
        .flat_map(|pixel| {
            [pixel * 3, pixel * 7, pixel * 11, pixel * 13]
                .into_iter()
                .flat_map(|value| u16::try_from(value % 65_536).unwrap().to_le_bytes())
        })
        .collect();
    fs::write(&raw, &pixels).map_err(|error| error.to_string())?;
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba64le",
            "-video_size",
            "64x32",
            "-i",
            &path_arg(&raw),
            "-frames:v",
            "1",
            &path_arg(&input),
        ]),
    )?;
    for active in [false, true] {
        let mut config = image_config("png", "png");
        config.video_filters.color.brightness.enabled = true;
        config.video_filters.color.contrast.enabled = true;
        config.video_filters.color.gamma.enabled = true;
        config.video_filters.color.saturation.enabled = true;
        if active {
            config.video_filters.color.brightness.value = 10;
            config.video_filters.color.saturation.value = 120;
        }
        let output = sandbox.path(&format!("active-{active}.png"));
        convert(&tools, &input, &output, &config)?;
        let metadata = probe_media(&tools, &output)?;
        assert!(
            metadata
                .pixel_format
                .as_deref()
                .is_some_and(|format| format.starts_with("rgba64"))
        );
        let decoded = run_tool_output(
            &tools.ffmpeg,
            &args(&[
                "-v",
                "error",
                "-i",
                &path_arg(&output),
                "-frames:v",
                "1",
                "-pix_fmt",
                "rgba64le",
                "-f",
                "rawvideo",
                "-",
            ]),
        )?;
        assert_eq!(decoded.len(), pixels.len());
        if active {
            assert!(
                decoded != pixels,
                "active color controls must change the image"
            );
            for (index, (actual, expected)) in decoded
                .chunks_exact(8)
                .zip(pixels.chunks_exact(8))
                .enumerate()
            {
                assert_eq!(&actual[6..8], &expected[6..8], "alpha sample{index}");
            }
        } else {
            assert_bytes_match(&decoded, &pixels, "enabled neutral RGBA16 controls")?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn prores_should_ignore_unused_quality_drafts_and_choose_profile_from_pixels() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("prores_controls")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.25, 64, 48)?;
    for (pixel_format, expected_profile) in [("yuv422p10le", "Standard"), ("yuv444p10le", "4444")] {
        let mut config = video_config("mov", "prores", "aac");
        config.pixel_format = pixel_format.to_string();
        config.video_bitrate_mode = "bitrate".to_string();
        config.video_bitrate = "unused draft".to_string();
        config.preset = "unused draft".to_string();
        let output = sandbox.path(&format!("{pixel_format}.mov"));
        validate_task_input(&path_arg(&input), &config).map_err(|error| error.to_string())?;
        let probe = probe_media(&tools, &input)?;
        let command = build_ffmpeg_args(&path_arg(&input), &path_arg(&output), &config, &probe)
            .map_err(|error| error.to_string())?;
        let result = Command::new(tools.worker.as_ref().ok_or("missing worker")?)
            .arg("convert")
            .args(&command)
            .output()
            .map_err(|error| error.to_string())?;
        let log = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "ProRes encode failed: {log}");
        assert!(
            !log.contains("has not been used") && !log.contains("not used for any stream"),
            "{log}"
        );
        let raw = run_tool_output(
            &tools.ffprobe,
            &args(&[
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name,profile,pix_fmt",
                "-of",
                "json",
                &path_arg(&output),
            ]),
        )?;
        let metadata: serde_json::Value =
            serde_json::from_slice(&raw).map_err(|error| error.to_string())?;
        assert_eq!(metadata["streams"][0]["codec_name"], "prores");
        assert_eq!(metadata["streams"][0]["profile"], expected_profile);
        let pixels = read_rgb_frame(&tools, &output)?;
        assert_eq!((pixels.width, pixels.height), (64, 48));
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn vp9_speed_should_change_encoded_packets() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("vp9_native_speed")?;
    let input = sandbox.path("source.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=24:d=1",
            "-c:v",
            "ffv1",
            &path_arg(&input),
        ]),
    )?;
    let mut hashes = Vec::new();
    for speed in ["0", "5"] {
        let mut config = video_config("webm", "vp9", "libopus");
        config.preset = speed.to_string();
        config.crf = 30;
        let output = sandbox.path(&format!("speed-{speed}.webm"));
        convert(&tools, &input, &output, &config)?;
        let hash = run_tool_output(
            &tools.ffmpeg,
            &args(&[
                "-v",
                "error",
                "-i",
                &path_arg(&output),
                "-map",
                "0:v:0",
                "-c:v",
                "copy",
                "-f",
                "hash",
                "-",
            ]),
        )?;
        assert!(hash.starts_with(b"SHA256="));
        hashes.push(hash);
    }
    assert_ne!(
        hashes[0], hashes[1],
        "native speed must affect encoded video packets"
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
#[expect(
    clippy::too_many_lines,
    reason = "The export and preview matrix shares setup and assertions across container and geometry combinations."
)]
fn odd_custom_and_crop_dimensions_should_match_export_and_preview() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("odd_export_preview_geometry")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.25, 320, 180)?;
    let subsampled = sandbox.path("source-422-10bit.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(&input),
            "-an",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "yuv422p10le",
            "-y",
            &path_arg(&subsampled),
        ]),
    )?;
    for (container, codec) in [("mp4", "libx264"), ("png", "png"), ("gif", "gif")] {
        for operation in ["fixed", "height", "crop", "rotate"] {
            let mut config = video_config(container, codec, "aac");
            let case_input = if operation == "rotate" {
                &subsampled
            } else {
                &input
            };
            let expected = match operation {
                "crop" | "rotate" => {
                    if operation == "rotate" {
                        config.rotation = "90".to_string();
                        if container == "mp4" {
                            config.pixel_format = "yuv420p".to_string();
                        }
                    }
                    config.crop = Some(CropConfig {
                        enabled: true,
                        x: 3.0,
                        y: 3.0,
                        width: 127.0,
                        height: 129.0,
                        source_width: None,
                        source_height: None,
                        aspect_ratio: None,
                    });
                    if container == "mp4" {
                        (128, 130)
                    } else {
                        (127, 129)
                    }
                }
                _ => {
                    config.resolution = "custom".to_string();
                    config.custom_width =
                        Some(if operation == "fixed" { "127" } else { "-1" }.to_string());
                    config.custom_height = Some("129".to_string());
                    match (container, operation) {
                        ("mp4", "fixed") => (128, 130),
                        ("mp4", _) => (230, 130),
                        (_, "fixed") => (127, 129),
                        _ => (229, 129),
                    }
                }
            };
            let output = sandbox.path(&format!("{operation}.{container}"));
            convert(&tools, case_input, &output, &config)?;
            let actual = probe_media(&tools, &output)?;
            assert_eq!(
                actual.width.zip(actual.height),
                Some(expected),
                "{container}/{operation}"
            );
            assert_eq!(
                frame_core::dimensions::output_dimensions(&config, 320, 180, None,),
                Some(expected)
            );
            let plan = build_ffmpeg_preview_args(
                &path_arg(case_input),
                &config,
                &PreviewFfmpegOptions {
                    start_seconds: 0.0,
                    end_seconds: None,
                    source_duration_seconds: None,
                    source_width: Some(320),
                    source_height: Some(180),
                    source_is_palette: false,
                    source_sample_aspect_ratio: None,
                    source_clock: frame_core::source_timing::ResolvedSourceClock::Unknown,
                    preview_burn_clock: None,
                    max_width: 320,
                    max_height: 180,
                    fps: 12,
                    realtime: false,
                    precise_seek: true,
                    source_is_image: false,
                },
            )
            .map_err(|error| error.to_string())?;
            assert_eq!(
                (plan.width, plan.height),
                expected,
                "preview {container}/{operation}"
            );
            let mut preview_args = plan.args;
            let output_index = preview_args.len() - 1;
            preview_args.splice(
                output_index..output_index,
                ["-frames:v".to_string(), "1".to_string()],
            );
            let pixels = tools.native("preview", &preview_args)?;
            assert_eq!(
                pixels.len(),
                plan.frame_bytes,
                "preview {container}/{operation}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
#[expect(
    clippy::too_many_lines,
    reason = "The plane oracle covers crop and both custom padding boundaries without lossy encode comparisons."
)]
fn exact_padding_should_preserve_subsampled_edges_depth_and_frame_count() -> TestResult {
    let tools = Toolchain::discover()?;
    for (pixel_format, sub_y) in [("yuv420p10le", 2_usize), ("yuv422p16le", 1)] {
        let source = format!(
            "nullsrc=s=320x178:r=4:d=1,format={pixel_format},geq=lum='X*7+Y*11+N*13':cb='X*3+Y*5':cr='X*11+Y*7'"
        );
        for (operation, target, inner, offset) in [
            (
                "crop",
                (128_usize, 130_usize),
                (127_usize, 129_usize),
                (0_usize, 0_usize),
            ),
            ("crop-even", (128, 130), (128, 129), (0, 0)),
            ("crop-edge", (128, 130), (127, 129), (0, 0)),
            ("custom", (128, 130), (127, 71), (0, 29)),
            ("even", (128, 128), (128, 71), (0, 28)),
        ] {
            let mut config = video_config("mp4", "libx264", "aac");
            let reference = if operation.starts_with("crop") {
                config.crop = Some(CropConfig {
                    enabled: true,
                    x: if operation == "crop-edge" { 400.0 } else { 3.0 },
                    y: 5.0,
                    width: f64::from(u32::try_from(inner.0).unwrap()),
                    height: 129.0,
                    source_width: None,
                    source_height: None,
                    aspect_ratio: None,
                });
                "null".to_string()
            } else {
                config.resolution = "custom".to_string();
                config.custom_width =
                    Some(if operation == "custom" { "127" } else { "128" }.to_string());
                config.custom_height =
                    Some(if operation == "custom" { "129" } else { "128" }.to_string());
                config.scaling_algorithm = "nearest".to_string();
                format!("scale={}:{}:flags=neighbor", inner.0, inner.1)
            };
            let graph = build_visual_filter_chain_with_context(
                &config,
                VisualFilterProfile::ExportVideo,
                VisualFilterContext::new(Some(320), Some(178)),
            )
            .join(",");
            let reference_pixels = render_raw_filter(&tools, &source, &reference, pixel_format)?;
            let expected = if operation.starts_with("crop") {
                // A second FFmpeg crop would share the misaligned-byte bug.
                // Slice independently from the original Y/U/V sample planes.
                crop_yuv16_frames(
                    &reference_pixels,
                    (320, 178),
                    (
                        if operation == "crop-edge" { 193 } else { 3 },
                        5,
                        inner.0,
                        inner.1,
                    ),
                    sub_y,
                )?
            } else {
                reference_pixels
            };
            let actual = render_raw_filter(&tools, &source, &graph, pixel_format)?;
            let expected_planes = [
                (inner.0, inner.1),
                (inner.0.div_ceil(2), inner.1.div_ceil(sub_y)),
                (inner.0.div_ceil(2), inner.1.div_ceil(sub_y)),
            ];
            let actual_planes = [
                (target.0, target.1),
                (target.0.div_ceil(2), target.1.div_ceil(sub_y)),
                (target.0.div_ceil(2), target.1.div_ceil(sub_y)),
            ];
            let expected_frame: usize = expected_planes.iter().map(|(w, h)| w * h * 2).sum();
            let actual_frame: usize = actual_planes.iter().map(|(w, h)| w * h * 2).sum();
            assert_eq!(expected.len(), 4 * expected_frame);
            assert_eq!(actual.len(), 4 * actual_frame);
            let levels: std::collections::HashSet<_> = expected[..inner.0 * inner.1 * 2]
                .chunks_exact(2)
                .map(|sample| u16::from_le_bytes([sample[0], sample[1]]))
                .collect();
            assert!(levels.len() > 256, "source must exercise high bit depth");
            for frame in 0..4 {
                let mut expected_plane = frame * expected_frame;
                let mut actual_plane = frame * actual_frame;
                for (plane, (&(w, h), &(aw, ah))) in
                    expected_planes.iter().zip(&actual_planes).enumerate()
                {
                    let (x, y) = if plane == 0 {
                        offset
                    } else {
                        (offset.0.div_ceil(2), offset.1.div_ceil(sub_y))
                    };
                    for row in 0..h {
                        let e = expected_plane + row * w * 2;
                        let a = actual_plane + ((row + y) * aw + x) * 2;
                        assert_bytes_match(
                            &actual[a..a + w * 2],
                            &expected[e..e + w * 2],
                            &format!(
                                "{pixel_format}/{operation}/frame{frame}/plane{plane}/row{row}"
                            ),
                        )?;
                    }
                    expected_plane += w * h * 2;
                    actual_plane += aw * ah * 2;
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn exact_padding_should_preserve_tiny_rgba_pixels_and_alpha() -> TestResult {
    let tools = Toolchain::discover()?;
    for (pixel_format, bytes_per_pixel) in [("rgba", 4_usize), ("rgba64le", 8)] {
        let source =
            format!("testsrc=s=7x7:r=4:d=1,format={pixel_format},colorchannelmixer=aa=0.37");
        for (width, height) in [(1_u16, 1_u16), (1, 3), (3, 3)] {
            let mut config = video_config("mp4", "libx264", "aac");
            config.crop = Some(CropConfig {
                enabled: true,
                x: 1.0,
                y: 1.0,
                width: f64::from(width),
                height: f64::from(height),
                source_width: None,
                source_height: None,
                aspect_ratio: None,
            });
            let graph = build_visual_filter_chain_with_context(
                &config,
                VisualFilterProfile::ExportVideo,
                VisualFilterContext::new(Some(7), Some(7)),
            )
            .join(",");
            let expected = render_raw_filter(
                &tools,
                &source,
                &format!("crop={width}:{height}:1:1:exact=1"),
                pixel_format,
            )?;
            let actual = render_raw_filter(&tools, &source, &graph, pixel_format)?;
            let (width, height) = (usize::from(width), usize::from(height));
            let (out_width, out_height) = (width + width % 2, height + height % 2);
            let expected_frame = width * height * bytes_per_pixel;
            let actual_frame = out_width * out_height * bytes_per_pixel;
            assert_eq!(expected.len(), 4 * expected_frame);
            assert_eq!(actual.len(), 4 * actual_frame);
            for frame in 0..4 {
                for row in 0..height {
                    let e = frame * expected_frame + row * width * bytes_per_pixel;
                    let a = frame * actual_frame + row * out_width * bytes_per_pixel;
                    assert_bytes_match(
                        &actual[a..a + width * bytes_per_pixel],
                        &expected[e..e + width * bytes_per_pixel],
                        "tiny RGBA including alpha",
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn exact_padding_should_preserve_frame_properties_and_timestamps() -> TestResult {
    let tools = Toolchain::discover()?;
    let mut config = video_config("mkv", "libx264", "aac");
    config.crop = Some(CropConfig {
        enabled: true,
        x: 3.0,
        y: 5.0,
        width: 127.0,
        height: 129.0,
        source_width: None,
        source_height: None,
        aspect_ratio: None,
    });
    let graph = build_visual_filter_chain_with_context(
        &config,
        VisualFilterProfile::ExportVideo,
        VisualFilterContext::new(Some(160), Some(144)),
    )
    .join(",");
    // Inspect graph output before an encoder/muxer can normalize timestamps or
    // color range. These properties must survive the internal xstack branch.
    let graph = format!(
        "setsar=3/2,setparams=range=full:color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc,setpts=PTS+5/TB,{graph},showinfo"
    );
    let output = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "info",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x144:r=4:d=4.25,format=yuv420p10le",
            "-vf",
            &graph,
            "-fps_mode",
            "passthrough",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|error| error.to_string())?;
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "frame property probe failed: {log}"
    );
    let frames: Vec<_> = log
        .lines()
        .filter(|line| line.contains("showinfo") && line.contains(" pts_time:"))
        .collect();
    let properties: Vec<_> = log
        .lines()
        .filter(|line| line.contains("showinfo") && line.contains("color_range:"))
        .collect();
    assert_eq!(frames.len(), 17);
    assert_eq!(properties.len(), 17);
    for (index, frame) in frames.iter().enumerate() {
        assert!(
            frame.contains("fmt:yuv420p10le")
                && frame.contains("sar:3/2")
                && frame.contains("s:128x130"),
            "{frame}"
        );
        let timestamp = frame
            .split("pts_time:")
            .nth(1)
            .and_then(|value| value.split_whitespace().next())
            .ok_or("missing frame timestamp")?
            .parse::<f64>()
            .map_err(|error| error.to_string())?;
        let expected = 5.0 + f64::from(u32::try_from(index).unwrap()) / 4.0;
        assert!((timestamp - expected).abs() < 0.000_001);
    }
    for properties in properties {
        assert!(
            properties.contains("color_range:pc")
                && properties.contains("color_primaries:bt2020")
                && properties.contains("color_trc:smpte2084")
                && properties.contains("color_space:bt2020nc"),
            "{properties}"
        );
    }
    Ok(())
}

fn crop_yuv16_frames(
    pixels: &[u8],
    source: (usize, usize),
    crop: (usize, usize, usize, usize),
    sub_y: usize,
) -> TestResult<Vec<u8>> {
    let (x, y, width, height) = crop;
    let planes = [
        (source.0, source.1, x, y, width, height),
        (
            source.0.div_ceil(2),
            source.1.div_ceil(sub_y),
            x / 2,
            y / sub_y,
            width.div_ceil(2),
            height.div_ceil(sub_y),
        ),
        (
            source.0.div_ceil(2),
            source.1.div_ceil(sub_y),
            x / 2,
            y / sub_y,
            width.div_ceil(2),
            height.div_ceil(sub_y),
        ),
    ];
    let frame_bytes: usize = planes.iter().map(|(w, h, ..)| w * h * 2).sum();
    assert_eq!(pixels.len() % frame_bytes, 0);
    let mut result = Vec::new();
    for frame in pixels.chunks_exact(frame_bytes) {
        let mut plane_offset = 0;
        for &(sw, sh, x, y, w, h) in &planes {
            for row in y..y + h {
                let start = plane_offset + (row * sw + x) * 2;
                result.extend_from_slice(
                    frame
                        .get(start..start + w * 2)
                        .ok_or("source plane rectangle exceeds frame")?,
                );
            }
            plane_offset += sw * sh * 2;
        }
    }
    Ok(result)
}

fn render_raw_filter(
    tools: &Toolchain,
    source: &str,
    graph: &str,
    pixel_format: &str,
) -> TestResult<Vec<u8>> {
    run_tool_output(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            source,
            "-vf",
            graph,
            "-pix_fmt",
            pixel_format,
            "-fps_mode",
            "passthrough",
            "-f",
            "rawvideo",
            "pipe:1",
        ]),
    )
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn minimum_gif_palette_should_preserve_transparency_for_every_dither() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("minimum_gif_alpha")?;
    let raw = sandbox.path("source.rgba");
    let input = sandbox.path("source.png");
    let pixels: Vec<u8> = (0..256)
        .flat_map(|pixel| {
            if pixel % 16 < 8 {
                [0, 0, 0, 0]
            } else {
                [255, 0, 0, 255]
            }
        })
        .collect();
    fs::write(&raw, &pixels).map_err(|error| error.to_string())?;
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            "16x16",
            "-i",
            &path_arg(&raw),
            "-frames:v",
            "1",
            "-y",
            &path_arg(&input),
        ]),
    )?;
    for dither in ["none", "bayer", "floyd_steinberg", "sierra2_4a"] {
        let mut config = image_config("gif", "gif");
        config.gif_colors = frame_core::types::MIN_GIF_COLORS;
        config.gif_dither = dither.to_string();
        let output = sandbox.path(&format!("{dither}.gif"));
        convert(&tools, &input, &output, &config)?;
        let decoded = run_tool_output(
            &tools.ffmpeg,
            &args(&[
                "-v",
                "error",
                "-i",
                &path_arg(&output),
                "-frames:v",
                "1",
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "pipe:1",
            ]),
        )?;
        assert_eq!(decoded.len(), pixels.len());
        let alpha: Vec<u8> = decoded.chunks_exact(4).map(|pixel| pixel[3]).collect();
        let expected: Vec<u8> = pixels.chunks_exact(4).map(|pixel| pixel[3]).collect();
        assert_bytes_match(&alpha, &expected, dither)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn odd_yuv420p_reencode_should_pad_to_even_dimensions() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("odd_yuv420p_reencode")?;
    let input = sandbox.path("odd.mov");
    let output = sandbox.path("output.mp4");

    generate_odd_h264_source(&tools, &input)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.pixel_format = "yuv420p".to_string();
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.width, Some(854));
    assert_eq!(metadata.height, Some(480));
    assert_eq!(metadata.pixel_format.as_deref(), Some("yuv420p"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn rotate_90_image_output_should_swap_dimensions_and_move_quadrants() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("rotate_90_image_output")?;
    let input = sandbox.path("quadrants.ppm");
    let output = sandbox.path("rotated.png");

    write_quadrant_ppm(&input, 64, 48)?;
    let mut config = image_config("png", "png");
    config.rotation = "90".to_string();
    convert(&tools, &input, &output, &config)?;

    let frame = read_rgb_frame(&tools, &output)?;
    assert_eq!((frame.width, frame.height), (48, 64));
    assert_color_near(frame.pixel(2, 2)?, Rgb::BLUE, 2, "top-left")?;
    assert_color_near(frame.pixel(frame.width - 3, 2)?, Rgb::RED, 2, "top-right")?;
    assert_color_near(
        frame.pixel(2, frame.height - 3)?,
        Rgb::YELLOW,
        2,
        "bottom-left",
    )?;
    assert_color_near(
        frame.pixel(frame.width - 3, frame.height - 3)?,
        Rgb::GREEN,
        2,
        "bottom-right",
    )?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn flip_horizontal_image_output_should_mirror_quadrants() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("flip_horizontal_image_output")?;
    let input = sandbox.path("quadrants.ppm");
    let output = sandbox.path("flipped.png");

    write_quadrant_ppm(&input, 64, 48)?;
    let mut config = image_config("png", "png");
    config.flip_horizontal = true;
    convert(&tools, &input, &output, &config)?;

    let frame = read_rgb_frame(&tools, &output)?;
    assert_color_near(frame.pixel(2, 2)?, Rgb::GREEN, 2, "top-left")?;
    assert_color_near(frame.pixel(frame.width - 3, 2)?, Rgb::RED, 2, "top-right")?;
    assert_color_near(
        frame.pixel(2, frame.height - 3)?,
        Rgb::YELLOW,
        2,
        "bottom-left",
    )?;
    assert_color_near(
        frame.pixel(frame.width - 3, frame.height - 3)?,
        Rgb::BLUE,
        2,
        "bottom-right",
    )?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn flip_vertical_image_output_should_mirror_quadrants() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("flip_vertical_image_output")?;
    let input = sandbox.path("quadrants.ppm");
    let output = sandbox.path("flipped.png");

    write_quadrant_ppm(&input, 64, 48)?;
    let mut config = image_config("png", "png");
    config.flip_vertical = true;
    convert(&tools, &input, &output, &config)?;

    let frame = read_rgb_frame(&tools, &output)?;
    assert_color_near(frame.pixel(2, 2)?, Rgb::BLUE, 2, "top-left")?;
    assert_color_near(
        frame.pixel(frame.width - 3, 2)?,
        Rgb::YELLOW,
        2,
        "top-right",
    )?;
    assert_color_near(
        frame.pixel(2, frame.height - 3)?,
        Rgb::RED,
        2,
        "bottom-left",
    )?;
    assert_color_near(
        frame.pixel(frame.width - 3, frame.height - 3)?,
        Rgb::GREEN,
        2,
        "bottom-right",
    )?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn crop_image_output_should_emit_selected_region() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("crop_image_output")?;
    let input = sandbox.path("quadrants.ppm");
    let output = sandbox.path("cropped.png");

    write_quadrant_ppm(&input, 64, 48)?;
    let mut config = image_config("png", "png");
    config.crop = Some(CropConfig {
        enabled: true,
        x: 32.0,
        y: 0.0,
        width: 32.0,
        height: 24.0,
        source_width: Some(64.0),
        source_height: Some(48.0),
        aspect_ratio: None,
    });
    convert(&tools, &input, &output, &config)?;

    let frame = read_rgb_frame(&tools, &output)?;
    assert_eq!((frame.width, frame.height), (32, 24));
    assert_color_near(frame.pixel(2, 2)?, Rgb::GREEN, 2, "cropped top-left")?;
    assert_color_near(
        frame.pixel(frame.width - 3, frame.height - 3)?,
        Rgb::GREEN,
        2,
        "cropped bottom-right",
    )?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn overlay_image_output_should_composite_overlay_at_center() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("overlay_image_output")?;
    let input = sandbox.path("base.ppm");
    let overlay = sandbox.path("overlay.ppm");
    let output = sandbox.path("overlayed.png");

    write_solid_ppm(&input, 64, 48, Rgb::BLACK)?;
    write_solid_ppm(&overlay, 16, 16, Rgb::RED)?;
    let mut config = image_config("png", "png");
    config.overlay = Some(OverlayConfig {
        enabled: true,
        path: path_arg(&overlay),
        x: 0.5,
        y: 0.5,
        width: 0.25,
        opacity: 1.0,
        anchor: "center".to_string(),
    });
    convert(&tools, &input, &output, &config)?;

    let frame = read_rgb_frame(&tools, &output)?;
    assert_color_near(
        frame.pixel(frame.width / 2, frame.height / 2)?,
        Rgb::RED,
        2,
        "center",
    )?;
    assert_color_near(frame.pixel(2, 2)?, Rgb::BLACK, 2, "corner")?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn custom_resolution_should_pad_to_requested_canvas() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("custom_resolution")?;
    let input = sandbox.path("quadrants.ppm");
    let output = sandbox.path("scaled.png");

    write_quadrant_ppm(&input, 64, 32)?;
    let mut config = image_config("png", "png");
    config.resolution = "custom".to_string();
    config.custom_width = Some("80".to_string());
    config.custom_height = Some("80".to_string());
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.width, Some(80));
    assert_eq!(metadata.height, Some(80));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn trimmed_reencode_should_shorten_duration() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("trimmed_reencode")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("trimmed.mp4");

    generate_h264_aac_source(&tools, &input, 2.0, 64, 48)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.start_time = Some("00:00:00.250".to_string());
    config.end_time = Some("00:00:00.750".to_string());
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    let duration = duration_seconds(&metadata)?;
    assert!(
        (0.30..=0.80).contains(&duration),
        "trimmed duration should be close to 0.5s, got {duration}"
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn stream_copy_should_preserve_h264_aac_streams() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("stream_copy")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("copied.mp4");

    generate_h264_aac_source(&tools, &input, 1.0, 64, 48)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.processing_mode = "copy".to_string();
    config.selected_audio_tracks = vec![1];
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("h264"));
    assert_eq!(metadata.audio_codec.as_deref(), Some("aac"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn selected_audio_track_should_emit_only_requested_track() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("selected_audio_track")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("selected.mp4");

    generate_two_audio_track_source(&tools, &input)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.selected_audio_tracks = vec![2];
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.audio_tracks.len(), 1);
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn subtitle_stream_should_transcode_to_mov_text_in_mp4() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("subtitle_stream")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("subtitle.srt");
    let output = sandbox.path("subtitled.mp4");

    write_srt(&subtitle)?;
    generate_subtitled_source(&tools, &input, &subtitle)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.selected_subtitle_tracks = vec![2];
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.subtitle_tracks.len(), 1);
    assert_eq!(
        metadata
            .subtitle_tracks
            .first()
            .map(|track| track.codec.as_str()),
        Some("mov_text")
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn audio_parameters_should_follow_each_selected_source_track() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("audio_track_parameters")?;
    let input = sandbox.path("mixed.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=10:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=8000:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:sample_rate=48000:duration=1",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-c:v",
            "libx264",
            "-c:a",
            "mp3",
            "-ar:a:0",
            "8000",
            "-ar:a:1",
            "48000",
            "-ac:a:1",
            "2",
            &path_arg(&input),
        ]),
    )?;
    let metadata = probe_media(&tools, &input)?;
    assert_eq!(
        metadata.audio_tracks[0].sample_rate.as_deref(),
        Some("8000")
    );
    assert_eq!(
        metadata.audio_tracks[1].sample_rate.as_deref(),
        Some("48000")
    );
    let mut config = video_config("mp4", "libx264", "mp3");
    config.selected_audio_tracks = metadata
        .audio_tracks
        .iter()
        .rev()
        .map(|track| track.index)
        .collect();
    let output = sandbox.path("mp3.mp4");
    convert(&tools, &input, &output, &config)?;
    let output_metadata = probe_media(&tools, &output)?;
    assert_eq!(
        output_metadata
            .audio_tracks
            .iter()
            .map(|track| track.sample_rate.as_deref())
            .collect::<Vec<_>>(),
        [Some("48000"), Some("16000")]
    );
    config.processing_mode = "copy".to_string();
    assert!(
        build_ffmpeg_args(&path_arg(&input), "copy.mp4", &config, &metadata)
            .unwrap_err()
            .to_string()
            .contains("16 kHz")
    );
    config.processing_mode = "reencode".to_string();
    config.container = "mkv".to_string();
    config.audio_codec = "libopus".to_string();
    config.audio_bitrate = "320".to_string();
    assert!(
        build_ffmpeg_args(&path_arg(&input), "opus.mkv", &config, &metadata)
            .unwrap_err()
            .to_string()
            .contains("256")
    );
    config.audio_channels = "stereo".to_string();
    let output = sandbox.path("opus-stereo.mkv");
    convert(&tools, &input, &output, &config)?;
    let encoded = probe_media(&tools, &output)?;
    assert_eq!(encoded.audio_tracks.len(), 2);
    assert!(
        encoded
            .audio_tracks
            .iter()
            .all(|track| track.channels == "2" && track.codec == "opus")
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn stereo_width_should_require_an_explicit_surround_downmix() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("stereo_width_channel_guard")?;
    let input = sandbox.path("surround.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=10:duration=1",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=channel_layout=5.1:sample_rate=48000:d=1",
            "-c:v",
            "libx264",
            "-c:a",
            "flac",
            &path_arg(&input),
        ]),
    )?;
    let metadata = probe_media(&tools, &input)?;
    assert_eq!(metadata.audio_tracks[0].channels, "6");
    assert_eq!(
        metadata.audio_tracks[0].channel_layout.as_deref(),
        Some("5.1")
    );
    let mut config = video_config("mkv", "libx264", "flac");
    config.selected_audio_tracks = vec![metadata.audio_tracks[0].index];
    config.audio_filters.stereo_width.enabled = true;
    config.audio_filters.stereo_width.value = 150;
    assert!(
        build_ffmpeg_args(&path_arg(&input), "rejected.mkv", &config, &metadata)
            .unwrap_err()
            .to_string()
            .contains("Stereo width")
    );
    config.audio_channels = "stereo".to_string();
    let output = sandbox.path("stereo.mkv");
    convert(&tools, &input, &output, &config)?;
    assert_eq!(probe_media(&tools, &output)?.audio_tracks[0].channels, "2");
    config.audio_channels = "original".to_string();
    config.audio_filters.stereo_width.value = 100;
    let output = sandbox.path("surround-preserved.mkv");
    convert(&tools, &input, &output, &config)?;
    assert_eq!(probe_media(&tools, &output)?.audio_tracks[0].channels, "6");
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn stream_copy_should_keep_audio_decodable_with_muxer_specific_options() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("mov_audio_copy_tags")?;
    for (label, encoder, expected_codec, muxer, sample_rate, container) in [
        ("vorbis", "libvorbis", "vorbis", "nut", 48000, "mov"),
        ("g726", "g726", "adpcm_g726", "avi", 8000, "mov"),
        ("latm", "aac", "aac_latm", "mpegts", 48000, "mov"),
        ("dfpwm", "dfpwm", "dfpwm", "nut", 48000, "mkv"),
        ("g723", "g723_1", "g723_1", "nut", 8000, "mov"),
    ] {
        if !encoder_available(&tools, encoder)? {
            eprintln!("skipping {label} fixture: encoder is unavailable");
            continue;
        }
        let input = sandbox.path(&format!(
            "source-{label}.{}",
            if muxer == "mpegts" { "m2t" } else { muxer }
        ));
        let output = sandbox.path(&format!("copied-{label}.{container}"));
        let mut fixture_args = args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=10:duration=1",
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency=440:sample_rate={sample_rate}:duration=1"),
            "-c:v",
            "libx264",
            "-c:a",
            encoder,
        ]);
        if muxer == "mpegts" {
            fixture_args.extend(args(&["-mpegts_flags", "latm"]));
        }
        fixture_args.extend(args(&["-f", muxer, &path_arg(&input)]));
        run_tool(&tools.ffmpeg, &fixture_args)?;
        let metadata = probe_media(&tools, &input)?;
        assert_eq!(metadata.audio_tracks[0].codec, expected_codec);
        let mut config = video_config(container, "libx264", "aac");
        config.processing_mode = "copy".to_string();
        config.selected_audio_tracks = vec![metadata.audio_tracks[0].index];
        convert(&tools, &input, &output, &config)?;
        assert_eq!(
            probe_media(&tools, &output)?.audio_tracks[0].codec,
            expected_codec
        );
        let decode = |path: &Path| {
            run_tool_output(
                &tools.ffmpeg,
                &args(&[
                    "-v",
                    "error",
                    "-i",
                    &path_arg(path),
                    "-map",
                    "0:a:0",
                    "-c:a",
                    "pcm_s16le",
                    "-f",
                    "s16le",
                    "pipe:1",
                ]),
            )
        };
        let source_audio = decode(&input)?;
        assert!(!source_audio.is_empty());
        let output_audio = decode(&output)?;
        if label == "vorbis" {
            // R1: MOV's edit list can omit Vorbis's final packet when its
            // source duration is zero. This test covers codec identification
            // and the first 0.9 seconds, not a lossless-duration guarantee.
            let checked_bytes = 43200 * 2;
            assert!(source_audio.len() >= checked_bytes);
            assert!(output_audio.len() >= checked_bytes);
            assert_eq!(source_audio[..checked_bytes], output_audio[..checked_bytes]);
        } else {
            assert_eq!(source_audio, output_audio, "{label} audio samples changed");
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn embedded_subtitles_should_transcode_between_mov_and_matroska_in_both_modes() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("embedded_subtitle_muxer_compatibility")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("subtitle.srt");
    write_srt(&subtitle)?;
    generate_subtitled_source(&tools, &input, &subtitle)?;

    for mode in ["reencode", "copy"] {
        let matroska = sandbox.path(&format!("subtitles-{mode}.mkv"));
        let mov = sandbox.path(&format!("subtitles-{mode}.mov"));
        let mut config = video_config("mkv", "libx264", "aac");
        config.processing_mode = mode.to_string();
        config.selected_subtitle_tracks = vec![2];
        convert(&tools, &input, &matroska, &config)?;
        let metadata = probe_media(&tools, &matroska)?;
        assert_eq!(metadata.subtitle_tracks[0].codec, "subrip");

        config.container = "mov".to_string();
        config.selected_subtitle_tracks = vec![metadata.subtitle_tracks[0].index];
        convert(&tools, &matroska, &mov, &config)?;
        let metadata = probe_media(&tools, &mov)?;
        assert_eq!(metadata.subtitle_tracks[0].codec, "mov_text");
        let text = run_tool_output(
            &tools.ffmpeg,
            &args(&[
                "-v",
                "error",
                "-i",
                &path_arg(&mov),
                "-map",
                "0:s:0",
                "-f",
                "srt",
                "pipe:1",
            ]),
        )?;
        assert!(String::from_utf8_lossy(&text).contains("Frame subtitle integration"));
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn ttml_should_be_copied_without_a_decoder_only_to_supported_containers() -> TestResult {
    let tools = Toolchain::discover()?;
    if !encoder_available(&tools, "ttml")? {
        eprintln!("skipping TTML fixture: encoder is unavailable");
        return Ok(());
    }
    let sandbox = Sandbox::new("ttml_native_copy")?;
    let source = sandbox.path("source.mp4");
    let input = sandbox.path("ttml.mp4");
    let subtitle = sandbox.path("subtitle.srt");
    write_srt(&subtitle)?;
    generate_subtitled_source(&tools, &source, &subtitle)?;
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(&source),
            "-map",
            "0",
            "-c",
            "copy",
            "-c:s",
            "ttml",
            &path_arg(&input),
        ]),
    )?;
    let metadata = probe_media(&tools, &input)?;
    assert_eq!(metadata.subtitle_tracks[0].codec, "ttml");
    for mode in ["reencode", "copy"] {
        for container in ["mp4", "mov", "mkv", "webm"] {
            let output = sandbox.path(&format!("ttml-{mode}.{container}"));
            let mut config = video_config(container, "libx264", "aac");
            config.processing_mode = mode.to_string();
            config.selected_subtitle_tracks = vec![metadata.subtitle_tracks[0].index];
            if matches!(container, "mp4" | "mov") {
                convert(&tools, &input, &output, &config)?;
                assert_eq!(
                    probe_media(&tools, &output)?.subtitle_tracks[0].codec,
                    "ttml"
                );
            } else {
                // Isolate the subtitle decision from video-copy compatibility.
                assert!(!frame_core::media_rules::is_subtitle_stream_supported(
                    container, "ttml"
                ));
                assert!(
                    build_ffmpeg_args(&path_arg(&input), &path_arg(&output), &config, &metadata)
                        .is_err()
                );
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn raw_rgb_copy_to_matroska_should_preserve_decoded_pixels() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("raw_rgb_matroska")?;
    let input = sandbox.path("source.avi");
    let output = sandbox.path("copied.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=1:duration=1",
            "-c:v",
            "rawvideo",
            "-pix_fmt",
            "bgr24",
            &path_arg(&input),
        ]),
    )?;
    let mut config = video_config("mkv", "libx264", "aac");
    config.processing_mode = "copy".to_string();
    convert(&tools, &input, &output, &config)?;
    assert_eq!(
        probe_media(&tools, &output)?.video_codec.as_deref(),
        Some("rawvideo")
    );
    assert_eq!(
        read_rgb_frame(&tools, &input)?.pixels,
        read_rgb_frame(&tools, &output)?.pixels
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn external_selectable_subtitle_should_survive_stream_copy_with_metadata() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("external_selectable_subtitle")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("english.srt");
    let output = sandbox.path("subtitled.mp4");

    generate_h264_aac_source(&tools, &input, 1.0, 64, 48)?;
    write_srt(&subtitle)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.processing_mode = "copy".to_string();
    config.external_subtitle_tracks = vec![ExternalSubtitleTrack {
        path: path_arg(&subtitle),
        language: Some("eng".to_string()),
        title: Some("English".to_string()),
        is_default: true,
        is_forced: true,
    }];

    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.subtitle_tracks.len(), 1);
    assert_eq!(metadata.subtitle_tracks[0].codec, "mov_text");
    assert_eq!(metadata.subtitle_tracks[0].language.as_deref(), Some("eng"));
    assert_eq!(
        metadata.subtitle_tracks[0].label.as_deref(),
        Some("English")
    );

    let probe_args = args(&[
        "-v",
        "error",
        "-select_streams",
        "s:0",
        "-show_entries",
        "stream_disposition=default,forced",
        "-of",
        "json",
        &path_arg(&output),
    ]);
    let output_json: serde_json::Value =
        serde_json::from_slice(&run_tool_output(&tools.ffprobe, &probe_args)?)
            .map_err(|error| format!("failed to parse subtitle disposition: {error}"))?;
    let disposition = &output_json["streams"][0]["disposition"];
    assert_eq!(disposition["default"], 1);
    assert_eq!(disposition["forced"], 1);
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn external_selectable_subtitle_should_use_each_container_codec_contract() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("external_subtitle_container_matrix")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("captions.srt");
    generate_h264_aac_source(&tools, &input, 1.0, 64, 48)?;
    write_srt(&subtitle)?;

    for (container, video_codec, audio_codec, expected_subtitle_codec) in [
        ("mp4", "libx264", "aac", "mov_text"),
        ("mov", "libx264", "aac", "mov_text"),
        ("mkv", "libx264", "aac", "subrip"),
        ("webm", "vp9", "libopus", "webvtt"),
    ] {
        let output = sandbox.path(&format!("subtitled.{container}"));
        let mut config = video_config(container, video_codec, audio_codec);
        config.external_subtitle_tracks = vec![ExternalSubtitleTrack {
            path: path_arg(&subtitle),
            ..ExternalSubtitleTrack::default()
        }];

        convert(&tools, &input, &output, &config)?;

        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata
                .subtitle_tracks
                .first()
                .map(|track| track.codec.as_str()),
            Some(expected_subtitle_codec),
            "unexpected external subtitle codec for {container}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn every_supported_external_subtitle_format_should_embed_in_mkv() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("external_subtitle_format_matrix")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 1.0, 64, 48)?;

    for (extension, contents, expected_codec) in [
        (
            "srt",
            "1\n00:00:00,000 --> 00:00:00,900\nSubRip subtitle\n",
            "subrip",
        ),
        (
            "ass",
            "[Script Info]\nScriptType: v4.00+\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.00,0:00:00.90,Default,,0,0,0,,ASS subtitle\n",
            "ass",
        ),
        (
            "vtt",
            "WEBVTT\n\n00:00.000 --> 00:00.900\nWebVTT subtitle\n",
            "webvtt",
        ),
    ] {
        let subtitle = sandbox.path(&format!("captions.{extension}"));
        let output = sandbox.path(&format!("subtitled-{extension}.mkv"));
        fs::write(&subtitle, contents)
            .map_err(|error| format!("failed to write {}: {error}", subtitle.display()))?;
        let mut config = video_config("mkv", "libx264", "aac");
        config.external_subtitle_tracks = vec![ExternalSubtitleTrack {
            path: path_arg(&subtitle),
            ..ExternalSubtitleTrack::default()
        }];

        convert(&tools, &input, &output, &config)?;

        let metadata = probe_media(&tools, &output)?;
        assert_eq!(
            metadata
                .subtitle_tracks
                .first()
                .map(|track| track.codec.as_str()),
            Some(expected_codec),
            "unexpected MKV subtitle codec for .{extension}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn trimmed_external_selectable_subtitle_should_keep_source_relative_timing() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("trimmed_external_subtitle")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("captions.srt");
    let output = sandbox.path("trimmed.mp4");
    generate_h264_aac_source(&tools, &input, 3.0, 64, 48)?;
    fs::write(
        &subtitle,
        "1\n00:00:01,200 --> 00:00:02,200\nTrimmed subtitle\n",
    )
    .map_err(|error| format!("failed to write {}: {error}", subtitle.display()))?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.start_time = Some("00:00:01.000".to_string());
    config.end_time = Some("00:00:02.500".to_string());
    config.external_subtitle_tracks = vec![ExternalSubtitleTrack {
        path: path_arg(&subtitle),
        ..ExternalSubtitleTrack::default()
    }];

    convert(&tools, &input, &output, &config)?;

    let packet_args = args(&[
        "-v",
        "error",
        "-select_streams",
        "s:0",
        "-show_entries",
        "packet=pts_time,duration_time,size",
        "-of",
        "json",
        &path_arg(&output),
    ]);
    let packets: serde_json::Value =
        serde_json::from_slice(&run_tool_output(&tools.ffprobe, &packet_args)?)
            .map_err(|error| format!("failed to parse subtitle packets: {error}"))?;
    let timed_packet = packets["packets"]
        .as_array()
        .and_then(|packets| {
            packets.iter().find(|packet| {
                packet["size"]
                    .as_str()
                    .and_then(|size| size.parse::<u64>().ok())
                    .is_some_and(|size| size > 2)
            })
        })
        .ok_or_else(|| "trimmed output has no subtitle payload packet".to_string())?;
    let pts = timed_packet["pts_time"]
        .as_str()
        .and_then(|value| value.parse::<f64>().ok())
        .ok_or_else(|| "subtitle payload packet has no timestamp".to_string())?;
    assert!((pts - 0.2).abs() < 0.05, "unexpected subtitle PTS: {pts}");
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn metadata_replace_should_write_requested_title() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("metadata_replace")?;
    let input = sandbox.path("source.mp4");
    let output = sandbox.path("metadata.mp4");

    generate_h264_aac_source(&tools, &input, 0.5, 48, 32)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.metadata = MetadataConfig {
        mode: MetadataMode::Replace,
        title: Some("Frame Media Integration".to_string()),
        artist: Some("Frame".to_string()),
        album: None,
        genre: None,
        date: None,
        comment: None,
        ..MetadataConfig::default()
    };
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(
        metadata.tags.and_then(|tags| tags.title).as_deref(),
        Some("Frame Media Integration")
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn metadata_cleaning_should_remove_embedded_and_external_subtitle_text() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("subtitle_metadata_cleaning")?;
    let base = sandbox.path("base.mp4");
    let input = sandbox.path("private.mp4");
    let subtitle = sandbox.path("captions.srt");
    write_srt(&subtitle)?;
    generate_subtitled_source(&tools, &base, &subtitle)?;
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(&base),
            "-map",
            "0",
            "-c",
            "copy",
            "-metadata",
            "title=PRIVATE_GLOBAL",
            "-metadata:s:s:0",
            "language=eng",
            "-metadata:s:s:0",
            "title=PRIVATE_SOURCE",
            "-metadata:s:s:0",
            "handler_name=PRIVATE_SOURCE",
            &path_arg(&input),
        ]),
    )?;
    assert_eq!(
        probe_media(&tools, &input)?.subtitle_tracks[0]
            .label
            .as_deref(),
        Some("PRIVATE_SOURCE")
    );
    for container in ["mp4", "mkv"] {
        for mode in ["copy", "reencode"] {
            for (label, metadata_mode) in [
                ("clean", MetadataMode::Clean),
                ("replace", MetadataMode::Replace),
            ] {
                let mut config = video_config(container, "libx264", "aac");
                config.processing_mode = mode.to_string();
                config.selected_subtitle_tracks = vec![2];
                config.metadata.mode = metadata_mode;
                config.metadata.title = Some("PUBLIC_REPLACEMENT".to_string());
                config.external_subtitle_tracks = vec![ExternalSubtitleTrack {
                    path: path_arg(&subtitle),
                    language: Some("pol".to_string()),
                    title: Some("PRIVATE_EXTERNAL".to_string()),
                    is_default: true,
                    is_forced: true,
                }];
                let output = sandbox.path(&format!("{label}-{mode}.{container}"));
                convert(&tools, &input, &output, &config)?;
                let data = run_tool_output(
                    &tools.ffprobe,
                    &args(&[
                        "-v",
                        "error",
                        "-show_entries",
                        "format_tags:stream_tags:stream_disposition=default,forced",
                        "-of",
                        "json",
                        &path_arg(&output),
                    ]),
                )?;
                let text = String::from_utf8_lossy(&data);
                assert!(
                    !text.contains("PRIVATE"),
                    "{label}/{mode}/{container}: {text}"
                );
                assert_eq!(text.contains("PUBLIC_REPLACEMENT"), label == "replace");
                let metadata = probe_media(&tools, &output)?;
                assert_eq!(metadata.subtitle_tracks.len(), 2);
                assert!(
                    metadata
                        .subtitle_tracks
                        .iter()
                        .all(|track| !matches!(track.language.as_deref(), Some("eng" | "pol")))
                );
                let json: serde_json::Value =
                    serde_json::from_slice(&data).map_err(|error| error.to_string())?;
                assert_eq!(json["streams"][2]["disposition"]["forced"], 1);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn audio_normalize_and_mono_wav_should_emit_mono_pcm() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("audio_normalize_mono")?;
    let input = sandbox.path("source.wav");
    let output = sandbox.path("mono.wav");

    generate_audio_source(&tools, &input)?;
    let mut config = audio_config("wav", "pcm_s16le");
    config.selected_audio_tracks = vec![0];
    config.audio_normalize = true;
    config.audio_channels = "mono".to_string();
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.audio_codec.as_deref(), Some("pcm_s16le"));
    assert_eq!(
        metadata
            .audio_tracks
            .first()
            .map(|track| track.channels.as_str()),
        Some("1")
    );
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn subtitle_burn_should_encode_video_when_srt_is_present() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("subtitle_burn")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("subtitle.srt");
    let output = sandbox.path("burned.mp4");

    generate_h264_aac_source(&tools, &input, 1.0, 64, 48)?;
    write_srt(&subtitle)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.subtitle_burn_path = Some(path_arg(&subtitle));
    config.subtitle_font_size = Some("16".to_string());
    config.subtitle_font_color = Some("#ffffff".to_string());
    config.subtitle_outline_color = Some("#000000".to_string());
    config.subtitle_position = Some("bottom".to_string());
    convert(&tools, &input, &output, &config)?;

    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("h264"));
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn trimmed_subtitle_burn_with_overlay_should_match_full_render_frames() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("trimmed_subtitle_burn")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("captions.srt");
    let overlay = sandbox.path("black.ppm");
    // Keep the source RGB so this clock regression does not depend on the
    // overlay graph's YUV-to-RGB conversion rounding after an input seek.
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:size=320x180:rate=12:duration=2,format=rgb24",
            "-c:v",
            "libx264rgb",
            "-crf",
            "0",
            "-preset",
            "ultrafast",
            "-y",
            &path_arg(&input),
        ]),
    )?;
    write_delayed_srt(&subtitle)?;
    write_solid_ppm(&overlay, 16, 16, Rgb::BLACK)?;
    let mut config = video_config("mp4", "libx264", "aac");
    config.crf = 0;
    config.subtitle_burn_path = Some(path_arg(&subtitle));
    config.subtitle_font_size = Some("24".to_string());
    config.overlay = Some(OverlayConfig {
        enabled: true,
        path: path_arg(&overlay),
        x: 0.05,
        y: 0.05,
        width: 0.05,
        opacity: 1.0,
        anchor: "center".to_string(),
    });
    let reference = sandbox.path("reference.mp4");
    convert(&tools, &input, &reference, &config)?;
    config.start_time = Some("1.000".to_string());
    config.end_time = Some("1.500".to_string());
    let trimmed = sandbox.path("trimmed.mp4");
    convert(&tools, &input, &trimmed, &config)?;
    let decode = |path: &Path, start: &str| {
        run_tool_output(
            &tools.ffmpeg,
            &args(&[
                "-v",
                "error",
                "-ss",
                start,
                "-i",
                &path_arg(path),
                "-t",
                "0.5",
                "-an",
                "-pix_fmt",
                "rgb24",
                "-f",
                "rawvideo",
                "pipe:1",
            ]),
        )
    };
    let expected = decode(&reference, "1")?;
    assert_eq!(expected.len(), 6 * 320 * 180 * 3);
    assert!(expected.iter().any(|value| *value > 35));
    assert_bytes_match(
        &decode(&trimmed, "0")?,
        &expected,
        "trimmed subtitle render",
    )?;
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn subtitle_filenames_should_render_identically_in_simple_and_overlay_graphs() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("subtitle_filename_escaping")?;
    let input = sandbox.path("source.mp4");
    let overlay = sandbox.path("black.ppm");
    generate_black_h264_source(&tools, &input, 0.25, 320, 180)?;
    write_solid_ppm(&overlay, 16, 16, Rgb::BLACK)?;
    let names = [
        "simple.srt",
        "John's.srt",
        #[cfg(unix)]
        r"slash\name.srt",
        #[cfg(unix)]
        "colon:name.srt",
        "[title].srt",
        "comma,name.srt",
        "semi;name.srt",
        "łąka 日本語.srt",
        #[cfg(unix)]
        "tab\tname.srt",
        #[cfg(unix)]
        "line\nname.srt",
        #[cfg(unix)]
        r"mix'\:[x],;.srt",
    ];
    for with_overlay in [false, true] {
        let mut reference: Option<Vec<u8>> = None;
        for (index, name) in names.iter().enumerate() {
            let subtitle = sandbox.path(name);
            write_srt(&subtitle)?;
            let mut config = video_config("mp4", "libx264", "aac");
            config.crf = 0;
            config.subtitle_burn_path = Some(path_arg(&subtitle));
            config.subtitle_font_name = Some("DejaVu Sans".to_string());
            config.subtitle_font_size = Some("24".to_string());
            config.subtitle_position = Some("middle".to_string());
            if with_overlay {
                config.overlay = Some(OverlayConfig {
                    enabled: true,
                    path: path_arg(&overlay),
                    x: 0.05,
                    y: 0.05,
                    width: 0.05,
                    opacity: 1.0,
                    anchor: "center".to_string(),
                });
            }
            let output = sandbox.path(&format!("render-{with_overlay}-{index}.mp4"));
            convert(&tools, &input, &output, &config)?;
            let pixels = read_rgb_frame(&tools, &output)?.pixels;
            assert!(pixels.iter().any(|value| *value > 35));
            if let Some(expected) = &reference {
                assert_bytes_match(&pixels, expected, name)?;
            } else {
                reference = Some(pixels);
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn bounded_fast_preview_should_match_complete_source_frames_and_chirp_samples() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("bounded_fast_preview")?;
    let input = sandbox.path("long_gop_chirp.mov");
    generate_long_gop_chirp_source(&tools, &input)?;
    let config = video_config("mp4", "libx264", "aac");
    let video_options = PreviewFfmpegOptions {
        start_seconds: 0.0,
        end_seconds: None,
        source_duration_seconds: None,
        source_width: Some(160),
        source_height: Some(90),
        source_is_palette: false,
        source_sample_aspect_ratio: None,
        source_clock: frame_core::source_timing::ResolvedSourceClock::Unknown,
        preview_burn_clock: None,
        max_width: 160,
        max_height: 90,
        fps: 30,
        realtime: false,
        precise_seek: true,
        source_is_image: false,
    };
    let audio_options = PreviewAudioFfmpegOptions {
        start_seconds: 0.0,
        end_seconds: None,
        source_duration_seconds: None,
        sample_rate: 48_000,
        channels: 2,
        realtime: false,
        precise_seek: true,
        selected_track: 1,
    };
    let video_source_plan = build_ffmpeg_preview_args(&path_arg(&input), &config, &video_options)
        .map_err(|error| error.to_string())?;
    let audio_source_plan =
        build_ffmpeg_preview_audio_args(&path_arg(&input), &config, &audio_options)
            .map_err(|error| error.to_string())?;
    let source_frames = tools.native("preview", &video_source_plan.args)?;
    let source_samples = tools.native("preview", &audio_source_plan.args)?;
    let frame_bytes = video_source_plan.frame_bytes;
    let video_end = 300 * frame_bytes;
    let audio_end = 10 * 48_000 * 2 * 4;
    assert!(source_frames.len() >= video_end);
    assert!(source_samples.len() >= audio_end);
    for start_ms in [4_800_u32, 7_200, 8_000, 9_700] {
        let start_seconds = f64::from(start_ms) / 1_000.0;
        let video_start = usize::try_from(start_ms * 30 / 1_000).unwrap() * frame_bytes;
        let audio_start = usize::try_from(start_ms * 48).unwrap() * 2 * 4;
        for precise_seek in [false, true] {
            let video = build_ffmpeg_preview_args(
                &path_arg(&input),
                &config,
                &PreviewFfmpegOptions {
                    start_seconds,
                    end_seconds: Some(10.0),
                    precise_seek,
                    ..video_options.clone()
                },
            )
            .map_err(|error| error.to_string())?;
            let frames = tools.native("preview", &video.args)?;
            assert_eq!(
                frames.len(),
                video_end - video_start,
                "video tail at {start_seconds}, precise={precise_seek}"
            );
            assert!(
                frames == source_frames[video_start..video_end],
                "wrong video interval at {start_seconds}, precise={precise_seek}"
            );
            let audio = build_ffmpeg_preview_audio_args(
                &path_arg(&input),
                &config,
                &PreviewAudioFfmpegOptions {
                    start_seconds,
                    end_seconds: Some(10.0),
                    precise_seek,
                    ..audio_options.clone()
                },
            )
            .map_err(|error| error.to_string())?;
            let samples = tools.native("preview", &audio.args)?;
            assert_eq!(
                samples.len(),
                audio_end - audio_start,
                "audio tail at {start_seconds}, precise={precise_seek}"
            );
            // The chirp changes frequency continuously, so a keyframe-aligned
            // prefix with the right duration cannot satisfy this source oracle.
            assert!(
                samples == source_samples[audio_start..audio_end],
                "wrong audio interval at {start_seconds}, precise={precise_seek}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn preview_subtitle_burn_should_use_source_time_after_seek() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("preview_subtitle_seek")?;
    let input = sandbox.path("source.mp4");
    let subtitle = sandbox.path("delayed.srt");

    // Use a normal preview size so libass font fallback and rasterization on
    // different platforms cannot reduce the subtitle to just a few pixels.
    generate_black_h264_source(&tools, &input, 2.0, 640, 360)?;
    write_delayed_srt(&subtitle)?;

    let mut config = video_config("mp4", "libx264", "aac");
    config.subtitle_burn_path = Some(path_arg(&subtitle));
    config.subtitle_font_size = Some("24".to_string());
    config.subtitle_font_color = Some("#ffffff".to_string());
    config.subtitle_outline_color = Some("#000000".to_string());
    config.subtitle_position = Some("middle".to_string());
    config.start_time = Some("0.750".to_string());

    let visible_pixels_at = |start_seconds: f64| -> TestResult<usize> {
        let plan = build_ffmpeg_preview_args(
            &path_arg(&input),
            &config,
            &PreviewFfmpegOptions {
                start_seconds,
                end_seconds: Some(start_seconds + 0.2),
                source_duration_seconds: None,
                source_width: Some(640),
                source_height: Some(360),
                source_is_palette: false,
                source_sample_aspect_ratio: None,
                source_clock: frame_core::source_timing::ResolvedSourceClock::Unknown,
                preview_burn_clock: None,
                max_width: 640,
                max_height: 360,
                fps: 12,
                realtime: false,
                precise_seek: true,
                source_is_image: false,
            },
        )
        .map_err(|error| error.to_string())?;

        let mut args = plan.args.clone();
        let insert_at = args.len().saturating_sub(1);
        args.insert(insert_at, "-frames:v".to_string());
        args.insert(insert_at + 1, "1".to_string());
        let output = tools.native("preview", &args)?;
        if output.len() < plan.frame_bytes {
            return Err(format!(
                "preview frame was too short: got {}, expected at least {}",
                output.len(),
                plan.frame_bytes
            ));
        }

        Ok(count_visible_bgra_pixels(&output[..plan.frame_bytes]))
    };

    let before_subtitle = visible_pixels_at(0.0)?;
    assert_eq!(
        before_subtitle, 0,
        "subtitle appeared before its source timestamp"
    );
    let visible_pixels = visible_pixels_at(1.5)?;
    if visible_pixels < 50 {
        return Err(format!(
            "seeked preview did not render delayed subtitle; visible pixel count was {visible_pixels}"
        ));
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn display_matrix_rotation_should_produce_portrait_preview_frame() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("display_matrix_rotation")?;
    let base = sandbox.path("base.mp4");
    let rotated = sandbox.path("rotated.mov");

    generate_h264_aac_source(&tools, &base, 0.25, 160, 90)?;
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-display_rotation:v:0",
            "90",
            "-i",
            &path_arg(&base),
            "-map",
            "0:v:0",
            "-c",
            "copy",
            "-y",
            &path_arg(&rotated),
        ]),
    )?;

    let metadata = probe_media(&tools, &rotated)?;
    let plan = build_ffmpeg_preview_args(
        &path_arg(&rotated),
        &video_config("mov", "libx264", "aac"),
        &PreviewFfmpegOptions {
            start_seconds: 0.0,
            end_seconds: Some(0.2),
            source_duration_seconds: None,
            source_width: metadata.width,
            source_height: metadata.height,
            source_is_palette: false,
            source_sample_aspect_ratio: None,
            source_clock: frame_core::source_timing::ResolvedSourceClock::Unknown,
            preview_burn_clock: None,
            max_width: 160,
            max_height: 160,
            fps: 12,
            realtime: false,
            precise_seek: true,
            source_is_image: false,
        },
    )
    .map_err(|error| error.to_string())?;
    let mut preview_args = plan.args.clone();
    let output_index = preview_args.len().saturating_sub(1);
    preview_args.insert(output_index, "-frames:v".to_string());
    preview_args.insert(output_index + 1, "1".to_string());
    let frame = tools.native("preview", &preview_args)?;

    assert_eq!(
        (
            metadata.width,
            metadata.height,
            plan.width,
            plan.height,
            frame.len()
        ),
        (Some(90), Some(160), 90, 160, plan.frame_bytes),
        "preview args: {:?}",
        plan.args
    );
    Ok(())
}

fn convert(
    tools: &Toolchain,
    input: &Path,
    output: &Path,
    config: &ConversionConfig,
) -> TestResult {
    let input = path_arg(input);
    let output = path_arg(output);
    validate_task_input(&input, config).map_err(|error| error.to_string())?;
    let metadata = tools.native("probe", &["metadata".into(), input.clone()])?;
    let probe = parse_ffprobe_stdout(
        &input,
        String::from_utf8(metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let args =
        build_ffmpeg_args(&input, &output, config, &probe).map_err(|error| error.to_string())?;
    tools.native("convert", &args)?;

    let output_path = Path::new(&output);
    if !output_path.is_file() {
        return Err(format!(
            "conversion did not create {}",
            output_path.display()
        ));
    }
    Ok(())
}

fn video_config(container: &str, video_codec: &str, audio_codec: &str) -> ConversionConfig {
    let mut config = base_config(container, video_codec);
    config.audio_codec = audio_codec.to_string();
    if audio_codec == "libopus" {
        config.audio_bitrate = "96".to_string();
    }
    config
}

fn image_config(container: &str, video_codec: &str) -> ConversionConfig {
    let mut config = base_config(container, video_codec);
    config.image_jpeg_quality = 85;
    config.image_webp_quality = 85;
    config
}

fn audio_config(container: &str, audio_codec: &str) -> ConversionConfig {
    let mut config = base_config(container, "libx264");
    config.audio_codec = audio_codec.to_string();
    config
}

fn base_config(container: &str, video_codec: &str) -> ConversionConfig {
    ConversionConfig {
        processing_mode: "reencode".to_string(),
        container: container.to_string(),
        video_codec: video_codec.to_string(),
        video_bitrate_mode: "crf".to_string(),
        video_bitrate: "5000".to_string(),
        video_two_pass: false,
        audio_codec: "aac".to_string(),
        audio_bitrate: "96".to_string(),
        audio_bitrate_mode: "bitrate".to_string(),
        opus_vbr: true,
        audio_quality: "4".to_string(),
        audio_channels: "original".to_string(),
        audio_volume: 100.0,
        audio_normalize: false,
        video_filters: frame_core::types::VideoFiltersConfig::default(),
        audio_filters: frame_core::types::AudioFiltersConfig::default(),
        selected_audio_tracks: Vec::new(),
        audio_track_overrides: std::collections::BTreeMap::new(),
        selected_subtitle_tracks: Vec::new(),
        external_subtitle_tracks: Vec::new(),
        subtitle_burn_path: None,
        subtitle_font_name: None,
        subtitle_font_size: None,
        subtitle_font_color: None,
        subtitle_outline_color: None,
        subtitle_position: None,
        resolution: "original".to_string(),
        custom_width: None,
        custom_height: None,
        scaling_algorithm: "bicubic".to_string(),
        fps: "original".to_string(),
        crf: 28,
        quality: 60,
        preset: "ultrafast".to_string(),
        start_time: None,
        end_time: None,
        metadata: MetadataConfig::default(),
        rotation: "0".to_string(),
        flip_horizontal: false,
        flip_vertical: false,
        crop: None,
        overlay: None,
        lut3d: None,
        speed: frame_core::types::FilterValue {
            enabled: false,
            value: 100,
        },
        nvenc_spatial_aq: false,
        nvenc_temporal_aq: false,
        videotoolbox_allow_sw: false,
        hw_decode: false,
        pixel_format: "auto".to_string(),
        image_jpeg_quality: 85,
        image_jpeg_huffman: "optimal".to_string(),
        image_jxl_lossless: true,
        image_webp_lossless: false,
        image_webp_quality: 75,
        image_webp_compression: 4,
        image_webp_preset: "default".to_string(),
        image_png_compression: 9,
        image_png_prediction: "paeth".to_string(),
        image_tiff_compression: "packbits".to_string(),
        gif_colors: 256,
        gif_dither: "sierra2_4a".to_string(),
        gif_loop: 0,
    }
}

fn generate_long_gop_chirp_source(tools: &Toolchain, output: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x90:rate=30:duration=12",
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.2*sin(2*PI*(300*t+17*t*t)):s=48000:d=12",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-g",
            "120",
            "-keyint_min",
            "120",
            "-sc_threshold",
            "0",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "pcm_f32le",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn generate_h264_aac_source(
    tools: &Toolchain,
    output: &Path,
    duration: f64,
    width: u32,
    height: u32,
) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("testsrc2=size={width}x{height}:rate=12:duration={duration:.3}"),
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency=440:sample_rate=48000:duration={duration:.3}"),
            "-shortest",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn generate_h264_ac3_source(tools: &Toolchain, output: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x90:rate=12:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1",
            "-shortest",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "ac3",
            "-b:a",
            "192k",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn decode_media(tools: &Toolchain, input: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &path_arg(input),
            "-map",
            "0:v?",
            "-map",
            "0:a?",
            "-f",
            "null",
            "-",
        ]),
    )
}

fn generate_two_audio_track_source(tools: &Toolchain, output: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=12:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:sample_rate=48000:duration=1",
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-map",
            "2:a:0",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn generate_subtitled_source(tools: &Toolchain, output: &Path, subtitle: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=64x48:rate=12:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1",
            "-i",
            &path_arg(subtitle),
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-map",
            "2:s:0",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-c:s",
            "mov_text",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn generate_black_h264_source(
    tools: &Toolchain,
    output: &Path,
    duration: f64,
    width: u32,
    height: u32,
) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("color=c=black:size={width}x{height}:rate=12:duration={duration:.3}"),
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv420p",
            "-an",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn generate_odd_h264_source(tools: &Toolchain, output: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=853x480:rate=1:duration=1",
            "-vf",
            "format=yuv444p",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv444p",
            "-an",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn generate_audio_source(tools: &Toolchain, output: &Path) -> TestResult {
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1",
            "-c:a",
            "pcm_s16le",
            "-y",
            &path_arg(output),
        ]),
    )
}

fn packets(tools: &Toolchain, path: &Path, selector: &str) -> TestResult<serde_json::Value> {
    let bytes = run_tool_output(
        &tools.ffprobe,
        &args(&[
            "-v",
            "error",
            "-select_streams",
            selector,
            "-show_packets",
            "-show_data_hash",
            "sha256",
            "-show_entries",
            "packet=pts,dts,duration,size,data_hash",
            "-of",
            "json",
            &path_arg(path),
        ]),
    )?;
    let json: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    Ok(json["packets"].clone())
}

fn probe_media(tools: &Toolchain, path: &Path) -> Result<ProbeMetadata, String> {
    let probe_args = ffprobe_json_args(&path_arg(path));
    let stdout = run_tool_output(&tools.ffprobe, &probe_args)?;
    let stdout = String::from_utf8(stdout)
        .map_err(|error| format!("ffprobe stdout was not utf8: {error}"))?;
    parse_ffprobe_stdout(&path_arg(path), stdout).map_err(|error| error.to_string())
}

fn read_rgb_frame(tools: &Toolchain, path: &Path) -> Result<RgbFrame, String> {
    let metadata = probe_media(tools, path)?;
    let width = metadata
        .width
        .ok_or_else(|| format!("{} has no probed width", path.display()))?;
    let height = metadata
        .height
        .ok_or_else(|| format!("{} has no probed height", path.display()))?;
    let output = run_tool_output(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(path),
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ]),
    )?;
    let expected_len = usize::try_from(width)
        .and_then(|w| usize::try_from(height).map(|h| w * h * 3))
        .map_err(|error| format!("frame size overflow: {error}"))?;
    if output.len() != expected_len {
        return Err(format!(
            "raw frame length mismatch for {}: got {}, expected {expected_len}",
            path.display(),
            output.len()
        ));
    }
    Ok(RgbFrame {
        width,
        height,
        pixels: output,
    })
}

fn duration_seconds(metadata: &ProbeMetadata) -> Result<f64, String> {
    metadata
        .duration
        .as_deref()
        .ok_or_else(|| "metadata has no duration".to_string())?
        .parse::<f64>()
        .map_err(|error| format!("duration was not numeric: {error}"))
}

fn write_quadrant_ppm(path: &Path, width: u32, height: u32) -> TestResult {
    let mut file = create_ppm(path, width, height)?;
    for y in 0..height {
        for x in 0..width {
            let color = match (x < width / 2, y < height / 2) {
                (true, true) => Rgb::RED,
                (false, true) => Rgb::GREEN,
                (true, false) => Rgb::BLUE,
                (false, false) => Rgb::YELLOW,
            };
            file.write_all(&[color.red, color.green, color.blue])
                .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

fn write_solid_ppm(path: &Path, width: u32, height: u32, color: Rgb) -> TestResult {
    let mut file = create_ppm(path, width, height)?;
    for _ in 0..width * height {
        file.write_all(&[color.red, color.green, color.blue])
            .map_err(|error| format!("failed to write {}: {error}", path.display()))?;
    }
    Ok(())
}

fn create_ppm(path: &Path, width: u32, height: u32) -> Result<File, String> {
    let mut file = File::create(path)
        .map_err(|error| format!("failed to create {}: {error}", path.display()))?;
    write!(file, "P6\n{width} {height}\n255\n")
        .map_err(|error| format!("failed to write {} header: {error}", path.display()))?;
    Ok(file)
}

fn write_srt(path: &Path) -> TestResult {
    fs::write(
        path,
        "1\n00:00:00,000 --> 00:00:00,900\nFrame subtitle integration\n",
    )
    .map_err(|error| format!("failed to write {}: {error}", path.display()))
}

fn write_delayed_srt(path: &Path) -> TestResult {
    fs::write(path, "1\n00:00:01,000 --> 00:00:01,900\nVISIBLE\n")
        .map_err(|error| format!("failed to write {}: {error}", path.display()))
}

fn count_visible_bgra_pixels(bytes: &[u8]) -> usize {
    bytes
        .chunks_exact(4)
        .filter(|pixel| pixel[0] > 35 || pixel[1] > 35 || pixel[2] > 35)
        .count()
}

fn assert_bytes_match(actual: &[u8], expected: &[u8], label: &str) -> TestResult {
    if actual.len() != expected.len() {
        return Err(format!(
            "{label}: byte length {}, expected {}",
            actual.len(),
            expected.len()
        ));
    }
    if let Some((offset, (actual, expected))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (actual, expected))| actual != expected)
    {
        return Err(format!(
            "{label}: first differing byte at {offset}: {actual}, expected {expected}"
        ));
    }
    Ok(())
}

fn assert_color_near(actual: Rgb, expected: Rgb, tolerance: u8, label: &str) -> TestResult {
    let tolerance = i16::from(tolerance);
    for (channel, actual, expected) in [
        ("red", actual.red, expected.red),
        ("green", actual.green, expected.green),
        ("blue", actual.blue, expected.blue),
    ] {
        let delta = (i16::from(actual) - i16::from(expected)).abs();
        if delta > tolerance {
            return Err(format!(
                "{label} {channel} channel mismatch: got {actual}, expected {expected} +/- {tolerance}"
            ));
        }
    }
    Ok(())
}

fn discover_tool(tool: &str, env_var: &str) -> Result<PathBuf, String> {
    if let Some(value) = env::var_os(env_var)
        && !value.is_empty()
    {
        let path = PathBuf::from(value);
        verify_tool(&path)?;
        return Ok(path);
    }

    for candidate in bundled_tool_candidates(tool) {
        if candidate.is_file() {
            verify_tool(&candidate)?;
            return Ok(candidate);
        }
    }

    if let Some(path) = find_on_path(tool) {
        verify_tool(&path)?;
        return Ok(path);
    }

    Err(format!(
        "{tool} was not found. Set {env_var} or install {tool} on PATH."
    ))
}

fn bundled_tool_candidates(tool: &str) -> Vec<PathBuf> {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from(".."), Path::to_path_buf);
    let binaries = workspace_root
        .join("frame-app")
        .join("resources")
        .join("binaries");
    let suffixes: &[&str] = match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => &["aarch64-apple-darwin"],
        ("macos", "x86_64") => &["x86_64-apple-darwin"],
        ("linux", "x86_64") => &["x86_64-unknown-linux-gnu"],
        ("linux", "aarch64") => &["aarch64-unknown-linux-gnu"],
        ("windows", "x86_64") => &["x86_64-pc-windows-msvc.exe"],
        _ => &[],
    };

    suffixes
        .iter()
        .map(|suffix| binaries.join(format!("{tool}-{suffix}")))
        .collect()
}

fn find_on_path(tool: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    let tool_names = path_tool_names(tool);
    env::split_paths(&path)
        .flat_map(|dir| tool_names.iter().map(move |tool_name| dir.join(tool_name)))
        .find(|candidate| candidate.is_file())
}

fn path_tool_names(tool: &str) -> Vec<String> {
    let has_exe_extension = Path::new(tool)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"));
    if cfg!(windows) && !has_exe_extension {
        vec![format!("{tool}.exe"), tool.to_string()]
    } else {
        vec![tool.to_string()]
    }
}

fn verify_tool(path: &Path) -> TestResult {
    let status = Command::new(path)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("failed to run {} -version: {error}", path.display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} -version exited with {status}", path.display()))
    }
}

fn encoder_available(tools: &Toolchain, encoder: &str) -> Result<bool, String> {
    let output = run_tool_output(&tools.ffmpeg, &args(&["-hide_banner", "-encoders"]))?;
    let output = String::from_utf8(output)
        .map_err(|error| format!("ffmpeg -encoders output was not utf8: {error}"))?;
    Ok(output.lines().any(|line| {
        line.split_whitespace()
            .nth(1)
            .is_some_and(|name| name == encoder)
    }))
}

fn run_tool(tool: &Path, args: &[String]) -> TestResult {
    run_tool_output(tool, args).map(|_| ())
}

fn run_tool_output(tool: &Path, args: &[String]) -> Result<Vec<u8>, String> {
    let trace = env::var_os("FRAME_TEST_TRACE_TOOLS").is_some();
    if trace {
        eprintln!("media-test tool: {}; arguments: {args:?}", tool.display());
    }
    let output = Command::new(tool)
        .args(args)
        .output()
        .map_err(|error| format!("failed to run {}: {error}", command_label(tool, args)))?;
    if trace {
        eprintln!(
            "media-test status: {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    if output.status.success() {
        return Ok(output.stdout);
    }

    Err(format!(
        "{} exited with {}\nstdout:\n{}\nstderr:\n{}",
        command_label(tool, args),
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn path_arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn command_label(tool: &Path, args: &[String]) -> String {
    std::iter::once(tool.as_os_str())
        .chain(args.iter().map(OsStr::new))
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}

fn sanitize_name(name: &str) -> String {
    name.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect()
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn output_geometry_matches_real_crop_rotate_and_scale_exports() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("output_geometry")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.1, 640, 360)?;
    for (index, rotation, crop, resolution, custom_width, custom_height) in [
        (0, "0", Some((480.0, 360.0)), "original", None, None),
        (1, "90", Some((240.0, 320.0)), "original", None, None),
        (2, "0", Some((481.0, 359.0)), "original", None, None),
        (3, "0", Some((480.0, 360.0)), "720p", None, None),
        (4, "0", None, "custom", Some("320"), Some("240")),
        (6, "0", None, "custom", Some("320"), None),
        (
            7,
            "0",
            Some((481.0, 359.0)),
            "custom",
            Some("480"),
            Some("358"),
        ),
    ] {
        let mut config = video_config("mp4", "libx264", "aac");
        config.rotation = rotation.into();
        config.resolution = resolution.into();
        config.custom_width = custom_width.map(str::to_string);
        config.custom_height = custom_height.map(str::to_string);
        config.crop = crop.map(|(width, height)| CropConfig {
            enabled: true,
            x: 0.0,
            y: 0.0,
            width,
            height,
            source_width: Some(640.0),
            source_height: Some(360.0),
            aspect_ratio: None,
        });
        let expected = frame_core::dimensions::output_dimensions(&config, 640, 360, None);
        let output = sandbox.path(&format!("geometry-{index}.mp4"));
        convert(&tools, &input, &output, &config)?;
        let actual = probe_media(&tools, &output)?;
        assert_eq!(
            expected,
            actual.width.zip(actual.height),
            "geometry case {index}"
        );
        decode_media(&tools, &output)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires FFmpeg/FFprobe; run with --ignored"]
fn av1_native_preset_four_exports_ten_bit_video() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("av1_preset_four_ten_bit")?;
    let input = sandbox.path("source.mp4");
    generate_h264_aac_source(&tools, &input, 0.1, 64, 48)?;
    let mut config = video_config("mp4", "libsvtav1", "aac");
    config.preset = "4".into();
    config.pixel_format = "yuv420p10le".into();
    let output = sandbox.path("av1.mp4");
    convert(&tools, &input, &output, &config)?;
    let metadata = probe_media(&tools, &output)?;
    assert_eq!(metadata.video_codec.as_deref(), Some("av1"));
    assert_eq!(metadata.pixel_format.as_deref(), Some("yuv420p10le"));
    decode_media(&tools, &output)?;
    Ok(())
}
