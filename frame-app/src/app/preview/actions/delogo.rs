use crate::app::input::FrameTextInputKind;
use crate::app::preview::crop::{crop_base_dimensions, preview_transform_controls_enabled};
use crate::app::preview::panel::PreviewDelogoRenderState;
use crate::app::preview::state::{DelogoDraft, PreviewCropDragState};
use crate::app::root::FrameRoot;
use crate::numeric::rounded_f64_to_u32;
use crate::preview::{
    CropRect, DragHandle, Point as PreviewPoint, RectDragBounds, clamp_move_or_resize_rect,
};
use crate::settings::{
    ConversionConfig, DelogoConfig, SourceMetadata, apply_video_delogo, is_audio_only_container,
    normalize_delogo_config, post_crop_frame_dimensions,
};

impl FrameRoot {
    pub(in crate::app) fn delogo_preview_edit_allowed(
        &self,
        metadata: Option<&SourceMetadata>,
        config: &ConversionConfig,
    ) -> bool {
        !self.file_queue.selected_file_locked()
            && !self.update_installation_in_progress()
            && !config.processing_mode.copies_video()
            && !is_audio_only_container(&config.container)
            && preview_transform_controls_enabled(
                metadata,
                config,
                self.file_queue.selected_file_locked(),
            )
            && self.available_filters.delogo
            && post_crop_frame_dimensions(config, metadata)
                .is_some_and(|(width, height)| width >= 3 && height >= 3)
            && crop_base_dimensions(metadata, &config.rotation).is_some()
    }

    pub(in crate::app) fn preview_delogo_render_state(&self) -> PreviewDelogoRenderState {
        PreviewDelogoRenderState {
            request_epoch: self.preview_ui.runtime_request_generation,
            frame_ready: self.preview_edit_frame_ready(),
            delogo_mode: self.preview_ui.delogo_mode,
            draft: self.preview_ui.draft_delogo,
        }
    }

    pub(in crate::app) fn sync_preview_delogo_for_selection(
        &mut self,
        selected_file_id: Option<&str>,
        metadata: Option<&SourceMetadata>,
        config: &ConversionConfig,
    ) {
        if self.preview_ui.delogo_file_id.as_deref() != selected_file_id {
            self.preview_ui.delogo_file_id = selected_file_id.map(str::to_string);
            self.cancel_delogo_preview_mode();
            return;
        }
        let _ = self.sync_active_preview_delogo(metadata, config);
    }

    pub(in crate::app) fn suspend_unsupported_preview_delogo(&mut self) -> bool {
        if !self.preview_ui.delogo_mode {
            return false;
        }
        let metadata = self.selected_source_metadata();
        let Some(config) = self.selected_config().cloned() else {
            return self.cancel_delogo_preview_mode();
        };
        self.sync_active_preview_delogo(metadata.as_ref(), &config)
    }

    fn sync_active_preview_delogo(
        &mut self,
        metadata: Option<&SourceMetadata>,
        config: &ConversionConfig,
    ) -> bool {
        if !self.preview_ui.delogo_mode {
            return false;
        }
        if !self.delogo_preview_edit_allowed(metadata, config) {
            return self.cancel_delogo_preview_mode();
        }
        let Some((frame_width, frame_height)) = post_crop_frame_dimensions(config, metadata) else {
            return self.cancel_delogo_preview_mode();
        };
        if let Some(mut draft) = self.preview_ui.draft_delogo
            && (draft.frame_width != frame_width || draft.frame_height != frame_height)
        {
            normalize_delogo_config(&mut draft.delogo, Some((frame_width, frame_height)));
            draft.frame_width = frame_width;
            draft.frame_height = frame_height;
            draft.rect = delogo_norm_rect(draft.delogo, frame_width, frame_height);
            self.preview_ui.draft_delogo = Some(draft);
            self.preview_ui.delogo_drag = None;
            return true;
        }
        false
    }

