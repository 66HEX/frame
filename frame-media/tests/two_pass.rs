use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::{Command, Output};

fn variable_motion(path: &Path) {
    let (width, height) = (128_usize, 80_usize);
    let mut out = BufWriter::new(File::create(path).unwrap());
    writeln!(out, "YUV4MPEG2 W{width} H{height} F24:1 Ip A1:1 C420jpeg").unwrap();
    let mut noise = 71_u32;
    for frame in 0..72 {
        out.write_all(b"FRAME\n").unwrap();
        let luma = (0..width * height)
            .map(|i| {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let pattern = (i % width + i / width + frame) % 64;
                if frame < 24 {
                    100
                } else if frame < 48 {
                    16 + u8::try_from(noise >> 25).unwrap()
                } else {
                    32 + u8::try_from(pattern).unwrap() * 3
                }
            })
            .collect::<Vec<_>>();
        out.write_all(&luma).unwrap();
        out.write_all(&vec![128; width * height / 2]).unwrap();
    }
}

fn video(source: &Path, scratch: &Path, codec: &str, two_pass: bool) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_frame-media"));
    cmd.env("FRAME_PASS_DIRECTORY", scratch)
        .args(["convert", "-i"])
        .arg(source)
        .args([
            "-map", "0:v:0", "-c:v", codec, "-b:v", "130k", "-vf", "hflip",
        ]);
    if codec == "vp9" {
        cmd.args(["-deadline", "good", "-cpu-used", "4"]);
    } else {
        cmd.args(["-preset", "fast"]);
    }
    if two_pass {
        cmd.args(["-frame_two_pass", "1"]);
    }
    cmd
}

fn sizes(output: &Output) -> Vec<usize> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let contents = std::str::from_utf8(&output.stdout).unwrap();
    contents
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split(',').nth(4).unwrap().trim().parse().unwrap())
        .collect()
}

#[test]
fn two_pass_abr_changes_packet_allocation_for_each_frame_encoder() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("variable-motion.y4m");
    // Colons are valid POSIX filenames, and Windows paths already contain a
    // drive separator. This path must survive the x265 options dictionary.
    let scratch = tmp.path().join(if cfg!(windows) {
        "média stats"
    } else {
        "média:stats"
    });
    fs::create_dir(&scratch).unwrap();
    variable_motion(&source);

    for codec in ["libx264", "libx265", "vp9"] {
        let run = |two_pass| {
            video(&source, &scratch, codec, two_pass)
                .args(["-f", "framehash", "pipe:1"])
                .output()
                .unwrap()
        };
        let ordinary = run(false);
        let planned = run(true);
        let first = sizes(&ordinary);
        let second = sizes(&planned);
        assert_eq!((first.len(), second.len()), (72, 72), "{codec}");
        // Compare allocation across the easy and busy sections of the same
        // movie. An encoder-specific SEI or a different header cannot account
        // for changes across these non-initial packets.
        assert!(
            first[12..]
                .iter()
                .zip(&second[12..])
                .filter(|(a, b)| a != b)
                .count()
                > 8,
            "{codec}"
        );
        let logs = String::from_utf8_lossy(&planned.stderr);
        let (analysis, final_pass) = logs.split_once("Video pass 2/2").unwrap();
        assert!(analysis.contains("Video pass 1/2"));
        for (pass, section) in [(1, analysis), (2, final_pass)] {
            let mut final_frames = None;
            let mut final_time = 0;
            for line in section.lines().filter(|line| line.starts_with("frame=")) {
                let fields = line
                    .split_ascii_whitespace()
                    .map(|field| field.split_once('=').unwrap());
                let recorded = fields.collect::<std::collections::HashMap<_, _>>();
                assert_eq!(recorded["duration_us"], "3000000", "{codec}: {line}");
                assert_eq!(recorded["pass"], pass.to_string());
                assert_eq!(recorded["size_bytes"], "N/A"); // pass one or output pipe
                let media: u64 = recorded["media_us"].parse().unwrap();
                let work: u64 = recorded["work_us"].parse().unwrap();
                assert_eq!(
                    work,
                    u64::midpoint(if pass == 1 { 0 } else { 3_000_000 }, media.min(3_000_000))
                );
                final_frames = Some(recorded["video_frames"]);
                final_time = media;
            }
            assert_eq!(final_frames, Some("72"), "{codec} pass {pass}");
            assert_eq!(final_time, 3_000_000, "{codec} pass {pass}");
        }
        assert!(analysis.contains("time=00:00:01.500"), "{logs}");
        assert!(final_pass.contains("time=00:00:03.000"), "{logs}");
        assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
    }
}

