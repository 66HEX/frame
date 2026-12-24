use crate::app::root::FrameRoot;
use crate::file_filters::is_supported_lut_path;
use crate::native_dialogs::{lut_file_dialog, pick_lut_file};
use crate::settings::apply_lut3d_path;
use gpui::{Context, Window};

impl FrameRoot {
    pub(in crate::app) fn prompt_lut3d_file(&self, window: &Window, cx: &Context<Self>) {
        if self.file_queue.selected_file_locked() || !self.available_filters.lut3d {
            return;
        }

        let dialog = lut_file_dialog(window, self.appearance.language.locale());
        cx.spawn(async move |this, cx| {
            let Some(path) = pick_lut_file(dialog).await else {
                return;
            };
            if !is_supported_lut_path(&path) {
                return;
            }
            let path = path.to_string_lossy().to_string();

            this.update(cx, |root, cx| {
                if root.update_selected_config(|config| apply_lut3d_path(config, Some(path))) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