    pub(in crate::app) fn toggle_selected_delogo_mode(&mut self) -> bool {
        if self.preview_ui.delogo_mode {
            self.cancel_delogo_preview_mode()
        } else {
            self.enter_delogo_preview_mode()
        }
    }

    pub(in crate::app) fn enter_delogo_preview_mode(&mut self) -> bool {
        let metadata = self.selected_source_metadata();
        let Some(config) = self.selected_config().cloned() else {
            return false;
        };
        if !self.delogo_preview_edit_allowed(metadata.as_ref(), &config) {
            return false;
        }
        for kind in [
            FrameTextInputKind::DelogoX,
            FrameTextInputKind::DelogoY,
            FrameTextInputKind::DelogoWidth,
            FrameTextInputKind::DelogoHeight,
        ] {
            self.commit_delogo_input(kind);
        }
        let Some(config) = self.selected_config() else {
            return false;
        };
        let Some((frame_width, frame_height)) =
            post_crop_frame_dimensions(config, metadata.as_ref())
        else {
            return false;
        };
        if frame_width < 3 || frame_height < 3 {
            return false;
        }
        let mut delogo = config.video_filters.delogo;
        delogo.enabled = true;
        normalize_delogo_config(&mut delogo, Some((frame_width, frame_height)));
        let draft = DelogoDraft {
            rect: delogo_norm_rect(delogo, frame_width, frame_height),
            delogo,
            frame_width,
            frame_height,
        };

        self.cancel_selected_auto_crop();
        self.preview_ui.crop_mode = false;
        self.preview_ui.crop_options.popover = None;
        self.preview_ui.draft_crop = None;
        self.preview_ui.crop_drag = None;
        if self.preview_ui.overlay.overlay_mode() {
            let _ = self.set_selected_overlay_mode(false);
        }

        self.preview_ui.delogo_mode = true;
        self.preview_ui.draft_delogo = Some(draft);
        self.preview_ui.delogo_drag = None;
        true
    }

    pub(in crate::app) const fn cancel_delogo_preview_mode(&mut self) -> bool {
        let changed = self.preview_ui.delogo_mode
            || self.preview_ui.draft_delogo.is_some()
            || self.preview_ui.delogo_drag.is_some();
        self.preview_ui.delogo_mode = false;
        self.preview_ui.draft_delogo = None;
        self.preview_ui.delogo_drag = None;
        changed
    }

    pub(in crate::app) fn apply_selected_delogo(&mut self) -> bool {
        if !self.preview_ui.delogo_mode
            || self.file_queue.selected_file_locked()
            || self.update_installation_in_progress()
        {
            return false;
        }
        let Some(draft) = self.preview_ui.draft_delogo else {
            return false;
        };

        self.clear_delogo_input_drafts();
        let mut next = draft.delogo;
        next.enabled = true;
        let _ = self.update_selected_config_with_metadata(|config, metadata| {
            apply_video_delogo(config, next, metadata)
        });
        self.preview_ui.delogo_mode = false;
        self.preview_ui.draft_delogo = None;
        self.preview_ui.delogo_drag = None;
        true
    }

