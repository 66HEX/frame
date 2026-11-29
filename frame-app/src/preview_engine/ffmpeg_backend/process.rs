use crate::preview_engine::error::PreviewEngineError;
use crate::preview_engine::ffmpeg_backend::audio_exit::AudioProcessExit;
use crate::preview_engine::ffmpeg_backend::audio_stream::{
    AudioStartStatus, PendingAudioStart, lock_pending_audio_start,
};
use crate::preview_engine::ffmpeg_backend::cleanup_broker::CleanupBroker;
use crate::preview_engine::ffmpeg_backend::clock::{
    AudioPlaybackStart, PreviewPlaybackClock, clamp_seek_seconds, effective_preview_speed_factor,
    initial_start_seconds, lock_playback, parsed_time,
};
use crate::preview_engine::ffmpeg_backend::decode::{
    RenderImageIdentity, decode_single_preview_frame,
};
use crate::preview_engine::frame_store::LatestFrameStore;
use crate::preview_engine::metrics::{PreviewRuntimeMetricsStore, log_preview_runtime_metrics};
use crate::preview_engine::types::{PreviewDimensions, PreviewSessionConfig, PreviewSourceKind};
use crate::runtime_binaries::media_worker_executable;
use gpui::{ImageId, RenderImage};
use std::collections::VecDeque;
use std::io::Read;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::thread::JoinHandle;
use std::time::Instant;

pub(super) const STDERR_RING_LINES: usize = 24;

pub struct RunningPreviewProcess {
    pub(super) config: PreviewSessionConfig,
    pub(super) frame_store: LatestFrameStore,
    pub(super) metrics: PreviewRuntimeMetricsStore,
    pub(super) executable: String,
    pub(super) cancelled: Arc<AtomicBool>,
    pub(super) cleanup: &'static CleanupBroker,
    pub(super) process: Arc<Mutex<RunningProcessState>>,
    pub(super) audio_process: Arc<Mutex<RunningProcessState>>,
    pub(super) pending_audio_start: Arc<Mutex<Option<PendingAudioStart>>>,
    pub(super) playback: Arc<Mutex<PreviewPlaybackClock>>,
    pub(super) playback_changed: Arc<Condvar>,
    pub(super) render_image_id: ImageId,
    pub(super) render_image_version: Arc<AtomicU64>,
    pub(super) stderr: Arc<Mutex<VecDeque<String>>>,
}

#[derive(Debug, Default)]
pub(super) struct RunningProcessState {
    pub(super) child: Option<Child>,
    pub(super) stdout_worker: Option<JoinHandle<()>>,
    pub(super) stderr_worker: Option<JoinHandle<()>>,
    pub(super) stop_requested: Option<Arc<AtomicBool>>,
    pub(super) audio_start: Option<Arc<AudioPlaybackStart>>,
    pub(super) audio_exit: Option<Arc<AudioProcessExit>>,
}

pub(super) struct ProcessHandles {
    pub(super) child: Option<Child>,
    pub(super) stdout_worker: Option<JoinHandle<()>>,
    pub(super) stderr_worker: Option<JoinHandle<()>>,
    pub(super) stop_requested: Option<Arc<AtomicBool>>,
    pub(super) audio_start: Option<Arc<AudioPlaybackStart>>,
    pub(super) audio_exit: Option<Arc<AudioProcessExit>>,
}

impl RunningPreviewProcess {
    #[cfg(test)]
    pub(in crate::preview_engine) fn set_test_executable(&mut self, executable: String) {
        self.executable = executable;
    }

    #[cfg(test)]
    pub(in crate::preview_engine) fn fail_audio_output_for_test(&self) {
        let generation = lock_playback(&self.playback).generation;
        AudioPlaybackStart::new(
            Arc::clone(&self.playback),
            Arc::clone(&self.playback_changed),
        )
        .mark_output_failed(Some(generation));
    }

    /// Pauses preview playback by terminating the active `FFmpeg` process.
    ///
    /// # Errors
    ///
    /// Returns an error when the process cannot be terminated or reaped.
    pub fn pause(&self) -> Result<(), PreviewEngineError> {
        self.stop_running_processes()?;
        let (generation, seconds) = {
            let mut playback = lock_playback(&self.playback);
            playback.playing = false;
            (playback.generation, playback.last_frame_seconds)
        };
        self.prewarm_audio_for_generation(&self.config, seconds, true, generation);
        Ok(())
    }