#[test]
fn invalid_two_pass_request_does_not_create_the_destination() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source.y4m");
    let output = tmp.path().join("out.mkv");
    variable_motion(&source);
    for (codec, rate) in [("ffv1", "100k"), ("copy", "100k"), ("libx264", "0")] {
        let result = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .args(["convert", "-i"])
            .arg(&source)
            .args([
                "-map",
                "0:0",
                "-c:v",
                codec,
                "-b:v",
                rate,
                "-frame_two_pass",
                "1",
                "-n",
            ])
            .arg(&output)
            .output()
            .unwrap();
        assert!(!result.status.success(), "{codec}, {rate}");
        assert!(!output.exists());
    }
}

#[test]
fn simultaneous_two_pass_jobs_clean_separate_stats_after_success_and_publication_conflict() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source.y4m");
    let destination = tmp.path().join("same-destination.mkv");
    let scratch = tmp.path().join("scratch");
    fs::create_dir(&scratch).unwrap();
    variable_motion(&source);

    let start = || {
        video(&source, &scratch, "libx265", true)
            .arg("-n")
            .arg(&destination)
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let children = [start(), start()];
    let mut written = 0;
    for child in children {
        let result = child.wait_with_output().unwrap();
        if result.status.success() {
            written += 1;
        } else {
            let logs = String::from_utf8_lossy(&result.stderr);
            assert!(logs.contains("Video pass 2/2"), "{logs}");
        }
    }
    assert_eq!(written, 1);
    assert!(destination.metadata().unwrap().len() > 1024);
    assert_eq!(fs::read_dir(scratch).unwrap().count(), 0);
}

fn tiny_movie(path: &Path, seconds: u32) {
    let mut out = BufWriter::new(File::create(path).unwrap());
    writeln!(out, "YUV4MPEG2 W64 H32 F2:1 Ip A1:1 C420jpeg").unwrap();
    for n in 0..seconds * 2 {
        out.write_all(b"FRAME\n").unwrap();
        out.write_all(&vec![u8::try_from(n).unwrap() + 64; 64 * 32 * 3 / 2])
            .unwrap();
    }
}

fn silence(path: &Path, seconds: u32) {
    let data_bytes = seconds * 8000 * 2;
    let mut out = BufWriter::new(File::create(path).unwrap());
    out.write_all(b"RIFF").unwrap();
    out.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    out.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0").unwrap();
    out.write_all(&8000_u32.to_le_bytes()).unwrap();
    out.write_all(&16000_u32.to_le_bytes()).unwrap();
    out.write_all(b"\x02\0\x10\0data").unwrap();
    out.write_all(&data_bytes.to_le_bytes()).unwrap();
    out.write_all(&vec![0; data_bytes as usize]).unwrap();
}

fn number(line: &str, name: &str) -> u64 {
    line.split_ascii_whitespace()
        .filter_map(|field| field.split_once('='))
        .find(|(key, _)| *key == name)
        .unwrap()
        .1
        .parse()
        .unwrap()
}

