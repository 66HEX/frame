//! Exercise each persisted effect independently through the normal export plan.
use super::*;
use frame_core::{
    args::pin_loudnorm_two_pass,
    types::{
        AudioFiltersConfig, DeinterlaceMode, DelogoConfig, DenoiseMode, FilterStrength,
        FilterValue, LensCorrectionConfig, LoudnormPreset, Lut3dConfig, Lut3dInterpolation,
        SharpenMode, VideoFiltersConfig,
    },
};

const fn enabled<T>(value: T) -> FilterValue<T> {
    FilterValue {
        enabled: true,
        value,
    }
}

type Effect<T> = (&'static str, fn(&mut T));

fn video_effects() -> Vec<Effect<VideoFiltersConfig>> {
    vec![
        ("baseline", |_| {}),
        ("brightness", |f| f.color.brightness = enabled(29)),
        ("contrast", |f| f.color.contrast = enabled(155)),
        ("saturation", |f| f.color.saturation = enabled(155)),
        ("gamma", |f| f.color.gamma = enabled(180)),
        ("hue", |f| f.hue = enabled(49)),
        ("temperature", |f| f.temperature = enabled(4000)),
        ("sharpen", |f| f.sharpen = enabled(70)),
        ("sharpen-cas-adaptive", |f| {
            f.sharpen = enabled(85);
            f.sharpen_mode = SharpenMode::Adaptive;
        }),
        ("sharpen-cas-max", |f| {
            f.sharpen = enabled(100);
            f.sharpen_mode = SharpenMode::Adaptive;
        }),
        ("gaussian-blur", |f| f.gaussian_blur = enabled(34)),
        ("stabilization", |f| f.stabilization_enabled = true),
        ("denoise-low", |f| {
            f.denoise_enabled = true;
            f.denoise_strength = FilterStrength::Low;
        }),
        ("denoise-medium", |f| f.denoise_enabled = true),
        ("denoise-high", |f| {
            f.denoise_enabled = true;
            f.denoise_strength = FilterStrength::High;
        }),
        ("denoise-temporal", |f| {
            f.denoise_enabled = true;
            f.denoise_mode = DenoiseMode::Temporal;
            f.denoise_strength = FilterStrength::Medium;
        }),
        ("denoise-high-quality", |f| {
            f.denoise_enabled = true;
            f.denoise_mode = DenoiseMode::HighQuality;
            f.denoise_strength = FilterStrength::Low;
        }),
        ("deband", |f| f.deband = enabled(82)),
        ("deblock", |f| f.deblock = enabled(60)),
        ("lens-correction", |f| {
            f.lens_correction = LensCorrectionConfig {
                enabled: true,
                k1: -25,
                k2: 10,
            };
        }),
        ("delogo", |f| {
            f.delogo = DelogoConfig {
                enabled: true,
                x: 24,
                y: 24,
                width: 48,
                height: 32,
            };
        }),
        ("vignette", |f| f.vignette = enabled(65)),
        ("fade-in-out", |f| {
            f.fade_in_tenths = enabled(2);
            f.fade_out_tenths = enabled(2);
        }),
        ("grayscale", |f| f.grayscale = true),
        ("deinterlace-auto", |f| {
            f.deinterlace = DeinterlaceMode::Auto;
        }),
        ("deinterlace-on", |f| f.deinterlace = DeinterlaceMode::On),
    ]
}

fn audio_effects() -> Vec<Effect<AudioFiltersConfig>> {
    vec![
        ("baseline", |_| {}),
        ("compressor-low", |f| {
            f.compressor_enabled = true;
            f.compressor_strength = FilterStrength::Low;
        }),
        ("compressor-medium", |f| f.compressor_enabled = true),
        ("compressor-high", |f| {
            f.compressor_enabled = true;
            f.compressor_strength = FilterStrength::High;
        }),
        ("audio-fade-in-out", |f| {
            f.fade_in_tenths = enabled(2);
            f.fade_out_tenths = enabled(2);
        }),
        ("limiter", |f| f.limiter = enabled(-10)),
        ("bass", |f| f.bass = enabled(10)),
        ("treble", |f| f.treble = enabled(-9)),
        ("high-pass", |f| f.high_pass = enabled(700)),
        ("low-pass", |f| f.low_pass = enabled(2500)),
        ("noise-reduction", |f| f.noise_reduction = enabled(20)),
        ("de-esser", |f| f.de_esser = enabled(65)),
        ("stereo-width", |f| f.stereo_width = enabled(35)),
        ("normalize", |_| {}),
        ("volume", |_| {}),
    ]
}

fn decoded_pair(
    tools: &Toolchain,
    source: &Path,
    config: &ConversionConfig,
    sandbox: &Sandbox,
    name: &str,
    decode_args: &[&str],
) -> TestResult<[Vec<u8>; 2]> {
    let metadata = probe_media(tools, source)?;
    let input = path_arg(source);
    validate_task_input(&input, config).map_err(|e| e.to_string())?;
    let mut results = [Vec::new(), Vec::new()];
    for (index, result) in results.iter_mut().enumerate() {
        let output = sandbox.path(&format!("{name}-{index}.{}", config.container));
        let plan = build_ffmpeg_args(&input, &path_arg(&output), config, &metadata)
            .map_err(|e| e.to_string())?;
        if index == 0 {
            run_tool(&tools.ffmpeg, &plan)?;
        } else {
            tools.native("convert", &plan)?;
        }
        let mut decode = args(&["-v", "error", "-i", &path_arg(&output)]);
        decode.extend(args(decode_args));
        decode.push("pipe:1".into());
        *result = run_tool_output(&tools.ffmpeg, &decode)?;
    }
    Ok(results)
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn every_video_effect_matches_the_reference_raster() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("video_effects")?;
    let source = sandbox.path("shaking-interlaced.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "nullsrc=s=320x224:r=15:d=0.8,geq=lum='16+205*gt(mod(floor(X/6)*31+floor(Y/5)*17+floor(X/13)*floor(Y/12),13),6)+mod(X*3+Y*7,11)':cb='64+mod(X,128)':cr='192-mod(Y,128)'",
            "-vf",
            "crop=256:192:x=32+8*sin(n*0.4):y=16+7*cos(n*0.6),setfield=tff",
            "-c:v",
            "ffv1",
            &path_arg(&source),
        ]),
    )?;
    let mut baseline = Vec::new();
    for (name, apply) in video_effects() {
        let mut config = video_config("mkv", "libx264", "aac");
        config.crf = 0;
        config.pixel_format = "yuv420p".into();
        apply(&mut config.video_filters);
        let [expected, actual] = decoded_pair(
            &tools,
            &source,
            &config,
            &sandbox,
            name,
            &[
                "-map",
                "0:v:0",
                "-fps_mode",
                "passthrough",
                "-pix_fmt",
                "yuv420p",
                "-f",
                "rawvideo",
            ],
        )?;
        rms_raster_error_within(&expected, &actual, name)?;
        if name == "baseline" {
            baseline = expected;
        } else {
            assert!(
                expected != baseline,
                "{name} did not change the reference fixture"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn every_audio_effect_matches_the_reference_waveform() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("audio_effects")?;
    let source = sandbox.path("stereo.wav");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.57*sin(2*PI*100*t)+0.36*sin(2*PI*7200*t)|0.41*cos(2*PI*300*t)+0.4*sin(2*PI*6400*t):s=48000:d=0.7",
            "-c:a",
            "pcm_s16le",
            &path_arg(&source),
        ]),
    )?;
    let mut baseline = Vec::new();
    for (name, apply) in audio_effects() {
        let mut config = audio_config("wav", "pcm_s16le");
        config.selected_audio_tracks = vec![0];
        apply(&mut config.audio_filters);
        if name == "normalize" {
            config.audio_normalize = true;
        }
        if name == "volume" {
            config.audio_volume = 73.0;
        }
        let [expected, actual] = decoded_pair(
            &tools,
            &source,
            &config,
            &sandbox,
            name,
            &["-map", "0:a:0", "-ar", "48000", "-f", "s16le"],
        )?;
        // Two sample levels RMS allow alternate SIMD rounding.
        rms_pcm_error_within(&expected, &actual, 4, name)?;
        if name == "baseline" {
            baseline = expected;
        } else {
            assert!(
                expected != baseline,
                "{name} did not change the reference fixture"
            );
        }
    }
    Ok(())
}