    /// Resumes preview playback by spawning a new `FFmpeg` process at the last
    /// published frame timestamp.
    ///
    /// # Errors
    ///
    /// Returns an error when `FFmpeg` cannot be spawned.
    pub fn resume(&self) -> Result<(), PreviewEngineError> {
        let seconds = {
            let playback = lock_playback(&self.playback);
            if playback.playing && !playback.ended && !playback.failed {
                return Ok(());
            }
            if playback.failed {
                let duration = self.duration();
                let end = parsed_time(self.config.conversion_config.end_time.as_deref())
                    .filter(|end| *end > 0.0)
                    .map_or(duration, |end| {
                        if duration > 0.0 {
                            end.min(duration)
                        } else {
                            end
                        }
                    });
                clamp_seek_seconds(playback.last_frame_seconds, end)?
            } else if playback.ended {
                initial_start_seconds(&self.config)
            } else {
                playback.last_frame_seconds
            }
        };
        self.start_streaming(seconds, true)
    }

    /// Seeks preview playback to a source timestamp.
    ///
    /// # Errors
    ///
    /// Returns an error when the timestamp is invalid, frame rendering fails,
    /// or the replacement `FFmpeg` process cannot be spawned.
    pub fn seek(
        &self,
        seconds: f64,
        render_seek_frame_when_paused: bool,
        precise: bool,
    ) -> Result<(), PreviewEngineError> {
        let seconds = clamp_seek_seconds(seconds, self.duration())?;
        if render_seek_frame_when_paused {
            self.stop_running_processes()?;
            if self.has_visual_stream() {
                self.render_single_frame(seconds, precise)?;
            } else {
                let generation = self.prepare_playback_generation(seconds);
                self.park_playback_generation(generation, seconds);
            }
            lock_playback(&self.playback).playing = false;
            return Ok(());
        }

        self.start_streaming(seconds, precise)
    }

    /// Stops every `FFmpeg` process owned by the preview pipeline.
    ///
    /// # Errors
    ///
    /// Returns an error when a preview video or audio process cannot be stopped.
    pub fn stop(&mut self) -> Result<(), PreviewEngineError> {
        let result = self.stop_running_processes();
        log_preview_runtime_metrics("stop", self.metrics.snapshot());
        result
    }

    /// Rebuilds the `FFmpeg` preview command for a new conversion config while
    /// preserving the current source timestamp whenever possible.
    ///
    /// # Errors
    ///
    /// Returns an error when the replacement preview process cannot render its
    /// first frame or cannot be started.
    pub fn reconfigure(
        &mut self,
        config: PreviewSessionConfig,
        seconds: f64,
        playing: bool,
        precise: bool,
    ) -> Result<PreviewDimensions, PreviewEngineError> {
        let seconds = clamp_seek_seconds(seconds, config.duration_seconds)?;
        let dimensions = if matches!(
            config.source_kind,
            PreviewSourceKind::Video | PreviewSourceKind::Image
        ) {
            if playing && config.source_kind == PreviewSourceKind::Video {
                self.start_video_streaming_with_config(&config, seconds, precise)?
            } else {
                let started_at = Instant::now();
                let frame = decode_single_preview_frame(
                    &self.executable,
                    &config,
                    seconds,
                    precise,
                    self.next_render_image_identity(),
                    &self.metrics,
                    &self.cancelled,
                )?;
                let dimensions = frame.frame.dimensions();
                self.stop_running_processes()?;
                let generation = self.prepare_playback_generation_at_with_speed(
                    seconds,
                    started_at,
                    effective_preview_speed_factor(&config),
                );
                self.metrics.record_video_frame_read(
                    generation,
                    frame.frame.byte_len,
                    frame.read_elapsed,
                );
                self.publish_frame_for_generation(frame.frame, frame.render_elapsed, generation);
                self.park_playback_generation(generation, seconds);
                self.prewarm_audio_for_generation(&config, seconds, precise, generation);
                dimensions
            }
        } else {
            self.stop_running_processes()?;
            self.config = config.clone();
            let generation = self.prepare_playback_generation(seconds);
            if playing {
                let status = self.start_audio_streaming(seconds, precise, true, generation)?;
                if matches!(
                    status,
                    AudioStartStatus::TimedOut | AudioStartStatus::Failed
                ) {
                    return Err(PreviewEngineError::Audio(format!(
                        "audio preview start failed: {status:?}"
                    )));
                }
                self.start_playback_generation(generation, seconds);
            } else {
                self.park_playback_generation(generation, seconds);
            }
            config.target_dimensions()
        };

        self.config = config;
        Ok(dimensions)
    }