#[test]
fn unequal_video_and_audio_durations_keep_progress_continuous_between_passes() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("frames.y4m");
    let audio = dir.path().join("tone.wav");
    let movie = dir.path().join("source.mov");
    for (video_secs, audio_secs) in [(2, 20), (20, 2)] {
        tiny_movie(&raw, video_secs);
        silence(&audio, audio_secs);
        let mut create = Command::new(env!("CARGO_BIN_EXE_frame-media"));
        create
            .args(["convert", "-loglevel", "error", "-y", "-i"])
            .arg(&raw)
            .arg("-i")
            .arg(&audio);
        let maps = if video_secs < audio_secs {
            ["1:a:0", "0:v:0"]
        } else {
            ["0:v:0", "1:a:0"]
        };
        for map in maps {
            create.args(["-map", map]);
        }
        let fixture = create
            .args(["-c:v", "libx264", "-c:a", "copy"])
            .arg(&movie)
            .output()
            .unwrap();
        assert!(
            fixture.status.success(),
            "{}",
            String::from_utf8_lossy(&fixture.stderr)
        );
        let output = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .args(["convert", "-i"])
            .arg(&movie)
            .args([
                "-map",
                "0:a:0",
                "-map",
                "0:v:0",
                "-c:a",
                "copy",
                "-c:v",
                "libx264",
                "-b:v",
                "30k",
                "-frame_two_pass",
                "1",
                "-f",
                "framehash",
                "pipe:1",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let log = std::str::from_utf8(&output.stderr).unwrap();
        let (analysis, mux) = log.split_once("Video pass 2/2").unwrap();
        let last = analysis
            .lines()
            .rfind(|line| line.starts_with("frame="))
            .unwrap();
        let total = 20_000_000_u64;
        let video = u64::from(video_secs) * 1_000_000;
        let anchor = video * total / (video + total);
        assert_eq!(number(last, "media_us"), video);
        assert_eq!(number(last, "duration_us"), total);
        assert_eq!(number(last, "work_us"), anchor);
        let mut previous = anchor;
        for row in mux.lines().filter(|line| line.starts_with("frame=")) {
            let media = number(row, "media_us");
            let work = number(row, "work_us");
            assert_eq!(
                work,
                anchor + media.min(total) * (total - anchor) / total,
                "{row}"
            );
            assert!(work >= previous, "{row}");
            previous = work;
        }
        assert_eq!(previous, total);
    }
}

#[test]
fn selected_matroska_stream_uses_its_own_end_or_reports_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let raw = dir.path().join("frames.y4m");
    let audio = dir.path().join("tone.wav");
    let tagged = dir.path().join("tags.mkv");
    let untagged = dir.path().join("untagged.mkv");
    tiny_movie(&raw, 2);
    silence(&audio, 20);
    for seek in ["0", "-7"] {
        let status = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .args(["convert", "-y", "-ss", seek, "-i"])
            .arg(&raw)
            .args(["-ss", seek, "-i"])
            .arg(&audio)
            .args([
                "-map", "0:v:0", "-map", "1:a:0", "-c:v", "libx264", "-c:a", "copy",
            ])
            .arg(&tagged)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        // Change only the names of the string-valued per-stream tags. The
        // binary Matroska Segment Duration and every packet remain untouched.
        let mut bytes = fs::read(&tagged).unwrap();
        let indexes: Vec<_> = bytes
            .windows(8)
            .enumerate()
            .filter(|(_, b)| *b == b"DURATION")
            .map(|(i, _)| i)
            .collect();
        assert_eq!(indexes.len(), 2);
        for i in indexes {
            bytes[i] = b'X';
        }
        fs::write(&untagged, bytes).unwrap();
        for (input, selects_audio, expected_media, expected_duration) in [
            (&tagged, false, 2_000_000, 2_000_000),
            (&untagged, false, 2_000_000, 0),
            (&untagged, true, 20_000_000, 20_000_000),
        ] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_frame-media"));
            cmd.args(["convert", "-i"])
                .arg(input)
                .args(["-map", "0:v:0"]);
            if selects_audio {
                cmd.args(["-map", "0:a:0"]);
            }
            let result = cmd
                .args(["-c", "copy", "-f", "framehash", "pipe:1"])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let log = std::str::from_utf8(&result.stderr).unwrap();
            let final_row = log
                .lines()
                .rfind(|line| line.starts_with("frame="))
                .unwrap();
            assert_eq!(number(final_row, "duration_us"), expected_duration, "{log}");
            assert_eq!(number(final_row, "media_us"), expected_media, "{log}");
        }
    }
}