fn rms_pcm_error_within(
    expected: &[u8],
    actual: &[u8],
    max_rms_sq: u64,
    label: &str,
) -> TestResult {
    if expected.is_empty() || expected.len() != actual.len() || !expected.len().is_multiple_of(2) {
        return Err(format!(
            "{label} PCM size mismatch: expected {}, actual {}",
            expected.len(),
            actual.len()
        ));
    }
    let sample = |chunk: &[u8]| i16::from_le_bytes([chunk[0], chunk[1]]);
    let error: u64 = expected
        .chunks_exact(2)
        .zip(actual.chunks_exact(2))
        .map(|(a, b)| u64::from(sample(a).abs_diff(sample(b))).pow(2))
        .sum();
    let count = (expected.len() / 2) as u64;
    if error > count * max_rms_sq {
        return Err(format!(
            "{label} PCM mismatch: squared error {error} > {}",
            count * max_rms_sq
        ));
    }
    Ok(())
}

fn rms_raster_error_within(expected: &[u8], actual: &[u8], label: &str) -> TestResult {
    if expected.is_empty() || expected.len() != actual.len() {
        return Err(format!(
            "{label} raster size mismatch: expected {}, actual {}",
            expected.len(),
            actual.len()
        ));
    }
    let error: u64 = expected
        .iter()
        .zip(actual)
        .map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2))
        .sum();
    if error > expected.len() as u64 {
        return Err(format!(
            "{label} raster mismatch: squared error {error} > {}",
            expected.len()
        ));
    }
    Ok(())
}