    pub(super) fn new(
        config: PreviewSessionConfig,
        frame_store: LatestFrameStore,
        metrics: PreviewRuntimeMetricsStore,
        executable: String,
    ) -> Result<Self, PreviewEngineError> {
        let cleanup = CleanupBroker::shared()?;
        let start_seconds = initial_start_seconds(&config);
        let speed_factor = effective_preview_speed_factor(&config);
        Ok(Self {
            config,
            frame_store,
            metrics,
            executable,
            cancelled: Arc::new(AtomicBool::new(false)),
            cleanup,
            process: Arc::new(Mutex::new(RunningProcessState::default())),
            audio_process: Arc::new(Mutex::new(RunningProcessState::default())),
            pending_audio_start: Arc::new(Mutex::new(None)),
            playback: Arc::new(Mutex::new(PreviewPlaybackClock {
                generation: 0,
                base_seconds: start_seconds,
                last_frame_seconds: start_seconds,
                speed_factor,
                started_at: Instant::now(),
                playing: false,
                ended: false,
                failed: false,
            })),
            playback_changed: Arc::new(Condvar::new()),
            render_image_id: RenderImage::new_image_id(),
            render_image_version: Arc::new(AtomicU64::new(1)),
            stderr: Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_RING_LINES))),
        })
    }

    pub(super) fn next_render_image_identity(&self) -> RenderImageIdentity {
        RenderImageIdentity {
            image_id: self.render_image_id,
            content_version: self.render_image_version.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub(super) const fn has_visual_stream(&self) -> bool {
        matches!(
            self.config.source_kind,
            PreviewSourceKind::Video | PreviewSourceKind::Image
        )
    }

    pub(super) fn stop_running_processes(&self) -> Result<(), PreviewEngineError> {
        let video = self.stop_video_process();
        let audio = self.stop_audio_process();
        video.and(audio)
    }

    /// Failure and detachment share the generation lock so a stale attempt
    /// cannot remove a replacement's registered processes or pending prewarm.
    /// Candidate handles belong exclusively to this attempt, even when stale.
    #[cfg(test)]
    pub(super) fn fail_video_start(
        &self,
        generation: u64,
        error: PreviewEngineError,
        candidate: Option<ProcessHandles>,
    ) -> PreviewEngineError {
        let mut handles = self.detach_failed_video_start(generation);
        handles.extend(candidate);
        for handles in handles {
            let _ = stop_process_handles(self.cleanup, handles);
        }
        error
    }

    #[expect(
        clippy::significant_drop_tightening,
        reason = "The playback guard serializes generation failure and process detachment."
    )]
    pub(super) fn detach_failed_video_start(&self, generation: u64) -> Vec<ProcessHandles> {
        let registered = {
            let mut playback = lock_playback(&self.playback);
            if playback.generation_matches(generation) {
                playback.fail_generation(generation);
                *lock_pending_audio_start(&self.pending_audio_start) = None;
                let video = lock_process(&self.process).take_handles();
                let mut audio = lock_process(&self.audio_process);
                let update = audio.record_audio_exit();
                let audio_handles = audio.take_handles();
                drop(audio);
                Some((video, audio_handles, update))
            } else {
                None
            }
        };
        if let Some((video, audio, update)) = registered {
            self.playback_changed.notify_all();
            if let Some((exit, update)) = update {
                exit.publish(update);
            }
            vec![video, audio]
        } else {
            Vec::new()
        }
    }

    pub(super) fn stop_video_process(&self) -> Result<(), PreviewEngineError> {
        let handles = take_process_handles(&self.process);
        stop_process_handles(self.cleanup, handles)
    }

    pub(super) fn stop_audio_process(&self) -> Result<(), PreviewEngineError> {
        *lock_pending_audio_start(&self.pending_audio_start) = None;
        let handles = take_process_handles(&self.audio_process);
        stop_process_handles(self.cleanup, handles)
    }

    pub(super) fn take_audio_handles_for_exit(
        &self,
        exit: &Arc<AudioProcessExit>,
    ) -> Option<ProcessHandles> {
        let mut state = lock_process(&self.audio_process);
        if !state
            .audio_exit
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, exit))
        {
            return None;
        }
        let update = state.record_audio_exit();
        let handles = state.take_handles();
        drop(state);
        if let Some((exit, update)) = update {
            exit.publish(update);
        }
        Some(handles)
    }

    pub(super) fn reap_finished_processes(&self) {
        let video_finished = self.reap_finished_process(&self.process, true);
        if video_finished {
            let _ = self.stop_audio_process();
        }
        self.reap_finished_process(
            &self.audio_process,
            self.config.source_kind == PreviewSourceKind::Audio,
        );
    }

    pub(super) fn reap_finished_process(
        &self,
        process: &Mutex<RunningProcessState>,
        mark_ended: bool,
    ) -> bool {
        let mut state = lock_process(process);
        let Some(child) = state.child.as_mut() else {
            return false;
        };
        let Ok(Some(status)) = child.try_wait() else {
            return false;
        };
        let exit_update = state
            .audio_exit
            .as_ref()
            .map(|exit| (Arc::clone(exit), exit.record_exit(status)));

        // Retain every unfinished reader with the session. Audio may still
        // contain prewarmed PCM; video/stderr can still have inherited writers.
        // Natural exit polling must never join either kind of live worker.
        if state
            .stdout_worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
            || state
                .stderr_worker
                .as_ref()
                .is_some_and(|worker| !worker.is_finished())
        {
            drop(state);
            if let Some((exit, update)) = exit_update {
                exit.publish(update);
            }
            return false;
        }

        state.child = None;
        let stdout_worker = state.stdout_worker.take();
        let stderr_worker = state.stderr_worker.take();
        state.audio_start = None;
        state.audio_exit = None;
        state.stop_requested = None;
        drop(state);

        if let Some((exit, update)) = exit_update {
            exit.publish(update);
        }

        join_worker(stdout_worker);
        join_worker(stderr_worker);
        if mark_ended {
            let mut playback = lock_playback(&self.playback);
            if !playback.failed {
                playback.playing = false;
                playback.ended = true;
            }
            drop(playback);
            self.playback_changed.notify_all();
        }
        true
    }
}

