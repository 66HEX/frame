use super::*;

fn config() -> ConversionConfig {
    crate::conversion_runner::core_config_from_gpui(&crate::settings::ConversionConfig::default())
}

#[test]
fn stabilization_disabled_never_starts_a_capability_process() {
    check_support(&config(), "/definitely/missing/ffmpeg", || panic!("unused")).unwrap();
}

#[test]
fn stabilization_enabled_fails_closed_if_runtime_cannot_be_verified() {
    let mut config = config();
    config.video_filters.stabilization_enabled = true;
    let error = check_support(&config, "/definitely/missing/ffmpeg", || false).unwrap_err();
    assert!(error.to_string().contains("Could not verify"));
}

#[cfg(unix)]
#[test]
fn stabilization_checks_actual_complete_filter_listing_before_export() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = crate::bounded_process::serial_test_processes();
    let path = std::env::temp_dir().join(format!(
        "frame-stabilization-listing-{}",
        std::process::id()
    ));
    let mut config = config();
    config.video_filters.stabilization_enabled = true;
    for (body, expected) in [
        (
            "printf 'Filters:\n .. deshake V->V Stabilize video.\n'",
            None,
        ),
        (
            "printf 'Filters:\n .. null V->V Pass video.\n'",
            Some("does not support"),
        ),
        ("printf 'Filters:\n .. deshake V'", Some("Could not verify")),
        (
            "printf 'Filters:\n .. deshake V->V Stabilize video.\n'; exit 3",
            Some("Could not verify"),
        ),
    ] {
        std::fs::write(
            &path,
            format!("#!/bin/sh\n[ \"$1\" = -filters ] || exit 12\n{body}\n"),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        let result = check_support(&config, path.to_str().unwrap(), || false);
        if let Some(expected) = expected {
            let error = result.unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
        } else {
            result.unwrap();
        }
    }
    std::fs::remove_file(path).unwrap();
}

mod runtime;

