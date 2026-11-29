use super::audio_drain::AudioDrainState;
use super::audio_output::{AudioCallbackContext, AudioCallbackTiming, fill_audio_output};
use super::*;

fn callback_context(
    buffer: Arc<Mutex<AudioSampleBuffer>>,
    metrics: PreviewRuntimeMetricsStore,
    playback: Arc<Mutex<PreviewPlaybackClock>>,
    generation: u64,
) -> AudioCallbackContext {
    AudioCallbackContext {
        buffer,
        metrics,
        start: Arc::new(super::clock::AudioPlaybackStart::new(
            Arc::clone(&playback),
            Arc::new(std::sync::Condvar::new()),
        )),
        playback,
        generation,
        stderr: Arc::new(Mutex::new(VecDeque::new())),
        failure_ends_playback: true,
    }
}
use crate::conversion_runner::core_config_from_gpui;
use crate::settings::ConversionConfig;
use std::path::PathBuf;

pub(super) fn preview_config() -> PreviewSessionConfig {
    PreviewSessionConfig {
        file_id: "video-1".to_string(),
        path: PathBuf::from("/tmp/video.mp4"),
        source_kind: PreviewSourceKind::Video,
        source_width: Some(1920),
        source_height: Some(1080),
        source_is_palette: false,
        source_sample_aspect_ratio: None,
        request_token: 0,
        source_clock: frame_core::source_timing::ResolvedSourceClock::Unknown,
        preview_burn_clock: None,
        selected_audio_track: None,
        duration_seconds: 12.5,
        max_width: 1280,
        max_height: 720,
        fps: 30,
        conversion_config: core_config_from_gpui(&ConversionConfig::default()),
    }
}

#[test]
fn snapshot_pacing_is_local_and_preserves_frame_presentation() {
    let mut config = preview_config();
    config.source_sample_aspect_ratio = frame_core::aspect::SampleAspectRatio::new(2, 1);
    config.request_token = 79;
    config.conversion_config.crop = Some(frame_core::types::CropConfig {
        enabled: true,
        x: 3.0,
        y: 5.0,
        width: 127.0,
        height: 129.0,
        ..frame_core::types::CropConfig::default()
    });
    for with_overlay in [false, true] {
        if with_overlay {
            config.conversion_config.overlay = Some(frame_core::types::OverlayConfig {
                enabled: true,
                path: "/tmp/overlay.png".into(),
                width: 0.1,
                ..frame_core::types::OverlayConfig::default()
            });
        }
        let mut ordinary = preview_plan(&config, 0.75, false, true).unwrap();
        let snapshot = super::plan::snapshot_preview_plan(&config, 0.75, true).unwrap();
        let graph = snapshot
            .args
            .iter()
            .position(|arg| arg == "-filter_complex")
            .unwrap()
            + 1;
        assert!(!snapshot.args[graph].contains("fps="));
        assert_eq!(ordinary.args[graph].matches("fps=30,").count(), 1);
        ordinary.args[graph] = ordinary.args[graph].replace("fps=30,", "");
        assert_eq!(snapshot, ordinary);
        let realtime = preview_plan(&config, 0.75, true, true).unwrap();
        assert!(
            !realtime
                .args
                .iter()
                .any(|arg| arg.contains("eof_action=pass"))
        );
        assert_eq!(config.request_token, 79);
    }
}