pub(super) fn stop_process_handles(
    cleanup: &CleanupBroker,
    handles: ProcessHandles,
) -> Result<(), PreviewEngineError> {
    cleanup.retire(handles)
}

pub(super) fn take_process_handles(process: &Mutex<RunningProcessState>) -> ProcessHandles {
    let mut state = lock_process(process);
    let update = state.record_audio_exit();
    let handles = state.take_handles();
    drop(state);
    if let Some((exit, update)) = update {
        exit.publish(update);
    }
    handles
}

impl RunningProcessState {
    fn record_audio_exit(
        &mut self,
    ) -> Option<(Arc<AudioProcessExit>, super::audio_exit::AudioExitUpdate)> {
        let exit = self.audio_exit.as_ref()?;
        let status = self.child.as_mut()?.try_wait().ok()??;
        Some((Arc::clone(exit), exit.record_exit(status)))
    }

    pub(super) const fn take_handles(&mut self) -> ProcessHandles {
        ProcessHandles {
            child: self.child.take(),
            stdout_worker: self.stdout_worker.take(),
            stderr_worker: self.stderr_worker.take(),
            stop_requested: self.stop_requested.take(),
            audio_start: self.audio_start.take(),
            audio_exit: self.audio_exit.take(),
        }
    }
}

impl Drop for RunningPreviewProcess {
    fn drop(&mut self) {
        let _ = self.stop_running_processes();
    }
}