fn measure_integrated_lufs(tools: &Toolchain, wav_path: &Path) -> TestResult<f64> {
    let probe = Command::new(&tools.ffmpeg)
        .args(args(&[
            "-hide_banner",
            "-nostats",
            "-i",
            &path_arg(wav_path),
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json",
            "-f",
            "null",
            "-",
        ]))
        .output()
        .map_err(|error| error.to_string())?;
    let stderr = String::from_utf8_lossy(&probe.stderr);
    let start = stderr
        .rfind('{')
        .ok_or_else(|| format!("missing loudnorm JSON output in stderr: {stderr}"))?;
    let end = stderr[start..]
        .rfind('}')
        .map(|offset| start + offset)
        .ok_or_else(|| format!("unterminated loudnorm JSON in stderr: {stderr}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&stderr[start..=end]).map_err(|error| error.to_string())?;
    let input_i = json["input_i"]
        .as_str()
        .ok_or_else(|| format!("missing input_i string in loudnorm JSON: {json}"))?;
    input_i
        .parse::<f64>()
        .map_err(|error| format!("invalid input_i '{input_i}': {error}"))
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn lut3d_cube_transforms_colors_and_matches_reference() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("lut3d_cube")?;
    let source = sandbox.path("red.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=64x64:r=10:d=0.3",
            "-c:v",
            "ffv1",
            &path_arg(&source),
        ]),
    )?;

    let lut_path = sandbox.path("swap-rb.cube");
    // Identity grid on (r,g,b) in [0,1]^3 with R and B outputs swapped.
    fs::write(
        &lut_path,
        "\
TITLE \"SwapRB\"
LUT_3D_SIZE 2
0.0 0.0 0.0
0.0 0.0 1.0
0.0 1.0 0.0
0.0 1.0 1.0
1.0 0.0 0.0
1.0 0.0 1.0
1.0 1.0 0.0
1.0 1.0 1.0
",
    )
    .map_err(|error| error.to_string())?;

    let mut config = video_config("mkv", "libx264", "aac");
    config.crf = 0;
    config.pixel_format = "yuv420p".into();
    config.lut3d = Some(Lut3dConfig {
        enabled: true,
        path: path_arg(&lut_path),
        interpolation: Lut3dInterpolation::Trilinear,
    });

    let [expected, actual] = decoded_pair(
        &tools,
        &source,
        &config,
        &sandbox,
        "lut3d",
        &[
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
        ],
    )?;
    rms_raster_error_within(&expected, &actual, "lut3d")?;
    let center = (32 * 64 + 32) * 3;
    let r = actual[center];
    let b = actual[center + 2];
    assert!(
        b > 200 && r < 40,
        "expected red->blue channel swap via .cube LUT, got rgb=({r}, {}, {b})",
        actual[center + 1]
    );
    Ok(())
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn detelecine_restores_progressive_film_cadence() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("detelecine")?;
    let source = sandbox.path("telecined.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=160x120:r=24000/1001:d=0.7,geq=lum='20+200*lt(abs(X-mod(T*120,160)),16)':cb=128:cr=128",
            "-vf",
            "telecine=pattern=23,setfield=tff",
            "-c:v",
            "ffv1",
            &path_arg(&source),
        ]),
    )?;
    let src_probe = probe_media(&tools, &source)?;
    let frame_bytes = 160 * 120 * 3 / 2;
    let src_raw = run_tool_output(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(&source),
            "-map",
            "0:v:0",
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "rawvideo",
            "pipe:1",
        ]),
    )?;
    let src_frames = src_raw.len() / frame_bytes;

    let mut config = video_config("mkv", "libx264", "aac");
    config.crf = 0;
    config.pixel_format = "yuv420p".into();
    config.video_filters.detelecine_enabled = true;

    let input = path_arg(&source);
    let mut decoded = Vec::new();
    for index in 0..2 {
        let out = sandbox.path(&format!("detelecine-{index}.mkv"));
        let plan = build_ffmpeg_args(&input, &path_arg(&out), &config, &src_probe)
            .map_err(|error| error.to_string())?;
        if index == 0 {
            run_tool(&tools.ffmpeg, &plan)?;
        } else {
            tools.native("convert", &plan)?;
        }
        let raw = run_tool_output(
            &tools.ffmpeg,
            &args(&[
                "-v",
                "error",
                "-i",
                &path_arg(&out),
                "-map",
                "0:v:0",
                "-fps_mode",
                "passthrough",
                "-pix_fmt",
                "yuv420p",
                "-f",
                "rawvideo",
                "pipe:1",
            ]),
        )?;
        decoded.push(raw);
    }
    rms_raster_error_within(&decoded[0], &decoded[1], "detelecine")?;

    let out_frames = decoded[1].len() / frame_bytes;
    assert!(
        out_frames < src_frames && (out_frames * 5) <= (src_frames * 4 + 2),
        "expected ~4/5 detelecine decimation: src={src_frames}, out={out_frames}"
    );
    Ok(())
}