#[test]
fn initial_preview_seek_uses_raw_microseconds_while_explicit_playhead_keeps_rounding() {
    for (start, expected_seek) in [
        ("00:00:00.123456789", Some("0.123456")),
        (".123456789", Some("0.123456")),
        ("0.999999999", Some("0.999999")),
        ("-00:00:00.5", None),
        ("-.5", None),
        ("0.0000009", None),
    ] {
        let mut config = preview_config();
        config.conversion_config.start_time = Some(start.into());
        config.conversion_config.end_time = Some("1:60".into());
        config.conversion_config.subtitle_burn_path = Some("/tmp/sub.srt".into());
        let seconds = super::clock::initial_start_seconds(&config);
        let plan = preview_plan(&config, seconds, false, true).unwrap();
        assert_eq!(
            plan.args
                .windows(2)
                .find(|pair| pair[0] == "-ss")
                .map(|pair| pair[1].as_str()),
            expected_seek,
            "{start}"
        );
        assert_eq!(config.conversion_config.start_time.as_deref(), Some(start));
        let graph = plan
            .args
            .windows(2)
            .find(|pair| pair[0] == "-filter_complex")
            .unwrap();
        if let Some(seek) = expected_seek {
            assert!(
                graph[1].contains(&format!("setpts=PTS+(round({seek}/TB))")),
                "{start}"
            );
        } else {
            assert!(!graph[1].contains("setpts=PTS"), "{start}");
        }
        // END still follows the established arithmetic policy, not raw -ss grammar.
        assert!(
            super::clock::parsed_time(config.conversion_config.end_time.as_deref())
                .is_some_and(|value| (value - 120.0).abs() < f64::EPSILON)
        );
        config.selected_audio_track = Some(1);
        let audio = preview_audio_plan(
            &config,
            seconds,
            false,
            true,
            AudioOutputSpec {
                sample_rate: 48_000,
                channels: 2,
            },
        )
        .unwrap();
        assert_eq!(
            audio
                .args
                .windows(2)
                .find(|pair| pair[0] == "-ss")
                .map(|pair| pair[1].as_str()),
            expected_seek,
            "audio: {start}"
        );
    }
    let plan = preview_plan(&preview_config(), 0.123_456_789, false, true).unwrap();
    assert!(plan.args.windows(2).any(|pair| pair == ["-ss", "0.123457"]));
}

#[test]
fn tiff_preview_plan_uses_the_session_palette_fact_before_visual_effects() {
    let mut config = preview_config();
    config.source_is_palette = true;
    config.conversion_config.container = "tiff".into();
    config.conversion_config.flip_horizontal = true;
    let plan = super::preview_plan(&config, 0.0, false, true).unwrap();
    let graph = plan
        .args
        .windows(2)
        .find(|pair| pair[0] == "-filter_complex")
        .unwrap();
    assert!(graph[1].starts_with("[0:v:0]format=pix_fmts=rgba|rgba64le,hflip"));
    assert!(graph[1].contains(
        "format=pix_fmts=rgb24|rgb48le|rgba|rgba64le|gray|ya8|gray16le|ya16le|monob|monow"
    ));
    config.conversion_config.container = "png".into();
    let plan = super::preview_plan(&config, 0.0, false, true).unwrap();
    assert!(
        !plan
            .args
            .iter()
            .any(|arg| arg.contains("format=pix_fmts=rgba|rgba64le"))
    );
}

#[test]
fn insert_frame_limit_adds_single_frame_before_pipe_output() {
    let mut args = vec![
        "-f".to_string(),
        "rawvideo".to_string(),
        "pipe:1".to_string(),
    ];

    insert_frame_limit(&mut args, 1);

    assert_eq!(args[2], "-frames:v");
    assert_eq!(args[3], "1");
    assert_eq!(args.last(), Some(&"pipe:1".to_string()));
}

#[test]
fn preview_plan_uses_configured_trim_end_as_duration_bound() {
    let mut config = preview_config();
    config.conversion_config.end_time = Some("00:00:10.000".to_string());

    let plan = preview_plan(&config, 2.0, true, true).expect("plan");

    assert!(plan.args.windows(2).any(|args| args == ["-t", "8.000"]));
}

#[test]
fn preview_audio_plan_streams_selected_track_as_device_pcm() {
    let mut config = preview_config();
    config.selected_audio_track = Some(2);
    config.conversion_config.end_time = Some("00:00:05.000".to_string());

    let plan = preview_audio_plan(
        &config,
        1.0,
        true,
        true,
        AudioOutputSpec {
            sample_rate: 44_100,
            channels: 2,
        },
    )
    .expect("audio plan");

    assert!(plan.args.windows(2).any(|args| args == ["-map", "0:2"]));
    assert!(plan.args.windows(2).any(|args| args == ["-t", "4.000"]));
    assert!(plan.args.windows(2).any(|args| args == ["-ar", "44100"]));
    assert!(plan.args.windows(2).any(|args| args == ["-ac", "2"]));
    assert!(plan.args.windows(2).any(|args| args == ["-f", "f32le"]));
}