/// Starts an `FFmpeg`-backed preview runtime.
///
/// # Errors
///
/// Returns an error when the initial preview frame cannot be rendered or the
/// `FFmpeg` executable cannot be launched.
pub(in crate::preview_engine) fn start_ffmpeg_preview_process(
    config: &PreviewSessionConfig,
    frame_store: LatestFrameStore,
    metrics: PreviewRuntimeMetricsStore,
    cancelled: Arc<AtomicBool>,
) -> Result<(RunningPreviewProcess, PreviewDimensions, f64), PreviewEngineError> {
    let executable = media_worker_executable();
    let mut process = RunningPreviewProcess::new(config.clone(), frame_store, metrics, executable)?;
    process.cancelled = cancelled;
    let dimensions = if matches!(
        config.source_kind,
        PreviewSourceKind::Video | PreviewSourceKind::Image
    ) {
        process.render_single_frame(initial_start_seconds(config), true)?
    } else {
        config.target_dimensions()
    };

    Ok((process, dimensions, config.duration_seconds))
}

pub(super) fn spawn_stderr_worker(
    stderr: impl Read + Send + 'static,
    lines: Arc<Mutex<VecDeque<String>>>,
    stop_requested: Arc<AtomicBool>,
) -> Result<JoinHandle<()>, PreviewEngineError> {
    spawn_stderr_worker_with_completion(stderr, lines, stop_requested, || {})
}

pub(super) fn spawn_stderr_worker_with_completion(
    stderr: impl Read + Send + 'static,
    lines: Arc<Mutex<VecDeque<String>>>,
    stop_requested: Arc<AtomicBool>,
    on_complete: impl FnOnce() + Send + 'static,
) -> Result<JoinHandle<()>, PreviewEngineError> {
    thread::Builder::new()
        .name("frame-preview-ffmpeg-stderr".to_string())
        .spawn(move || {
            let mut stderr = stderr;
            let mut chunk = [0_u8; 8192];
            let mut pending = Vec::with_capacity(4096);
            while !stop_requested.load(Ordering::Acquire) {
                let count = match stderr.read(&mut chunk) {
                    Ok(0) => {
                        if !pending.is_empty() {
                            push_stderr_bytes(&lines, &pending);
                        }
                        break;
                    }
                    Ok(count) => count,
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                for &byte in &chunk[..count] {
                    if byte == b'\n' {
                        push_stderr_bytes(&lines, &pending);
                        pending.clear();
                    } else if pending.len() < 4096 {
                        pending.push(byte);
                    }
                }
            }
            on_complete();
        })
        .map_err(|err| PreviewEngineError::Ffmpeg(format!("failed to spawn stderr worker: {err}")))
}

fn push_stderr_bytes(lines: &Arc<Mutex<VecDeque<String>>>, bytes: &[u8]) {
    let decoded = String::from_utf8_lossy(bytes);
    let decoded = decoded.trim_end_matches('\r');
    let mut end = decoded.len().min(4096);
    while !decoded.is_char_boundary(end) {
        end -= 1;
    }
    push_stderr_line(lines, decoded[..end].to_owned());
}

pub(super) fn report_audio_error(
    lines: &Arc<Mutex<VecDeque<String>>>,
    generation: u64,
    message: String,
) {
    if crate::preview_engine::metrics::preview_runtime_metrics_enabled() {
        use std::io::Write;
        let _ = writeln!(
            std::io::stderr().lock(),
            "frame preview audio [generation={generation}]: {message}"
        );
    }
    push_stderr_line(lines, message);
}

pub(super) fn push_stderr_line(lines: &Arc<Mutex<VecDeque<String>>>, line: String) {
    let mut lines = lock_stderr(lines);
    if lines.len() >= STDERR_RING_LINES {
        let _ = lines.pop_front();
    }
    lines.push_back(line);
}

pub(super) fn stderr_detail(stderr: &str) -> String {
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!(": {trimmed}")
    }
}

pub(super) fn join_worker(worker: Option<JoinHandle<()>>) {
    if let Some(worker) = worker {
        let _ = worker.join();
    }
}