#[test]
fn unknown_external_subtitle_duration_does_not_stop_progress_at_the_video_end() {
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("short.y4m");
    let captions = dir.path().join("tail.srt");
    tiny_movie(&video, 2);
    fs::write(
        &captions,
        "1\n00:00:19,000 --> 00:00:24,000\nLonger than the video\n",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .args(["convert", "-i"])
        .arg(&video)
        .arg("-i")
        .arg(&captions)
        .args([
            "-map", "0:v:0", "-map", "1:s:0", "-c:v", "libx264", "-c:s", "copy",
        ])
        .arg(dir.path().join("subtitles.mkv"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let log = std::str::from_utf8(&result.stderr).unwrap();
    let last = log
        .lines()
        .rfind(|line| line.starts_with("frame="))
        .unwrap();
    assert_eq!(number(last, "media_us"), 24_000_000, "{log}");
    assert_eq!(number(last, "work_us"), 24_000_000, "{log}");
    assert_eq!(number(last, "duration_us"), 0, "{log}");
}

fn write_wav_samples(path: &Path, sample_rate: u32, samples: &[i16]) {
    let data_bytes = u32::try_from(samples.len() * 2).unwrap();
    let byte_rate = sample_rate * 2;
    let mut out = BufWriter::new(File::create(path).unwrap());
    out.write_all(b"RIFF").unwrap();
    out.write_all(&(36 + data_bytes).to_le_bytes()).unwrap();
    out.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0").unwrap();
    out.write_all(&sample_rate.to_le_bytes()).unwrap();
    out.write_all(&byte_rate.to_le_bytes()).unwrap();
    out.write_all(b"\x02\0\x10\0data").unwrap();
    out.write_all(&data_bytes.to_le_bytes()).unwrap();
    for sample in samples {
        out.write_all(&sample.to_le_bytes()).unwrap();
    }
}

fn sine_samples(sample_rate: u32, seconds_tenths: u32, freq_hz: f64, amplitude: f64) -> Vec<i16> {
    let count = usize::try_from(sample_rate * seconds_tenths / 10).unwrap();
    let rate = f64::from(sample_rate);
    (0..count)
        .map(|i| {
            let phase =
                2.0 * std::f64::consts::PI * freq_hz * f64::from(u32::try_from(i).unwrap()) / rate;
            let scaled = (phase.sin() * amplitude).round().clamp(-32767.0, 32767.0);
            format!("{scaled:.0}").parse::<i16>().unwrap()
        })
        .collect()
}

fn decode_f32_mono(path: &Path, map_spec: &str, sample_rate: u32) -> Vec<f32> {
    let rate = sample_rate.to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .env_remove("PATH")
        .args(["preview", "-i"])
        .arg(path)
        .args([
            "-map", map_spec, "-ac", "1", "-ar", &rate, "-f", "f32le", "pipe:1",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
        .stdout
        .chunks_exact(4)
        .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()))
        .collect()
}

fn rms(samples: &[f32]) -> f64 {
    let sum_sq: f64 = samples
        .iter()
        .map(|&s| {
            let v = f64::from(s);
            v * v
        })
        .sum();
    let len = f64::from(u32::try_from(samples.len()).unwrap());
    (sum_sq / len).sqrt()
}

#[test]
fn two_pass_loudnorm_applies_linear_gain_and_suppresses_analysis_noise() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("two-level.wav");
    let rate = 48_000_u32;
    // 3.5s quiet + 3.5s 3x louder (~9.5 dB LRA < 11) forces 1-pass dynamic loudnorm
    // to compress dynamics & overshoot target while 2-pass linear keeps constant 3:1 gain.
    let mut pcm = sine_samples(rate, 35, 440.0, 2000.0);
    pcm.extend(sine_samples(rate, 35, 440.0, 6000.0));
    write_wav_samples(&source, rate, &pcm);

    let one_pass_wav = dir.path().join("one-pass.wav");
    let two_pass_wav = dir.path().join("two-pass.wav");
    let two_pass_m4a = dir.path().join("two-pass.m4a");

    let run = |args: &[&str], out: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .env_remove("PATH")
            .args(["convert", "-i"])
            .arg(&source)
            .args(args)
            .arg(out)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output
    };

    run(
        &[
            "-map",
            "0:a:0",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-c:a",
            "pcm_s16le",
        ],
        &one_pass_wav,
    );
    let two_pass_out = run(
        &[
            "-map",
            "0:a:0",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-frame_loudnorm_two_pass",
            "1",
            "-c:a",
            "pcm_s16le",
        ],
        &two_pass_wav,
    );
    let logs = std::str::from_utf8(&two_pass_out.stderr).unwrap();
    assert!(!logs.contains("Video pass"), "{logs}");
    assert!(!logs.contains("\"input_i\""), "{logs}");
    for row in logs.lines().filter(|line| line.starts_with("frame=")) {
        assert_eq!(number(row, "pass"), 0, "{row}");
    }

    // Also verify -loglevel error still captures pass-1 stats while staying quiet.
    let quiet_out = run(
        &[
            "-loglevel",
            "error",
            "-map",
            "0:a:0",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-frame_loudnorm_two_pass",
            "1",
            "-c:a",
            "aac",
        ],
        &two_pass_m4a,
    );
    assert!(quiet_out.stderr.is_empty());
    assert!(fs::metadata(&two_pass_m4a).unwrap().len() > 1024);

    let one_samples = decode_f32_mono(&one_pass_wav, "0:0", rate);
    let two_samples = decode_f32_mono(&two_pass_wav, "0:0", rate);
    let m4a_samples = decode_f32_mono(&two_pass_m4a, "0:0", rate);
    assert_ne!(one_samples, two_samples);
    assert!(rms(&m4a_samples) > 0.05);

    let mid = two_samples.len() / 2;
    let two_ratio = rms(&two_samples[mid + 4800..two_samples.len() - 4800])
        / rms(&two_samples[4800..mid - 4800]);
    let one_ratio = rms(&one_samples[mid + 4800..one_samples.len() - 4800])
        / rms(&one_samples[4800..mid - 4800]);
    assert!(
        (two_ratio - 3.0).abs() < 0.15,
        "expected linear ~3.0 ratio in 2-pass, got {two_ratio} (1-pass was {one_ratio})"
    );
    let overall_diff_db = 20.0 * (rms(&one_samples) / rms(&two_samples)).abs().log10();
    assert!(
        overall_diff_db.abs() > 1.5 || (one_ratio - two_ratio).abs() > 0.3,
        "expected 1-pass dynamic ({one_ratio}, diff={overall_diff_db} dB) to differ from 2-pass linear ({two_ratio})"
    );
}

#[test]
fn two_pass_loudnorm_preserves_surrounding_filters_and_trim() {
    let dir = tempfile::tempdir().unwrap();
    let rate = 48_000_u32;
    let rumble = sine_samples(rate, 20, 20.0, 3000.0);
    let tone = sine_samples(rate, 20, 1000.0, 3000.0);
    let mixed: Vec<i16> = rumble
        .iter()
        .zip(&tone)
        .map(|(&r, &t)| r.saturating_add(t))
        .collect();
    let rumble_src = dir.path().join("rumble.wav");
    let chained_m4a = dir.path().join("chained.m4a");
    let chained_wav = dir.path().join("chained.wav");
    write_wav_samples(&rumble_src, rate, &mixed);

    for (codec, dest) in [("aac", &chained_m4a), ("pcm_s16le", &chained_wav)] {
        let out = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .env_remove("PATH")
            .args(["convert", "-ss", "0.2", "-i"])
            .arg(&rumble_src)
            .args([
                "-t",
                "1.5",
                "-map",
                "0:a:0",
                "-af",
                "highpass=frequency=80,loudnorm=I=-14:TP=-1.5:LRA=11,alimiter=limit=0.891",
                "-frame_loudnorm_two_pass",
                "1",
                "-c:a",
                codec,
            ])
            .arg(dest)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let chained_samples = decode_f32_mono(&chained_wav, "0:0", rate);
    assert_eq!(chained_samples.len(), 72_000);
    let peak = chained_samples
        .iter()
        .map(|s| s.abs())
        .fold(0.0_f32, f32::max);
    assert!(peak <= 0.90, "expected alimiter/TP cap, got peak {peak}");

    // Verify highpass suppressed the 35 Hz component while 1000 Hz survived cleanly.
    let energy_at = |freq: f64| {
        let (mut re, mut im) = (0.0_f64, 0.0_f64);
        let len = chained_samples.len();
        for (i, &s) in chained_samples[4800..len - 4800].iter().enumerate() {
            let angle = 2.0 * std::f64::consts::PI * freq * f64::from(u32::try_from(i).unwrap())
                / f64::from(rate);
            let sample = f64::from(s);
            re += sample * angle.cos();
            im += sample * angle.sin();
        }
        re.hypot(im)
    };
    assert!(energy_at(1000.0) > energy_at(20.0) * 10.0);
    assert!(rms(&decode_f32_mono(&chained_m4a, "0:0", rate)) > 0.05);
}

#[test]
fn silence_bypasses_loudnorm_and_preflight_skips_audio_analysis() {
    let dir = tempfile::tempdir().unwrap();
    let silent = dir.path().join("silence.wav");
    silence(&silent, 1);
    for (filter, samples) in [
        ("loudnorm=I=-16:TP=-1.5:LRA=11", 8000),
        (
            "atrim=duration=0.8,loudnorm=I=-16:TP=-1.5:LRA=11,atrim=start=0.2",
            4800,
        ),
    ] {
        let out_wav = dir.path().join(format!("out-{samples}.wav"));
        let result = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .env_remove("PATH")
            .args(["convert", "-i"])
            .arg(&silent)
            .args([
                "-map",
                "0:a:0",
                "-af",
                filter,
                "-frame_loudnorm_two_pass",
                "1",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&out_wav)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let decoded = decode_f32_mono(&out_wav, "0:0", 8000);
        assert_eq!(decoded.len(), samples);
        assert!(decoded.iter().all(|&s| s.abs() < 1e-6));
    }

    // Preflight checks only the video route and must accept -frame_loudnorm_two_pass 1.
    let video = dir.path().join("tiny.y4m");
    let preflight_dest = dir.path().join("never-created.mkv");
    tiny_movie(&video, 1);
    let probe = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .env_remove("PATH")
        .args(["preflight", "-i"])
        .arg(&video)
        .arg("-i")
        .arg(&silent)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-frame_loudnorm_two_pass",
            "1",
        ])
        .arg(&preflight_dest)
        .output()
        .unwrap();
    assert!(
        probe.status.success(),
        "{}",
        String::from_utf8_lossy(&probe.stderr)
    );
    assert!(!preflight_dest.exists());
}

#[test]
fn invalid_loudnorm_two_pass_value_fails_before_creating_output() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("tone.wav");
    let output = dir.path().join("out.wav");
    let progress = dir.path().join("progress.txt");
    write_wav_samples(&source, 48_000, &sine_samples(48_000, 5, 440.0, 2000.0));
    for bad in ["2", "0", "true"] {
        let result = Command::new(env!("CARGO_BIN_EXE_frame-media"))
            .env_remove("PATH")
            .args(["convert", "-progress"])
            .arg(&progress)
            .arg("-i")
            .arg(&source)
            .args([
                "-map",
                "0:a:0",
                "-af",
                "loudnorm=I=-16:TP=-1.5:LRA=11",
                "-frame_loudnorm_two_pass",
                bad,
                "-c:a",
                "pcm_s16le",
                "-n",
            ])
            .arg(&output)
            .output()
            .unwrap();
        assert!(!result.status.success(), "expected failure for value {bad}");
        assert!(!output.exists());
        assert!(!progress.exists());
    }
}