#[test]
fn preview_plans_wire_source_duration_seconds_for_fade_out_without_trim_end() {
    let mut gpui_config = ConversionConfig::default();
    gpui_config.video_filters.fade_out_tenths = crate::settings::FilterValue {
        enabled: true,
        value: 20,
    };
    gpui_config.audio_filters.fade_out_tenths = crate::settings::FilterValue {
        enabled: true,
        value: 20,
    };

    let mut config = preview_config();
    config.duration_seconds = 10.0;
    config.selected_audio_track = Some(1);
    config.conversion_config = core_config_from_gpui(&gpui_config);

    let video_plan = preview_plan(&config, 2.0, false, true).expect("video fade plan");
    let video_graph_idx = video_plan
        .args
        .iter()
        .position(|arg| arg == "-filter_complex")
        .unwrap()
        + 1;
    assert!(
        video_plan.args[video_graph_idx].contains("fade=t=out:st=8.000:d=2.000"),
        "expected full-duration fade-out in video graph, got {}",
        video_plan.args[video_graph_idx]
    );

    let audio_plan = preview_audio_plan(
        &config,
        2.0,
        true,
        true,
        AudioOutputSpec {
            sample_rate: 44_100,
            channels: 2,
        },
    )
    .expect("audio fade plan");
    let af_idx = audio_plan.args.iter().position(|arg| arg == "-af").unwrap() + 1;
    assert!(
        audio_plan.args[af_idx].contains("afade=t=out:st=8.000:d=2.000"),
        "expected full-duration fade-out in audio graph, got {}",
        audio_plan.args[af_idx]
    );
}

#[test]
fn preview_audio_plan_rejects_missing_explicit_track_selection() {
    let error = preview_audio_plan(
        &preview_config(),
        1.0,
        true,
        true,
        AudioOutputSpec {
            sample_rate: 44_100,
            channels: 2,
        },
    )
    .expect_err("audio preview should require an explicit source track");

    assert!(error.to_string().contains("explicitly selected"));
}

#[test]
fn preview_playback_clock_prepares_distinct_generations() {
    let mut clock = PreviewPlaybackClock {
        generation: 0,
        base_seconds: 0.0,
        last_frame_seconds: 0.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: true,
        ended: true,
        failed: false,
    };

    let generation = clock.prepare_generation(2.5, 2.0);

    assert_eq!(generation, 1);
    assert!((clock.base_seconds - 2.5).abs() <= f64::EPSILON);
    assert!((clock.last_frame_seconds - 2.5).abs() <= f64::EPSILON);
    assert!((clock.speed_factor - 2.0).abs() <= f64::EPSILON);
    assert!(!clock.playing);
    assert!(!clock.ended);
}

#[test]
fn playback_reader_tracks_pause_play_and_eof_without_process_access() {
    let reader = PreviewPlaybackReader {
        clock: Arc::new(Mutex::new(PreviewPlaybackClock {
            generation: 0,
            base_seconds: 2.5,
            last_frame_seconds: 2.5,
            speed_factor: 1.0,
            started_at: Instant::now()
                .checked_sub(Duration::from_millis(500))
                .unwrap(),
            playing: false,
            ended: false,
            failed: false,
        })),
    };
    let paused = reader.snapshot(12.5, false);
    assert!((paused.position_seconds - 2.5).abs() <= f64::EPSILON);
    assert!(!paused.playing);

    lock_playback(&reader.clock).playing = true;
    let playing = reader.snapshot(12.5, true);
    assert!(playing.position_seconds >= 3.0);
    assert!(playing.playing);

    lock_playback(&reader.clock).playing = false;
    assert!(
        reader.snapshot(12.5, true).playing,
        "a parked rebuild keeps playback intent"
    );

    lock_playback(&reader.clock).ended = true;
    let ended = reader.snapshot(12.5, true);
    assert!((ended.position_seconds - 12.5).abs() <= f64::EPSILON);
    assert!(!ended.playing);
}

#[test]
fn playback_stream_state_waits_until_generation_is_started() {
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 0,
        base_seconds: 0.0,
        last_frame_seconds: 0.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: true,
        ended: false,
        failed: false,
    }));
    let generation = lock_playback(&playback).prepare_generation(2.5, 1.0);

    assert_eq!(
        playback_stream_state(&lock_playback(&playback), generation),
        PlaybackStreamState::Waiting
    );

    lock_playback(&playback).start_generation(generation, 2.5);

    assert_eq!(
        playback_stream_state(&lock_playback(&playback), generation),
        PlaybackStreamState::Ready
    );
}

#[test]
fn frame_presentation_state_waits_for_future_video_timestamp() {
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 1,
        base_seconds: 10.0,
        last_frame_seconds: 10.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: true,
        ended: false,
        failed: false,
    }));

    assert_eq!(
        frame_presentation_state(&playback, 1, 10.5),
        PlaybackStreamState::Waiting
    );
}