pub(super) fn lock_process(
    state: &Mutex<RunningProcessState>,
) -> MutexGuard<'_, RunningProcessState> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn lock_stderr(lines: &Mutex<VecDeque<String>>) -> MutexGuard<'_, VecDeque<String>> {
    lines
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_keeps_a_playing_generation_without_starting_another_process() {
        let _fixture = crate::preview_engine::ffmpeg_backend::test_support::process_fixture();
        let config = PreviewSessionConfig {
            file_id: "already-playing".into(),
            path: "/missing/preview.mp4".into(),
            source_kind: PreviewSourceKind::Video,
            source_width: Some(160),
            source_height: Some(90),
            source_is_palette: false,
            source_sample_aspect_ratio: None,
            request_token: 0,
            source_clock: frame_core::source_timing::ResolvedSourceClock::Unknown,
            preview_burn_clock: None,
            selected_audio_track: None,
            duration_seconds: 2.0,
            max_width: 320,
            max_height: 180,
            fps: 30,
            conversion_config: crate::conversion_runner::core_config_from_gpui(
                &crate::settings::ConversionConfig::default(),
            ),
        };
        let process = RunningPreviewProcess::new(
            config,
            LatestFrameStore::new(),
            PreviewRuntimeMetricsStore::new(),
            "/missing/ffmpeg".into(),
        )
        .unwrap();
        {
            let mut playback = lock_playback(&process.playback);
            playback.generation = 7;
            playback.playing = true;
        }

        process.resume().expect("Play must not spawn FFmpeg again");

        assert_eq!(lock_playback(&process.playback).generation, 7);
        assert_eq!(process.metrics.snapshot().video_process_spawns, 0);
    }

    #[test]
    fn failed_audio_retry_clamps_to_source_or_trim_end_and_uses_a_new_generation() {
        let _fixture = crate::preview_engine::ffmpeg_backend::test_support::process_fixture();
        for (trim_end, expected_seconds) in [(None, 12.499), (Some("00:00:04.000"), 3.999)] {
            let mut config = super::super::tests::preview_config();
            config.source_kind = PreviewSourceKind::Audio;
            config.source_width = None;
            config.source_height = None;
            config.conversion_config.end_time = trim_end.map(str::to_owned);
            let process = RunningPreviewProcess::new(
                config,
                LatestFrameStore::new(),
                PreviewRuntimeMetricsStore::new(),
                "/missing/ffmpeg".into(),
            )
            .unwrap();
            {
                let mut clock = lock_playback(&process.playback);
                clock.last_frame_seconds = 50.0;
                clock.fail_generation(0);
            }
            assert!(process.parked_generation_at(50.0).is_none());
            assert!(
                (process
                    .playback_reader()
                    .snapshot(12.5, true)
                    .position_seconds
                    - 50.0)
                    .abs()
                    < f64::EPSILON
            );
            process
                .resume()
                .expect("silent audio retry uses the real generation lifecycle");
            let clock = lock_playback(&process.playback);
            assert_eq!(clock.generation, 1);
            assert!(!clock.failed);
            assert!(clock.playing);
            assert!((clock.base_seconds - expected_seconds).abs() < f64::EPSILON);
            drop(clock);
        }
    }

    #[cfg(unix)]
    #[test]
    fn reaping_an_audio_failure_does_not_turn_it_into_natural_eof() {
        let _fixture = crate::preview_engine::ffmpeg_backend::test_support::process_fixture();
        let mut config = super::super::tests::preview_config();
        config.source_kind = PreviewSourceKind::Audio;
        let process = RunningPreviewProcess::new(
            config,
            LatestFrameStore::new(),
            PreviewRuntimeMetricsStore::new(),
            "/missing/ffmpeg".into(),
        )
        .unwrap();
        process.fail_audio_output_for_test();
        let mut child = std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        child.wait().unwrap();
        lock_process(&process.audio_process).child = Some(child);
        assert!(process.reap_finished_process(&process.audio_process, true));
        let playback = process.playback_reader().snapshot(12.5, true);
        assert!(!playback.playing);
        assert!(playback.position_seconds.abs() < f64::EPSILON);
        assert!(process.failed());
        assert!(!process.ended());
    }
}