#[test]
fn multi_track_two_pass_loudnorm_computes_independent_gain_per_track() {
    let dir = tempfile::tempdir().unwrap();
    let rate = 48_000_u32;
    let loud = dir.path().join("loud.wav");
    let quiet = dir.path().join("quiet.wav");
    let multi = dir.path().join("multi.mkv");
    let normalized = dir.path().join("normalized.mkv");
    let mixed_copy = dir.path().join("mixed-copy.mkv");
    write_wav_samples(&loud, rate, &sine_samples(rate, 20, 440.0, 16000.0));
    write_wav_samples(&quiet, rate, &sine_samples(rate, 20, 660.0, 800.0));

    let mux = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .env_remove("PATH")
        .args(["convert", "-i"])
        .arg(&loud)
        .arg("-i")
        .arg(&quiet)
        .args(["-map", "0:a:0", "-map", "1:a:0", "-c:a", "copy"])
        .arg(&multi)
        .output()
        .unwrap();
    assert!(
        mux.status.success(),
        "{}",
        String::from_utf8_lossy(&mux.stderr)
    );

    let norm = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .env_remove("PATH")
        .args(["convert", "-i"])
        .arg(&multi)
        .args([
            "-map",
            "0:a:0",
            "-map",
            "0:a:1",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-frame_loudnorm_two_pass",
            "1",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&normalized)
        .output()
        .unwrap();
    assert!(
        norm.status.success(),
        "{}",
        String::from_utf8_lossy(&norm.stderr)
    );

    let orig_t0 = rms(&decode_f32_mono(&loud, "0:0", rate));
    let orig_t1 = rms(&decode_f32_mono(&quiet, "0:0", rate));
    let norm_t0 = rms(&decode_f32_mono(&normalized, "0:0", rate));
    let norm_t1 = rms(&decode_f32_mono(&normalized, "0:1", rate));
    assert!(orig_t0 > orig_t1 * 15.0);
    // Track 0 (~ -9 dBFS) was attenuated and track 1 (~ -35 dBFS) was boosted to match target.
    assert!(norm_t0 < orig_t0 * 0.6, "orig={orig_t0}, norm={norm_t0}");
    assert!(norm_t1 > orig_t1 * 4.0, "orig={orig_t1}, norm={norm_t1}");
    assert!(
        (norm_t0 / norm_t1 - 1.0).abs() < 0.15,
        "expected matched loudness across tracks: t0={norm_t0}, t1={norm_t1}"
    );

    // Track 0 copied while track 1 is normalized.
    let copy_mix = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .env_remove("PATH")
        .args(["convert", "-i"])
        .arg(&multi)
        .args([
            "-map",
            "0:a:0",
            "-map",
            "0:a:1",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-frame_loudnorm_two_pass",
            "1",
            "-c:a:0",
            "copy",
            "-c:a:1",
            "pcm_s16le",
        ])
        .arg(&mixed_copy)
        .output()
        .unwrap();
    assert!(
        copy_mix.status.success(),
        "{}",
        String::from_utf8_lossy(&copy_mix.stderr)
    );
    let copied_t0 = rms(&decode_f32_mono(&mixed_copy, "0:0", rate));
    let mixed_t1 = rms(&decode_f32_mono(&mixed_copy, "0:1", rate));
    assert!((copied_t0 - orig_t0).abs() < 1e-4);
    assert!((mixed_t1 - norm_t1).abs() < 1e-4);
}

#[test]
fn combined_video_and_loudnorm_two_pass_keeps_video_progress_and_replaces_print_format() {
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("frames.y4m");
    let audio = dir.path().join("quiet.wav");
    let output = dir.path().join("combined.mp4");
    tiny_movie(&video, 2);
    write_wav_samples(&audio, 48_000, &sine_samples(48_000, 20, 440.0, 800.0));

    let res = Command::new(env!("CARGO_BIN_EXE_frame-media"))
        .env_remove("PATH")
        .args(["convert", "-i"])
        .arg(&video)
        .arg("-i")
        .arg(&audio)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:v",
            "libx264",
            "-b:v",
            "80k",
            "-preset",
            "fast",
            "-frame_two_pass",
            "1",
            "-c:a",
            "aac",
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11:print_format=summary",
            "-frame_loudnorm_two_pass",
            "1",
        ])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        res.status.success(),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
    let logs = std::str::from_utf8(&res.stderr).unwrap();
    let (pass1, pass2) = logs.split_once("Video pass 2/2").unwrap();
    assert!(pass1.contains("Video pass 1/2"));
    assert!(!logs.contains("\"input_i\""), "{logs}");
    for row in pass1.lines().filter(|line| line.starts_with("frame=")) {
        assert_eq!(number(row, "pass"), 1, "{row}");
    }
    for row in pass2.lines().filter(|line| line.starts_with("frame=")) {
        assert_eq!(number(row, "pass"), 2, "{row}");
    }
    assert!(rms(&decode_f32_mono(&output, "0:1", 48_000)) > 0.05);
}