    pub(in crate::app) fn apply_preview_delogo_drag(
        &mut self,
        handle: DragHandle,
        point: PreviewPoint,
    ) -> bool {
        if !self.preview_ui.delogo_mode || !self.preview_edit_frame_ready() {
            return false;
        }
        let Some(current) = self.preview_ui.draft_delogo else {
            return false;
        };
        if current.frame_width < 3 || current.frame_height < 3 {
            return false;
        }

        let drag_state = match self.preview_ui.delogo_drag {
            Some(state) if state.handle == handle => state,
            _ => {
                let state = PreviewCropDragState {
                    handle,
                    start_rect: current.rect,
                    start_point: point,
                };
                self.preview_ui.delogo_drag = Some(state);
                state
            }
        };

        let width_f64 = f64::from(current.frame_width);
        let height_f64 = f64::from(current.frame_height);
        let bounded = clamp_move_or_resize_rect(
            drag_state.start_rect,
            handle,
            point.x - drag_state.start_point.x,
            point.y - drag_state.start_point.y,
            RectDragBounds {
                min_x: 1.0 / width_f64,
                min_y: 1.0 / height_f64,
                max_x: f64::from(current.frame_width - 1) / width_f64,
                max_y: f64::from(current.frame_height - 1) / height_f64,
                min_width: 1.0 / width_f64,
                min_height: 1.0 / height_f64,
            },
        );

        let next_delogo = delogo_from_norm_rect(
            bounded,
            handle,
            delogo_from_start_rect(drag_state.start_rect, current),
            current.frame_width,
            current.frame_height,
        );
        let next = DelogoDraft {
            rect: delogo_norm_rect(next_delogo, current.frame_width, current.frame_height),
            delogo: next_delogo,
            frame_width: current.frame_width,
            frame_height: current.frame_height,
        };
        let changed = self.preview_ui.draft_delogo != Some(next);
        self.preview_ui.draft_delogo = Some(next);
        changed
    }

    pub(in crate::app) const fn end_preview_delogo_drag(&mut self) -> bool {
        let had_drag = self.preview_ui.delogo_drag.is_some();
        self.preview_ui.delogo_drag = None;
        had_drag
    }

    pub(in crate::app) fn adjust_preview_delogo_from_keyboard(
        &mut self,
        handle: DragHandle,
        key: &str,
        large_step: bool,
    ) -> bool {
        if !self.preview_ui.delogo_mode || !self.preview_edit_frame_ready() {
            return false;
        }
        let Some(current) = self.preview_ui.draft_delogo else {
            return false;
        };
        if current.frame_width < 3 || current.frame_height < 3 {
            return false;
        }
        let Some((dx, dy)) = delogo_keyboard_pixel_delta(handle, key, large_step) else {
            return false;
        };

        let mut next = current.delogo;
        if handle == DragHandle::Move {
            let max_x = current.frame_width.saturating_sub(1 + next.width).max(1);
            let max_y = current.frame_height.saturating_sub(1 + next.height).max(1);
            next.x = next.x.saturating_add_signed(dx).clamp(1, max_x);
            next.y = next.y.saturating_add_signed(dy).clamp(1, max_y);
        } else {
            let (x, width) = nudge_axis_span(
                next.x,
                next.width,
                current.frame_width,
                handle.includes_west(),
                handle.includes_east(),
                dx,
            );
            let (y, height) = nudge_axis_span(
                next.y,
                next.height,
                current.frame_height,
                handle.includes_north(),
                handle.includes_south(),
                dy,
            );
            next.x = x;
            next.y = y;
            next.width = width;
            next.height = height;
        }
        normalize_delogo_config(&mut next, Some((current.frame_width, current.frame_height)));
        let updated = DelogoDraft {
            rect: delogo_norm_rect(next, current.frame_width, current.frame_height),
            delogo: next,
            frame_width: current.frame_width,
            frame_height: current.frame_height,
        };
        let changed = self.preview_ui.draft_delogo != Some(updated);
        self.preview_ui.draft_delogo = Some(updated);
        changed
    }
}

pub(super) fn delogo_norm_rect(
    delogo: DelogoConfig,
    frame_width: u32,
    frame_height: u32,
) -> CropRect {
    CropRect {
        x: f64::from(delogo.x) / f64::from(frame_width),
        y: f64::from(delogo.y) / f64::from(frame_height),
        width: f64::from(delogo.width) / f64::from(frame_width),
        height: f64::from(delogo.height) / f64::from(frame_height),
    }
}