fn rms_window(buf: &[u8], start_sample: usize, count: usize) -> f64 {
    let slice = &buf[start_sample * 2..(start_sample + count) * 2];
    let sum_sq: f64 = slice
        .chunks_exact(2)
        .map(|chunk| {
            let v = f64::from(i16::from_le_bytes([chunk[0], chunk[1]]));
            v * v
        })
        .sum();
    let sample_count = f64::from(u32::try_from(count).unwrap_or(u32::MAX));
    (sum_sq / sample_count).sqrt()
}

fn pcm_bytes_to_seconds(bytes: usize, bytes_per_second: u32) -> f64 {
    f64::from(u32::try_from(bytes).unwrap_or(u32::MAX)) / f64::from(bytes_per_second)
}

fn decode_mono_s16le(tools: &Toolchain, path: &Path) -> TestResult<Vec<u8>> {
    run_tool_output(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(path),
            "-map",
            "0:a:0",
            "-ar",
            "48000",
            "-f",
            "s16le",
            "pipe:1",
        ]),
    )
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn speed_and_trim_synchronize_video_audio_and_fade_durations() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("speed_trim_fade")?;
    let source = sandbox.path("av.mkv");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x120:r=20:d=2.0",
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.45*sin(2*PI*440*t)|0.45*sin(2*PI*440*t):s=48000:d=2.0",
            "-c:v",
            "ffv1",
            "-c:a",
            "pcm_s16le",
            &path_arg(&source),
        ]),
    )?;
    let metadata = probe_media(&tools, &source)?;
    let audio_track = metadata
        .audio_tracks
        .first()
        .map(|track| track.index)
        .ok_or("missing audio track in av.mkv")?;
    let input = path_arg(&source);

    let mut fast = video_config("mkv", "libx264", "pcm_s16le");
    fast.crf = 18;
    fast.selected_audio_tracks = vec![audio_track];
    fast.start_time = Some("0.400".into());
    fast.end_time = Some("1.600".into());
    fast.speed = enabled(200);
    fast.video_filters.fade_in_tenths = enabled(2);
    fast.video_filters.fade_out_tenths = enabled(2);
    fast.audio_filters.fade_in_tenths = enabled(2);
    fast.audio_filters.fade_out_tenths = enabled(2);

    let out_fast_ref = sandbox.path("fast-ref.mkv");
    let out_fast_native = sandbox.path("fast-native.mkv");
    let plan_ref = build_ffmpeg_args(&input, &path_arg(&out_fast_ref), &fast, &metadata)
        .map_err(|error| error.to_string())?;
    let plan_native = build_ffmpeg_args(&input, &path_arg(&out_fast_native), &fast, &metadata)
        .map_err(|error| error.to_string())?;
    run_tool(&tools.ffmpeg, &plan_ref)?;
    tools.native("convert", &plan_native)?;

    let fast_probe = probe_media(&tools, &out_fast_native)?;
    let fast_duration = fast_probe
        .duration
        .as_deref()
        .and_then(|value| value.parse::<f64>().ok())
        .ok_or_else(|| format!("missing fast_probe duration: {:?}", fast_probe.duration))?;
    assert!(
        (fast_duration - 0.6).abs() < 0.12,
        "expected ~0.6s for 1.2s trim at 2.0x speed, got {fast_duration}"
    );

    assert_video_fade_luma(&tools, &out_fast_native)?;

    let pcm_ref = decode_mono_s16le(&tools, &out_fast_ref)?;
    let pcm_native = decode_mono_s16le(&tools, &out_fast_native)?;
    assert!(
        pcm_ref.len().min(pcm_native.len()) > 48_000,
        "unexpectedly short sped-up audio PCM"
    );
    let total_samples = pcm_native.len() / 2;
    let start_rms = rms_window(&pcm_native, 0, 800);
    let mid_rms = rms_window(&pcm_native, total_samples / 2, 1600);
    let end_rms = rms_window(&pcm_native, total_samples - 800, 800);
    assert!(
        start_rms < 1200.0 && mid_rms > 5000.0 && end_rms < 2500.0,
        "expected audio fade curve, got start_rms={start_rms:.1}, mid={mid_rms:.1}, end={end_rms:.1}"
    );
    verify_quarter_speed_audio_only(&tools, &sandbox)
}