#[cfg(test)]
mod bounded_stderr_tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn stderr_worker_checks_stop_between_chunks_without_newlines() {
        struct LongLine {
            calls: Arc<AtomicUsize>,
            stop: Arc<AtomicBool>,
        }
        impl Read for LongLine {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                let call = self.calls.fetch_add(1, Ordering::SeqCst);
                if call == 100 {
                    return Ok(0);
                }
                buffer.fill(b'x');
                self.stop.store(true, Ordering::Release);
                Ok(buffer.len())
            }
        }
        let calls = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let lines = Arc::new(Mutex::new(VecDeque::new()));
        spawn_stderr_worker(
            LongLine {
                calls: Arc::clone(&calls),
                stop: Arc::clone(&stop),
            },
            lines,
            stop,
        )
        .unwrap()
        .join()
        .unwrap();
        assert!(
            calls.load(Ordering::Acquire) <= 2,
            "stderr drain ignored cancellation until line end"
        );
    }

    #[test]
    fn stderr_worker_bounds_each_line_and_preserves_later_diagnostics() {
        let mut bytes = vec![b'x'; 256 * 1024];
        bytes.extend_from_slice(b"\nlast diagnostic\n");
        let lines = Arc::new(Mutex::new(VecDeque::new()));
        spawn_stderr_worker(
            std::io::Cursor::new(bytes),
            Arc::clone(&lines),
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap()
        .join()
        .unwrap();
        let lines = lock_stderr(&lines);
        assert!(
            lines.iter().all(|line| line.len() <= 4096),
            "one stderr line escaped its buffer limit"
        );
        assert_eq!(lines.back().map(String::as_str), Some("last diagnostic"));
        drop(lines);
    }
}

#[cfg(test)]
mod cancellation_guard_tests {
    use super::*;

    #[test]
    fn cancellation_guard_prevents_a_completed_frame_from_being_published() {
        let _fixture = crate::preview_engine::ffmpeg_backend::test_support::process_fixture();
        let process = RunningPreviewProcess::new(
            super::super::tests::preview_config(),
            LatestFrameStore::new(),
            PreviewRuntimeMetricsStore::new(),
            "/missing/ffmpeg".into(),
        )
        .unwrap();
        let frame = crate::preview_engine::rendered_frame_from_bgra_payload(1, 1, 4, 0, vec![0; 4])
            .unwrap();
        process.cancelled.store(true, Ordering::Release);
        process.publish_frame_for_generation(frame, std::time::Duration::ZERO, 0);
        assert!(
            process.frame_store.latest().is_none(),
            "cancelled preview published a stale completed frame"
        );
    }
}

#[cfg(all(test, unix))]
mod reaping_cleanup_tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn finished_video_reaping_preserves_inherited_pipe_ownership_without_joining() {
        let _fixture = crate::preview_engine::ffmpeg_backend::test_support::process_fixture();
        let process = Arc::new(
            RunningPreviewProcess::new(
                super::super::tests::preview_config(),
                LatestFrameStore::new(),
                PreviewRuntimeMetricsStore::new(),
                "/missing/ffmpeg".into(),
            )
            .unwrap(),
        );
        let mut child = crate::process_launch::spawn(
            Command::new("sh")
                .args(["-c", "sleep 3 & exit 0"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped()),
        )
        .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stderr_worker = spawn_stderr_worker(
            child.stderr.take().unwrap(),
            Arc::clone(&process.stderr),
            Arc::clone(&stop),
        )
        .unwrap();
        child.wait().unwrap();
        *lock_process(&process.process) = RunningProcessState {
            child: Some(child),
            stderr_worker: Some(stderr_worker),
            stop_requested: Some(stop),
            ..RunningProcessState::default()
        };
        let (done_tx, done_rx) = mpsc::channel();
        let reaping = Arc::clone(&process);
        let worker = thread::spawn(move || {
            done_tx
                .send(reaping.reap_finished_process(&reaping.process, true))
                .unwrap();
        });
        let result = done_rx.recv_timeout(Duration::from_millis(200));
        worker.join().unwrap();
        assert!(!result.expect("reaping must not join a reader whose inherited pipe remains open"));
        assert!(lock_process(&process.process).stderr_worker.is_some());
        assert!(process.stop_running_processes().is_err());
        let deadline = Instant::now() + Duration::from_secs(4);
        while process.cleanup.check_admission().is_err() {
            assert!(
                Instant::now() < deadline,
                "retired reaper ownership did not finish"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}