#[test]
fn frame_presentation_state_allows_due_video_timestamp() {
    let started_at = Instant::now()
        .checked_sub(Duration::from_millis(40))
        .expect("test timestamp should be representable");
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 1,
        base_seconds: 10.0,
        last_frame_seconds: 10.0,
        speed_factor: 1.0,
        started_at,
        playing: true,
        ended: false,
        failed: false,
    }));

    assert_eq!(
        frame_presentation_state(&playback, 1, 10.033),
        PlaybackStreamState::Ready
    );
}

#[test]
fn wait_for_playback_start_returns_stale_when_stop_is_requested() {
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 1,
        base_seconds: 0.0,
        last_frame_seconds: 0.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: false,
        ended: false,
        failed: false,
    }));
    let stop_requested = AtomicBool::new(true);
    let start =
        super::clock::AudioPlaybackStart::new(playback, Arc::new(std::sync::Condvar::new()));

    assert_eq!(
        wait_for_playback_start(&start, &stop_requested, 1),
        PlaybackStreamState::Stale
    );
}

#[test]
fn update_last_frame_seconds_rejects_stale_generations() {
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 2,
        base_seconds: 0.0,
        last_frame_seconds: 0.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: true,
        ended: false,
        failed: false,
    }));

    let updated = update_last_frame_seconds(&playback, 1, 4.0);

    assert!(!updated);
    assert!(lock_playback(&playback).last_frame_seconds.abs() <= f64::EPSILON);
}

#[test]
fn audio_prebuffer_samples_uses_sample_rate_and_channels() {
    let samples = audio_prebuffer_samples(AudioOutputSpec {
        sample_rate: 48_000,
        channels: 2,
    });

    assert_eq!(samples, 2_880);
}

#[test]
fn push_audio_sample_bytes_clamps_samples_and_returns_count() {
    let buffer = Arc::new(Mutex::new(AudioSampleBuffer {
        samples: VecDeque::new(),
        capacity: 4,
        spec: AudioOutputSpec {
            sample_rate: 48_000,
            channels: 1,
        },
        drain: AudioDrainState::default(),
        producer_waiting: false,
    }));
    let samples = [
        2.0_f32.to_le_bytes(),
        (-2.0_f32).to_le_bytes(),
        0.25_f32.to_le_bytes(),
    ]
    .concat();

    let count = push_audio_sample_bytes(&buffer, &samples);

    let queued = {
        let buffer = lock_audio_buffer(&buffer);
        buffer.samples.iter().copied().collect::<Vec<_>>()
    };
    assert_eq!(count, 3);
    assert!((queued[0] - 1.0).abs() <= f32::EPSILON);
    assert!((queued[1] + 1.0).abs() <= f32::EPSILON);
    assert!((queued[2] - 0.25).abs() <= f32::EPSILON);
}

#[test]
fn fill_audio_output_f32_mutes_when_playback_is_paused() {
    let buffer = Arc::new(Mutex::new(AudioSampleBuffer {
        samples: VecDeque::from([0.5, -0.5]),
        capacity: 4,
        spec: AudioOutputSpec {
            sample_rate: 48_000,
            channels: 1,
        },
        drain: AudioDrainState::default(),
        producer_waiting: false,
    }));
    let metrics = PreviewRuntimeMetricsStore::new();
    metrics.begin_generation(1);
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 1,
        base_seconds: 0.0,
        last_frame_seconds: 0.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: false,
        ended: false,
        failed: false,
    }));
    let mut data = [1.0_f32, 1.0];

    let context = callback_context(Arc::clone(&buffer), metrics.clone(), playback, 1);
    fill_audio_output(
        &mut data,
        &context,
        AudioCallbackTiming {
            entered_at: Instant::now(),
            playback_delay: Duration::ZERO,
        },
        std::convert::identity,
    );

    assert!(data.iter().all(|sample| sample.abs() <= f32::EPSILON));
    assert_eq!(lock_audio_buffer(&buffer).samples.len(), 2);
    assert_eq!(metrics.snapshot().audio_output_callbacks, 0);
}