fn assert_video_fade_luma(tools: &Toolchain, video_path: &Path) -> TestResult {
    let frame_size = 160 * 120;
    let luma = run_tool_output(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(video_path),
            "-map",
            "0:v:0",
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "gray",
            "-f",
            "rawvideo",
            "pipe:1",
        ]),
    )?;
    let frame_count = luma.len() / frame_size;
    assert!(
        (10..=15).contains(&frame_count),
        "expected ~12 video frames at 20fps * 0.6s, got {frame_count}"
    );
    let avg_luma = |frame_idx: usize| -> f64 {
        let slice = &luma[frame_idx * frame_size..(frame_idx + 1) * frame_size];
        slice.iter().map(|&px| f64::from(px)).sum::<f64>() / f64::from(160_u32 * 120_u32)
    };
    let start_luma = avg_luma(0);
    let mid_luma = avg_luma(frame_count / 2);
    let end_luma = avg_luma(frame_count - 1);
    assert!(
        start_luma < 25.0 && mid_luma > start_luma + 25.0 && end_luma < 35.0,
        "expected video fade-in/out luminance curve, got start={start_luma:.1}, mid={mid_luma:.1}, end={end_luma:.1}"
    );
    Ok(())
}

fn verify_quarter_speed_audio_only(tools: &Toolchain, sandbox: &Sandbox) -> TestResult {
    let wav_src = sandbox.path("audio-only.wav");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.4*sin(2*PI*330*t):s=48000:d=0.4",
            "-c:a",
            "pcm_s16le",
            &path_arg(&wav_src),
        ]),
    )?;
    let mut slow_audio = audio_config("wav", "pcm_s16le");
    slow_audio.selected_audio_tracks = vec![0];
    slow_audio.speed = enabled(25);
    let [slow_ref, slow_native] = decoded_pair(
        tools,
        &wav_src,
        &slow_audio,
        sandbox,
        "audio-quarter-speed",
        &["-map", "0:a:0", "-ar", "48000", "-f", "s16le"],
    )?;
    rms_pcm_error_within(&slow_ref, &slow_native, 4, "audio 0.25x speed")?;
    let slow_seconds = pcm_bytes_to_seconds(slow_native.len(), 48_000 * 2);
    assert!(
        (slow_seconds - 1.6).abs() < 0.08,
        "expected ~1.6s at 0.25x audio speed, got {slow_seconds}"
    );
    Ok(())
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn silence_remove_trims_leading_and_trailing_silence() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("silence_remove")?;
    let source = sandbox.path("padded-tone.wav");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "aevalsrc='(gt(t,0.45)*lt(t,1.05))*0.5*sin(2*PI*500*t)|(gt(t,0.45)*lt(t,1.05))*0.5*sin(2*PI*500*t)':s=48000:d=1.5",
            "-c:a",
            "pcm_s16le",
            &path_arg(&source),
        ]),
    )?;

    let mut config = audio_config("wav", "pcm_s16le");
    config.selected_audio_tracks = vec![0];
    config.audio_filters.silence_remove = enabled(-40);
    let [expected, actual] = decoded_pair(
        &tools,
        &source,
        &config,
        &sandbox,
        "silenceremove",
        &["-map", "0:a:0", "-ar", "48000", "-f", "s16le"],
    )?;
    rms_pcm_error_within(&expected, &actual, 4, "silenceremove")?;
    let out_seconds = pcm_bytes_to_seconds(actual.len(), 48_000 * 4);
    assert!(
        (0.3..=0.95).contains(&out_seconds),
        "expected leading/trailing silence trimmed to ~0.6s, got {out_seconds:.3}s"
    );
    Ok(())
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn adeclick_suppresses_impulses_and_matches_reference() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("adeclick")?;
    let source = sandbox.path("clicks.wav");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "aevalsrc='0.1*sin(2*PI*220*t)+0.85*(eq(n,12000)+eq(n,24000))':s=48000:d=0.8",
            "-c:a",
            "pcm_s16le",
            &path_arg(&source),
        ]),
    )?;

    let mut config = audio_config("wav", "pcm_s16le");
    config.selected_audio_tracks = vec![0];
    config.audio_filters.de_click = enabled(85);
    let [expected, actual] = decoded_pair(
        &tools,
        &source,
        &config,
        &sandbox,
        "adeclick",
        &["-map", "0:a:0", "-ar", "48000", "-f", "s16le"],
    )?;
    rms_pcm_error_within(&expected, &actual, 4, "adeclick")?;

    let src_pcm = run_tool_output(
        &tools.ffmpeg,
        &args(&[
            "-v",
            "error",
            "-i",
            &path_arg(&source),
            "-map",
            "0:a:0",
            "-ar",
            "48000",
            "-f",
            "s16le",
            "pipe:1",
        ]),
    )?;
    let peak = |buf: &[u8]| -> i32 {
        buf.chunks_exact(2)
            .map(|c| i32::from(i16::from_le_bytes([c[0], c[1]])).abs())
            .max()
            .unwrap_or(0)
    };
    let src_peak = peak(&src_pcm);
    let out_peak = peak(&actual);
    assert!(
        src_peak > 20_000 && out_peak < src_peak - 3_000,
        "expected adeclick to attenuate click spikes: src_peak={src_peak}, out_peak={out_peak}"
    );
    Ok(())
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn two_pass_loudnorm_honors_lufs_presets_linearly() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("two_pass_loudnorm")?;
    let source = sandbox.path("quiet.wav");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.05*sin(2*PI*300*t)*(0.5+0.5*sin(2*PI*2*t))|0.05*sin(2*PI*300*t)*(0.5+0.5*sin(2*PI*2*t)):s=48000:d=2.5",
            "-c:a",
            "pcm_s16le",
            &path_arg(&source),
        ]),
    )?;
    let metadata = probe_media(&tools, &source)?;
    let input = path_arg(&source);

    let mut measured = Vec::new();
    for (label, preset, target_lufs) in [
        ("web14", LoudnormPreset::Web14, -14.0_f64),
        ("broadcast23", LoudnormPreset::Broadcast23, -23.0_f64),
    ] {
        let output = sandbox.path(&format!("{label}.wav"));
        let mut config = audio_config("wav", "pcm_s16le");
        config.selected_audio_tracks = vec![0];
        config.audio_normalize = true;
        config.audio_filters.loudnorm_preset = preset;
        let mut plan = build_ffmpeg_args(&input, &path_arg(&output), &config, &metadata)
            .map_err(|error| error.to_string())?;
        pin_loudnorm_two_pass(&mut plan);
        tools.native("convert", &plan)?;

        let lufs = measure_integrated_lufs(&tools, &output)?;
        assert!(
            (lufs - target_lufs).abs() <= 1.5,
            "expected two-pass loudnorm {label} near {target_lufs} LUFS, got {lufs:.2}"
        );
        measured.push(lufs);
    }
    assert!(
        measured[0] > measured[1] + 6.0,
        "expected Web14 ({:.2}) noticeably louder than Broadcast23 ({:.2})",
        measured[0],
        measured[1]
    );
    Ok(())
}

