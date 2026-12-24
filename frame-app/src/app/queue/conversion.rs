use crate::app::root::FrameRoot;
use crate::conversion_events::all_conversions_settled;
use crate::conversion_runner::{
    conversion_task_from_file, disambiguate_output_paths, run_planned_batch,
};
use crate::file_filters::source_kind_for_extension;
use crate::file_queue::{FileItem, FileStatus};
use crate::notifications::conversion_finished_notification_for_task_ids;
use crate::settings::{SourceKind, SourceMetadata, normalize_output_config};
use frame_core::events::ConversionEvent;
use gpui::Context;
use gpui::prelude::*;
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

impl FrameRoot {
    pub(in crate::app) fn queue_selected_conversion_tasks(
        &mut self,
    ) -> Vec<frame_core::types::ConversionTask> {
        if self.update_installation_in_progress() {
            return Vec::new();
        }
        let Some(output_directory) = self
            .default_output_directory
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned())
        else {
            return Vec::new();
        };
        self.normalize_selected_actionable_conversion_configs();

        let pending_ids = self
            .file_queue
            .files()
            .iter()
            .filter(|file| {
                file.is_selected_for_conversion && file.status.is_actionable_for_conversion()
            })
            .map(|file| file.id.clone())
            .collect::<Vec<_>>();
        // A queued retry must accept cancellation before its background worker
        // starts, even if the previous attempt already published its output.
        if let Err(error) = self
            .conversion_processes
            .begin_queued_attempts(&pending_ids)
        {
            for id in pending_ids {
                self.log_conversion_control_error(&id, "queue", &error);
            }
            return Vec::new();
        }

        let mut tasks = self
            .file_queue
            .queue_selected_pending_conversions()
            .iter()
            .map(|file| conversion_task_from_file(file, &output_directory))
            .collect::<Vec<_>>();
        disambiguate_output_paths(&mut tasks);

        for task in &tasks {
            self.conversion_events.clear_encoding_stats(&task.id);
            let Some(output_name) = task.output_name.as_ref() else {
                continue;
            };
            let Some(file) = self
                .file_queue
                .files_mut()
                .iter_mut()
                .find(|file| file.id == task.id)
            else {
                continue;
            };
            if file.output_name != *output_name {
                file.output_name.clone_from(output_name);
            }
        }