#[test]
fn fill_audio_output_f32_drains_samples_when_playback_is_playing() {
    let buffer = Arc::new(Mutex::new(AudioSampleBuffer {
        samples: VecDeque::from([0.25]),
        capacity: 4,
        spec: AudioOutputSpec {
            sample_rate: 48_000,
            channels: 1,
        },
        drain: AudioDrainState::default(),
        producer_waiting: false,
    }));
    let metrics = PreviewRuntimeMetricsStore::new();
    metrics.begin_generation(1);
    let playback = Arc::new(Mutex::new(PreviewPlaybackClock {
        generation: 1,
        base_seconds: 0.0,
        last_frame_seconds: 0.0,
        speed_factor: 1.0,
        started_at: Instant::now(),
        playing: true,
        ended: false,
        failed: false,
    }));
    let mut data = [0.0_f32, 0.0];

    let context = callback_context(Arc::clone(&buffer), metrics.clone(), playback, 1);
    fill_audio_output(
        &mut data,
        &context,
        AudioCallbackTiming {
            entered_at: Instant::now(),
            playback_delay: Duration::ZERO,
        },
        std::convert::identity,
    );

    assert!((data[0] - 0.25).abs() <= f32::EPSILON);
    assert!(data[1].abs() <= f32::EPSILON);
    assert!(lock_audio_buffer(&buffer).samples.is_empty());
    assert_eq!(metrics.snapshot().audio_output_callbacks, 1);
}

#[test]
fn clamp_seek_seconds_keeps_seek_inside_duration() {
    let seconds = clamp_seek_seconds(12.5, 12.5).expect("seconds");

    assert!((seconds - 12.499).abs() <= f64::EPSILON);
}

#[test]
fn stream_frame_keeps_captured_plan_presentation_and_request_token() {
    use super::decode::{FrameStreamSpec, RenderImageIdentity, read_stream_frame};
    use crate::preview_engine::{PreviewRenderPresentation, rendered_frame_from_bgra_payload};
    use frame_core::aspect::{DisplayRatio, SampleAspectRatio};
    let mut config = preview_config();
    config.source_sample_aspect_ratio = SampleAspectRatio::new(2, 1);
    config.request_token = 41;
    config.max_width = 16;
    config.max_height = 9;
    let plan = preview_plan(&config, 0.5, false, true).unwrap();
    let presentation = PreviewRenderPresentation {
        pixel_aspect_ratio: plan.pixel_aspect_ratio,
        output_raster_aspect_ratio: plan.output_raster_aspect_ratio,
        ..Default::default()
    };
    let spec = FrameStreamSpec {
        presentation,
        request_token: config.request_token,
        width: plan.width,
        height: plan.height,
        fps: config.fps,
        frame_bytes: plan.frame_bytes,
        base_seconds: 0.5,
        speed_factor: 1.0,
        first_frame_index: 0,
        generation: 9,
        spawned_at: Instant::now(),
    };
    // A later request must not relabel bytes already owned by this stream.
    config.request_token = 42;
    config.source_sample_aspect_ratio = SampleAspectRatio::new(1, 2);
    let replacement = preview_plan(&config, 0.5, false, true).unwrap();
    assert_ne!(
        replacement.pixel_aspect_ratio,
        spec.presentation.pixel_aspect_ratio
    );
    let identity = rendered_frame_from_bgra_payload(1, 1, 4, 0, vec![0; 4])
        .unwrap()
        .render_image()
        .id;
    let payload = vec![123; spec.frame_bytes];
    let decoded = read_stream_frame(
        &mut std::io::Cursor::new(payload.clone()),
        &spec,
        0.5,
        RenderImageIdentity {
            image_id: identity,
            content_version: 7,
        },
    )
    .unwrap();
    assert_eq!(decoded.frame.request_token, 41);
    assert_eq!(decoded.frame.presentation, presentation);
    assert_eq!(
        decoded.frame.presentation.output_raster_aspect_ratio,
        DisplayRatio::new(16, 9)
    );
    assert_eq!(
        decoded.frame.presentation.pixel_aspect_ratio,
        DisplayRatio::new(2, 1).unwrap()
    );
    assert_eq!(decoded.frame.timestamp_us, 500_000);
    assert_eq!(decoded.frame.render_image().content_version(), 7);
    assert_eq!(
        decoded.frame.render_image().as_bytes(0),
        Some(payload.as_slice())
    );
}