fn delogo_from_start_rect(start_rect: CropRect, current: DelogoDraft) -> DelogoConfig {
    let mut delogo = DelogoConfig {
        enabled: true,
        x: rounded_f64_to_u32(start_rect.x * f64::from(current.frame_width)),
        y: rounded_f64_to_u32(start_rect.y * f64::from(current.frame_height)),
        width: rounded_f64_to_u32(start_rect.width * f64::from(current.frame_width)),
        height: rounded_f64_to_u32(start_rect.height * f64::from(current.frame_height)),
    };
    normalize_delogo_config(
        &mut delogo,
        Some((current.frame_width, current.frame_height)),
    );
    delogo
}

fn delogo_from_norm_rect(
    rect: CropRect,
    handle: DragHandle,
    base: DelogoConfig,
    frame_width: u32,
    frame_height: u32,
) -> DelogoConfig {
    let width_f64 = f64::from(frame_width);
    let height_f64 = f64::from(frame_height);
    let mut next = if handle == DragHandle::Move {
        let max_x = frame_width.saturating_sub(1 + base.width).max(1);
        let max_y = frame_height.saturating_sub(1 + base.height).max(1);
        DelogoConfig {
            enabled: true,
            x: rounded_f64_to_u32(rect.x * width_f64).clamp(1, max_x),
            y: rounded_f64_to_u32(rect.y * height_f64).clamp(1, max_y),
            width: base.width,
            height: base.height,
        }
    } else {
        let (x, width) = resolve_axis_span(
            base.x,
            base.width,
            rect.x * width_f64,
            rect.width * width_f64,
            frame_width,
            handle.includes_west(),
            handle.includes_east(),
        );
        let (y, height) = resolve_axis_span(
            base.y,
            base.height,
            rect.y * height_f64,
            rect.height * height_f64,
            frame_height,
            handle.includes_north(),
            handle.includes_south(),
        );
        DelogoConfig {
            enabled: true,
            x,
            y,
            width,
            height,
        }
    };
    normalize_delogo_config(&mut next, Some((frame_width, frame_height)));
    next
}

fn resolve_axis_span(
    base_start: u32,
    base_len: u32,
    cand_start: f64,
    cand_len: f64,
    frame_extent: u32,
    adjust_start: bool,
    adjust_end: bool,
) -> (u32, u32) {
    let max_coord = frame_extent.saturating_sub(1);
    if adjust_start && !adjust_end {
        let end = base_start.saturating_add(base_len).clamp(2, max_coord);
        let start = rounded_f64_to_u32(cand_start).clamp(1, end - 1);
        (start, end - start)
    } else if adjust_end && !adjust_start {
        let start = base_start.clamp(1, max_coord.saturating_sub(1).max(1));
        let end = rounded_f64_to_u32(cand_start + cand_len).clamp(start + 1, max_coord);
        (start, end - start)
    } else {
        (base_start, base_len)
    }
}

fn nudge_axis_span(
    start: u32,
    len: u32,
    frame_extent: u32,
    adjust_start: bool,
    adjust_end: bool,
    delta: i32,
) -> (u32, u32) {
    let max_coord = frame_extent.saturating_sub(1);
    if adjust_start && !adjust_end {
        let end = start.saturating_add(len).clamp(2, max_coord);
        let next_start = start.saturating_add_signed(delta).clamp(1, end - 1);
        (next_start, end - next_start)
    } else if adjust_end && !adjust_start {
        let next_end = start
            .saturating_add(len)
            .saturating_add_signed(delta)
            .clamp(start + 1, max_coord);
        (start, next_end - start)
    } else {
        (start, len)
    }
}

fn delogo_keyboard_pixel_delta(
    handle: DragHandle,
    key: &str,
    large_step: bool,
) -> Option<(i32, i32)> {
    let step = if large_step { 10 } else { 1 };
    let horizontal = handle == DragHandle::Move || handle.includes_east() || handle.includes_west();
    let vertical = handle == DragHandle::Move || handle.includes_north() || handle.includes_south();
    match key {
        "left" if horizontal => Some((-step, 0)),
        "right" if horizontal => Some((step, 0)),
        "up" if vertical => Some((0, -step)),
        "down" if vertical => Some((0, step)),
        _ => None,
    }
}