#[cfg(unix)]
mod controlled {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};

    struct FakeRuntime(PathBuf);

    impl FakeRuntime {
        fn new(body: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "frame-stabilization-controlled-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::write(
                &path,
                format!("#!/bin/sh\n[ \"$1\" = -filters ] || exit 12\n{body}\n"),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            Self(path)
        }

        fn executable(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }

    impl Drop for FakeRuntime {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
            let _ = fs::remove_file(self.0.with_extension("started"));
        }
    }

    #[test]
    fn missing_subtitle_filter_only_blocks_burn_in() {
        let _serial = crate::bounded_process::serial_test_processes();
        let runtime = FakeRuntime::new("printf 'Filters:\\n .. null V->V Pass video.\\n'");
        let mut config = config();
        config.subtitle_burn_path = Some("captions.srt".into());
        let error = check_support(&config, runtime.executable(), || false).unwrap_err();
        assert!(error.to_string().contains("subtitle burn-in"));
        config.subtitle_burn_path = None;
        config.selected_subtitle_tracks.push(1);
        check_support(&config, "/unused", || panic!("unused")).unwrap();
        config.subtitle_burn_path = Some("   ".into());
        check_support(&config, "/unused", || panic!("unused")).unwrap();
        config.subtitle_burn_path = Some("captions.srt".into());
        let video_container = std::mem::replace(&mut config.container, "wav".into());
        check_support(&config, "/unused", || panic!("unused")).unwrap();
        config.container = video_container;
        let runtime =
            FakeRuntime::new("printf 'Filters:\\n .. subtitles V->V Render subtitles.\\n'");
        check_support(&config, runtime.executable(), || false).unwrap();
    }

    #[test]
    fn stabilization_missing_capability_does_not_emit_export_lifecycle_events() {
        let _serial = crate::bounded_process::serial_test_processes();
        let runtime = FakeRuntime::new("printf 'Filters:\\n .. null V->V Pass video.\\n'");
        let mut config = config();
        config.video_filters.stabilization_enabled = true;
        let controller = ConversionProcessController::default();
        let mut events = Vec::new();
        let result = check_with_control(
            &config,
            runtime.executable(),
            "stabilization",
            &controller,
            &mut |event| events.push(event),
        );
        assert!(result.unwrap_err().to_string().contains("does not support"));
        assert!(events.is_empty());
        assert_eq!(controller.active_pid("stabilization"), None);
    }

    #[test]
    fn stabilization_cancelled_listing_cannot_proceed_and_frees_the_next_check() {
        let _serial = crate::bounded_process::serial_test_processes();
        let mut config = config();
        config.video_filters.stabilization_enabled = true;
        let runtime = FakeRuntime::new(": > \"$0.started\"; exec sleep 30");
        let marker = runtime.0.with_extension("started");
        let controller = ConversionProcessController::default();
        let worker_controller = controller.clone();
        let cancel = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(3);
            while !marker.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            let started = marker.exists();
            let cancellation = Instant::now();
            worker_controller.cancel_task("stabilization").unwrap();
            (started, cancellation)
        });
        let mut events = Vec::new();
        let result = check_with_control(
            &config,
            runtime.executable(),
            "stabilization",
            &controller,
            &mut |event| events.push(event),
        );
        let (started, cancellation) = cancel.join().unwrap();
        assert!(started, "listing fixture never started");
        assert!(cancellation.elapsed() < Duration::from_secs(2));
        assert!(!result.unwrap());
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, ConversionEvent::Cancelled(_)))
                .count(),
            1
        );
        assert!(events.iter().all(|event| {
            event.id() == "stabilization"
                && matches!(
                    event,
                    ConversionEvent::Log(_) | ConversionEvent::Cancelled(_)
                )
        }));
        assert!(!controller.is_cancelled("stabilization"));
        assert_eq!(controller.active_pid("stabilization"), None);

        let available =
            FakeRuntime::new("printf 'Filters:\\n .. deshake V->V Stabilize video.\\n'");
        let mut retry_events = Vec::new();
        assert!(
            check_with_control(
                &config,
                available.executable(),
                "stabilization",
                &controller,
                &mut |event| retry_events.push(event),
            )
            .unwrap()
        );
        assert!(retry_events.is_empty());
    }

    fn all_optional_filters_listing() -> String {
        [
            "deshake",
            "subtitles",
            "lut3d",
            "cas",
            "atadenoise",
            "nlmeans",
            "deblock",
            "fieldmatch",
            "decimate",
            "lenscorrection",
            "delogo",
            "setpts",
            "fade",
            "atempo",
            "afade",
            "dynaudnorm",
            "silenceremove",
            "adeclick",
        ]
        .into_iter()
        .fold(String::new(), |mut acc, name| {
            use std::fmt::Write;
            let _ = writeln!(acc, " .. {name} V->V Optional filter.");
            acc
        })
    }

    fn listing_without(omitted: &str) -> String {
        let needle = format!(" {omitted} ");
        all_optional_filters_listing()
            .lines()
            .filter(|line| !line.contains(&needle))
            .fold(String::new(), |mut acc, line| {
                acc.push_str(line);
                acc.push('\n');
                acc
            })
    }

    type MissingFilterCase = (&'static str, fn(&mut ConversionConfig), &'static str);

    fn missing_restoration_filter_cases() -> [MissingFilterCase; 6] {
        [
            (
                "cas",
                |c| {
                    c.video_filters.sharpen.enabled = true;
                    c.video_filters.sharpen_mode = frame_core::types::SharpenMode::Adaptive;
                },
                "adaptive sharpening",
            ),
            (
                "atadenoise",
                |c| {
                    c.video_filters.denoise_enabled = true;
                    c.video_filters.denoise_mode = frame_core::types::DenoiseMode::Temporal;
                },
                "temporal denoising",
            ),
            (
                "nlmeans",
                |c| {
                    c.video_filters.denoise_enabled = true;
                    c.video_filters.denoise_mode = frame_core::types::DenoiseMode::HighQuality;
                },
                "high-quality denoising",
            ),
            (
                "deblock",
                |c| c.video_filters.deblock.enabled = true,
                "deblocking",
            ),
            (
                "fieldmatch",
                |c| c.video_filters.detelecine_enabled = true,
                "inverse telecine",
            ),
            (
                "decimate",
                |c| c.video_filters.detelecine_enabled = true,
                "inverse telecine",
            ),
        ]
    }

    fn missing_effect_filter_cases() -> [MissingFilterCase; 5] {
        [
            (
                "lut3d",
                |c| {
                    c.lut3d = Some(frame_core::types::Lut3dConfig {
                        enabled: true,
                        path: "/tmp/film.cube".into(),
                        ..Default::default()
                    });
                },
                "3D LUT",
            ),
            (
                "lenscorrection",
                |c| {
                    c.video_filters.lens_correction = frame_core::types::LensCorrectionConfig {
                        enabled: true,
                        k1: -20,
                        k2: 0,
                    };
                },
                "lens distortion correction",
            ),
            (
                "delogo",
                |c| c.video_filters.delogo.enabled = true,
                "logo removal",
            ),
            (
                "setpts",
                |c| {
                    c.speed = frame_core::types::FilterValue {
                        enabled: true,
                        value: 150,
                    };
                },
                "setpts",
            ),
            (
                "fade",
                |c| c.video_filters.fade_in_tenths.enabled = true,
                "video fade",
            ),
        ]
    }

    fn missing_audio_filter_cases() -> [MissingFilterCase; 5] {
        [
            (
                "atempo",
                |c| {
                    c.container = "mp3".into();
                    c.speed = frame_core::types::FilterValue {
                        enabled: true,
                        value: 150,
                    };
                },
                "atempo",
            ),
            (
                "afade",
                |c| c.audio_filters.fade_out_tenths.enabled = true,
                "audio fade",
            ),
            (
                "dynaudnorm",
                |c| c.audio_filters.dynamic_normalize_enabled = true,
                "dynaudnorm",
            ),
            (
                "silenceremove",
                |c| c.audio_filters.silence_remove.enabled = true,
                "silence removal",
            ),
            (
                "adeclick",
                |c| c.audio_filters.de_click.enabled = true,
                "de-click",
            ),
        ]
    }

    #[test]
    fn missing_each_new_optional_filter_blocks_export_with_clear_error() {
        let _serial = crate::bounded_process::serial_test_processes();
        let all_filters = FakeRuntime::new(&format!(
            "printf 'Filters:\\n{}'",
            all_optional_filters_listing()
        ));

        for (filter_name, configure, expected_snippet) in missing_restoration_filter_cases()
            .into_iter()
            .chain(missing_effect_filter_cases())
            .chain(missing_audio_filter_cases())
        {
            let mut cfg = config();
            configure(&mut cfg);
            check_support(&cfg, all_filters.executable(), || false)
                .unwrap_or_else(|e| panic!("{filter_name} should succeed with full listing: {e}"));

            let missing = FakeRuntime::new(&format!(
                "printf 'Filters:\\n{}'",
                listing_without(filter_name)
            ));
            let err = check_support(&cfg, missing.executable(), || false)
                .expect_err(&format!("{filter_name} should fail when missing"))
                .to_string();
            assert!(
                err.contains(expected_snippet),
                "{filter_name} error {err:?} missing {expected_snippet:?}"
            );
        }
    }

    #[test]
    fn preflight_gates_filters_by_image_audio_only_copy_and_noop_states() {
        let _serial = crate::bounded_process::serial_test_processes();
        let empty = FakeRuntime::new("printf 'Filters:\\n .. null V->V Pass.\\n'");

        // Neutral/no-op settings do not spawn capability checks.
        let mut noop = config();
        noop.video_filters.lens_correction = frame_core::types::LensCorrectionConfig {
            enabled: true,
            k1: 0,
            k2: 0,
        };
        noop.lut3d = Some(frame_core::types::Lut3dConfig {
            enabled: true,
            path: "   ".into(),
            ..Default::default()
        });
        noop.speed = frame_core::types::FilterValue {
            enabled: true,
            value: 100,
        };
        check_support(&noop, "/unused", || panic!("unused")).unwrap();

        // Image output ignores video-frame-only and audio filters, but enforces image visual filters.
        let mut image_ignored = config();
        image_ignored.container = "png".into();
        image_ignored.video_filters.stabilization_enabled = true;
        image_ignored.video_filters.detelecine_enabled = true;
        image_ignored.video_filters.denoise_enabled = true;
        image_ignored.video_filters.denoise_mode = frame_core::types::DenoiseMode::Temporal;
        image_ignored.video_filters.fade_in_tenths.enabled = true;
        image_ignored.speed = frame_core::types::FilterValue {
            enabled: true,
            value: 150,
        };
        image_ignored.audio_filters.dynamic_normalize_enabled = true;
        image_ignored.audio_filters.silence_remove.enabled = true;
        image_ignored.audio_filters.de_click.enabled = true;
        image_ignored.audio_filters.fade_in_tenths.enabled = true;
        check_support(&image_ignored, "/unused", || panic!("unused")).unwrap();

        let mut image_lut = config();
        image_lut.container = "png".into();
        image_lut.lut3d = Some(frame_core::types::Lut3dConfig {
            enabled: true,
            path: "/tmp/film.cube".into(),
            ..Default::default()
        });
        assert!(
            check_support(&image_lut, empty.executable(), || false)
                .unwrap_err()
                .to_string()
                .contains("3D LUT")
        );

        // Audio-only output ignores all visual filters, including lut3d/delogo/setpts/fade.
        let mut audio_ignored = config();
        audio_ignored.container = "mp3".into();
        audio_ignored.lut3d = Some(frame_core::types::Lut3dConfig {
            enabled: true,
            path: "/tmp/film.cube".into(),
            ..Default::default()
        });
        audio_ignored.video_filters.deblock.enabled = true;
        audio_ignored.video_filters.delogo.enabled = true;
        audio_ignored.video_filters.lens_correction.enabled = true;
        audio_ignored.video_filters.lens_correction.k1 = 20;
        audio_ignored.video_filters.fade_in_tenths.enabled = true;
        audio_ignored.subtitle_burn_path = Some("sub.srt".into());
        check_support(&audio_ignored, "/unused", || panic!("unused")).unwrap();

        // Stream copy ignores filters for the copied stream(s).
        let mut copy_video = config();
        copy_video.processing_mode = "copyVideo".into();
        copy_video.video_filters.delogo.enabled = true;
        copy_video.video_filters.deblock.enabled = true;
        copy_video.lut3d = Some(frame_core::types::Lut3dConfig {
            enabled: true,
            path: "/tmp/film.cube".into(),
            ..Default::default()
        });
        check_support(&copy_video, "/unused", || panic!("unused")).unwrap();

        let mut copy_audio = config();
        copy_audio.processing_mode = "copyAudio".into();
        copy_audio.audio_filters.dynamic_normalize_enabled = true;
        copy_audio.audio_filters.silence_remove.enabled = true;
        copy_audio.audio_filters.de_click.enabled = true;
        copy_audio.audio_filters.fade_in_tenths.enabled = true;
        check_support(&copy_audio, "/unused", || panic!("unused")).unwrap();
    }
}