#[test]
#[ignore = "requires fixture tools; run with --ignored"]
fn dynaudnorm_evens_quiet_and_loud_segments() -> TestResult {
    let tools = Toolchain::discover()?;
    let sandbox = Sandbox::new("dynaudnorm")?;
    let source = sandbox.path("dialogue-dynamics.wav");
    run_tool(
        &tools.ffmpeg,
        &args(&[
            "-f",
            "lavfi",
            "-i",
            "aevalsrc='(lt(t,1.0)*0.06+gte(t,1.0)*0.55)*sin(2*PI*320*t)':s=48000:d=2.0",
            "-c:a",
            "pcm_s16le",
            &path_arg(&source),
        ]),
    )?;

    let mut config = audio_config("wav", "pcm_s16le");
    config.selected_audio_tracks = vec![0];
    config.audio_filters.dynamic_normalize_enabled = true;
    config.audio_filters.dynamic_normalize_strength = FilterStrength::Medium;
    let [expected, actual] = decoded_pair(
        &tools,
        &source,
        &config,
        &sandbox,
        "dynaudnorm",
        &["-map", "0:a:0", "-ar", "48000", "-f", "s16le"],
    )?;
    rms_pcm_error_within(&expected, &actual, 4, "dynaudnorm")?;

    let src_pcm = decode_mono_s16le(&tools, &source)?;
    let src_quiet_rms = rms_window(&src_pcm, 8_000, 16_000);
    let out_quiet_rms = rms_window(&actual, 8_000, 16_000);
    assert!(
        out_quiet_rms > src_quiet_rms * 2.0,
        "expected dynaudnorm to raise quiet segment RMS: src={src_quiet_rms:.1}, out={out_quiet_rms:.1}"
    );
    Ok(())
}