#[test]
fn effective_preview_speed_factor_tracks_mode_and_source_kind() {
    let mut gpui_config = ConversionConfig::default();
    let mut config = preview_config();
    assert!((super::clock::effective_preview_speed_factor(&config) - 1.0).abs() <= f64::EPSILON);

    gpui_config.speed.enabled = true;
    gpui_config.speed.value = 200;
    config.conversion_config = core_config_from_gpui(&gpui_config);
    assert!((super::clock::effective_preview_speed_factor(&config) - 2.0).abs() <= f64::EPSILON);

    gpui_config.speed.value = 25;
    config.conversion_config = core_config_from_gpui(&gpui_config);
    assert!((super::clock::effective_preview_speed_factor(&config) - 0.25).abs() <= f64::EPSILON);

    config.source_kind = PreviewSourceKind::Audio;
    gpui_config.speed.value = 150;
    config.conversion_config = core_config_from_gpui(&gpui_config);
    assert!((super::clock::effective_preview_speed_factor(&config) - 1.5).abs() <= f64::EPSILON);

    config.source_kind = PreviewSourceKind::Image;
    assert!((super::clock::effective_preview_speed_factor(&config) - 1.0).abs() <= f64::EPSILON);

    config.source_kind = PreviewSourceKind::Video;
    gpui_config.processing_mode = crate::settings::ProcessingMode::Copy;
    config.conversion_config = core_config_from_gpui(&gpui_config);
    assert!((super::clock::effective_preview_speed_factor(&config) - 1.0).abs() <= f64::EPSILON);
}

#[test]
fn playback_reader_and_stream_timestamps_scale_with_preview_speed() {
    let fast_reader = PreviewPlaybackReader {
        clock: Arc::new(Mutex::new(PreviewPlaybackClock {
            generation: 1,
            base_seconds: 3.0,
            last_frame_seconds: 3.0,
            speed_factor: 2.0,
            started_at: Instant::now()
                .checked_sub(Duration::from_millis(500))
                .unwrap(),
            playing: true,
            ended: false,
            failed: false,
        })),
    };
    let fast_elapsed = lock_playback(&fast_reader.clock).elapsed_source_seconds();
    assert!(
        (4.0..5.0).contains(&fast_elapsed),
        "2.0x playback over ~500ms from 3.0s should reach ~4.0s, got {fast_elapsed}"
    );
    let fast_snapshot = fast_reader.snapshot(12.0, true);
    assert!((4.0..5.0).contains(&fast_snapshot.position_seconds));

    let slow_reader = PreviewPlaybackReader {
        clock: Arc::new(Mutex::new(PreviewPlaybackClock {
            generation: 1,
            base_seconds: 3.0,
            last_frame_seconds: 3.0,
            speed_factor: 0.5,
            started_at: Instant::now()
                .checked_sub(Duration::from_millis(800))
                .unwrap(),
            playing: true,
            ended: false,
            failed: false,
        })),
    };
    let slow_elapsed = lock_playback(&slow_reader.clock).elapsed_source_seconds();
    assert!(
        (3.35..3.75).contains(&slow_elapsed),
        "0.5x playback over ~800ms from 3.0s should stay around 3.4s, got {slow_elapsed}"
    );
    let slow_snapshot = slow_reader.snapshot(12.0, true);
    assert!((3.35..3.75).contains(&slow_snapshot.position_seconds));

    lock_playback(&slow_reader.clock).playing = false;
    let paused = slow_reader.snapshot(12.0, false);
    assert!((paused.position_seconds - 3.0).abs() <= f64::EPSILON);

    lock_playback(&fast_reader.clock).speed_factor = 4.0;
    let fast_playing = fast_reader.snapshot(12.0, true);
    assert!(
        (5.0..7.0).contains(&fast_playing.position_seconds),
        "4.0x playback over ~500ms from 3.0s should reach ~5.0s, got {}",
        fast_playing.position_seconds
    );

    lock_playback(&fast_reader.clock).ended = true;
    let ended = fast_reader.snapshot(4.2, true);
    assert!((ended.position_seconds - 4.2).abs() <= f64::EPSILON);
    assert!(!ended.playing);

    assert!(
        (super::video_stream::stream_frame_timestamp_seconds(4.0, 30, 30, 2.0) - 6.0).abs()
            <= f64::EPSILON
    );
    assert!(
        (super::video_stream::stream_frame_timestamp_seconds(4.0, 30, 30, 0.5) - 4.5).abs()
            <= f64::EPSILON
    );
    assert!(
        (super::video_stream::stream_frame_timestamp_seconds(4.0, 15, 30, 1.5) - 4.75).abs()
            <= f64::EPSILON
    );
}