        tasks
    }
    pub(in crate::app) fn start_selected_conversions(
        &mut self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_processing || self.update_installation_in_progress() {
            return;
        }

        let tasks = self.queue_selected_conversion_tasks();
        if tasks.is_empty() {
            self.active_conversion_task_ids.clear();
            return;
        }

        self.active_conversion_task_ids = tasks.iter().map(|task| task.id.clone()).collect();
        self.is_processing = true;
        self.preflight_conversion_batch(tasks, window, cx);
        cx.notify();
    }
    pub(in crate::app) fn spawn_conversion_batch(
        &self,
        tasks: Vec<frame_core::types::ConversionTask>,
        routes: std::collections::HashMap<String, frame_core::args::VideoRoute>,
        cx: &Context<Self>,
    ) {
        let generation = self.conversion_batch_generation;
        let (tx, rx) = mpsc::channel();
        let controller = self.conversion_processes.clone();

        cx.background_spawn(async move {
            let result = run_planned_batch(tasks, routes, &controller, |event| {
                let _ = tx.send(event);
            });
            if let Err(error) = result {
                eprintln!("Conversion batch failed: {error}");
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                let mut is_disconnected = false;
                loop {
                    match rx.try_recv() {
                        Ok(event) => {
                            if this
                                .update(cx, |root, cx| {
                                    if root.apply_batch_event(generation, event) {
                                        cx.notify();
                                    }
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => {
                            is_disconnected = true;
                            break;
                        }
                    }
                }

                if is_disconnected {
                    this.update(cx, |root, cx| {
                        if root.conversion_batch_generation == generation {
                            root.refresh_processing_state_from_queue();
                            cx.notify();
                        }
                    })
                    .ok();
                    return;
                }

                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
            }
        })
        .detach();
    }
    pub(in crate::app) fn pause_conversion_task(&mut self, id: &str) -> bool {
        if !self
            .file_queue
            .file_by_id(id)
            .is_some_and(|file| file.status == FileStatus::Converting)
        {
            return false;
        }

        match self.conversion_processes.pause_task(id) {
            Ok(()) => self.file_queue.pause_file(id),
            Err(error) => {
                self.log_conversion_control_error(id, "pause", &error);
                false
            }
        }
    }
    pub(in crate::app) fn resume_conversion_task(&mut self, id: &str) -> bool {
        if !self
            .file_queue
            .file_by_id(id)
            .is_some_and(|file| file.status == FileStatus::Paused)
        {
            return false;
        }

        match self.conversion_processes.resume_task(id) {
            Ok(()) => self.file_queue.resume_file(id),
            Err(error) => {
                self.log_conversion_control_error(id, "resume", &error);
                false
            }
        }
    }
    pub(in crate::app) fn cancel_conversion_task(&mut self, id: &str) -> bool {
        if !self
            .file_queue
            .file_by_id(id)
            .is_some_and(|file| file.status.can_be_cancelled())
        {
            return false;
        }

        match self.conversion_processes.cancel_task(id) {
            Ok(()) => self.file_queue.mark_file_cancelling(id),
            Err(error) => {
                self.log_conversion_control_error(id, "cancel", &error);
                false
            }
        }
    }
    pub(in crate::app) fn prepare_file_for_reconversion(&mut self, id: &str) -> bool {
        if self.update_installation_in_progress() {
            return false;
        }
        self.file_queue.prepare_file_for_reconversion(id)
    }
    pub(in crate::app) fn remove_file_from_queue(&mut self, id: &str) -> bool {
        if self.update_installation_in_progress() {
            return false;
        }
        let Some(status) = self.file_queue.file_by_id(id).map(|file| file.status) else {
            return false;
        };

        if status.can_be_cancelled()
            && let Err(error) = self.conversion_processes.cancel_task(id)
        {
            self.log_conversion_control_error(id, "cancel", &error);
            return false;
        }

        if self.file_queue.selected_file_id() == Some(id) {
            self.cancel_selected_auto_crop();
        }
        let removed = self.file_queue.remove_file(id).is_some();
        if removed {
            self.metadata_probes.cancel(id);
            self.source_metadata.remove(id);
            self.conversion_events.remove_logs(id);
            self.refresh_processing_state_from_queue();
        }

        removed
    }
    pub(in crate::app) fn log_conversion_control_error(
        &mut self,
        id: &str,
        action: &str,
        error: &frame_core::error::ConversionError,
    ) {
        self.conversion_events.apply_conversion_event(
            &mut self.file_queue,
            ConversionEvent::log(
                id.to_string(),
                format!("[ERROR] Failed to {action}: {error}"),
            ),
        );
    }
    pub(in crate::app) fn apply_batch_event(
        &mut self,
        generation: u64,
        event: ConversionEvent,
    ) -> bool {
        if generation != self.conversion_batch_generation {
            return false;
        }
        self.apply_conversion_event(event);
        true
    }

    pub(in crate::app) fn apply_conversion_event(&mut self, event: ConversionEvent) {
        let dialog_updated = self.encoding_stats_dialog.follows_event(&event);
        self.conversion_events
            .apply_conversion_event(&mut self.file_queue, event);
        if dialog_updated {
            self.refresh_encoding_stats_dialog();
        }
        self.refresh_processing_state_from_queue();
    }

    fn refresh_processing_state_from_queue(&mut self) {
        let was_processing = self.is_processing;
        self.is_processing = !all_conversions_settled(&self.file_queue);

        if was_processing && !self.is_processing {
            self.notify_active_conversion_batch_finished();
        }
    }

    fn notify_active_conversion_batch_finished(&mut self) {
        let summary = conversion_finished_notification_for_task_ids(
            &self.file_queue,
            &self.active_conversion_task_ids,
        );
        self.active_conversion_task_ids.clear();

        if let Some(summary) = summary {
            self.notifier
                .notify_conversion_finished(summary, self.appearance.language.locale());
        }
    }

    fn normalize_selected_actionable_conversion_configs(&mut self) {
        let metadata_by_file = self
            .file_queue
            .files()
            .iter()
            .filter(|file| {
                file.is_selected_for_conversion && file.status.is_actionable_for_conversion()
            })
            .map(|file| {
                (
                    file.id.clone(),
                    conversion_metadata_for_file(
                        file,
                        self.source_metadata.metadata_for(&file.id).cloned(),
                    ),
                )
            })
            .collect::<Vec<_>>();

        for file in self.file_queue.files_mut() {
            if !file.is_selected_for_conversion || !file.status.is_actionable_for_conversion() {
                continue;
            }

            let metadata = metadata_by_file
                .iter()
                .find(|(id, _)| id == &file.id)
                .and_then(|(_, metadata)| metadata.as_ref());
            normalize_output_config(&mut file.config, metadata);
        }
    }
}

fn conversion_metadata_for_file(
    file: &FileItem,
    metadata: Option<SourceMetadata>,
) -> Option<SourceMetadata> {
    metadata.or_else(|| {
        source_kind_from_file_extension(file).map(|media_kind| SourceMetadata {
            media_kind: Some(media_kind),
            ..SourceMetadata::default()
        })
    })
}

fn source_kind_from_file_extension(file: &FileItem) -> Option<SourceKind> {
    // Preserve the conversion fallback: only audio and images need inferred metadata.
    source_kind_for_extension(&file.original_format).filter(|kind| *kind != SourceKind::Video)
}
