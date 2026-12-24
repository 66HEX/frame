use crate::app::root::FrameRoot;
use crate::i18n::Message;
use gpui::{Context, PromptButton, PromptLevel, Window};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum ResultAction {
    Open,
    Reveal,
}

impl ResultAction {
    pub(super) const fn message(self) -> Message {
        match self {
            Self::Open => Message::QueueResultOpen,
            Self::Reveal => Message::QueueResultReveal,
        }
    }

    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Open => "open-result",
            Self::Reveal => "reveal-result",
        }
    }

    fn dispatch(self, path: &Path, cx: &gpui::App) {
        #[cfg(test)]
        {
            tests::record_result_action(
                cx,
                match self {
                    Self::Open => "open",
                    Self::Reveal => "reveal",
                },
                path,
            );
        }
        #[cfg(not(test))]
        match self {
            Self::Open => cx.open_with_system(path),
            Self::Reveal => cx.reveal_path(path),
        }
    }
}

impl FrameRoot {
    pub(super) fn open_completed_result(
        &self,
        file_id: &str,
        action: ResultAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self
            .file_queue
            .file_by_id(file_id)
            .and_then(crate::file_queue::FileItem::completed_output_path)
            .map(PathBuf::from)
        else {
            return;
        };
        let locale = self.appearance.language.locale();
        let (title, detail) = match std::fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                action.dispatch(&path, cx);
                return;
            }
            result => {
                let (title, first, last) = match result {
                    Ok(_) => (
                        Message::ResultNotFile,
                        Message::ResultNotFileHint,
                        Message::ResultRetry,
                    ),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                        Message::ResultNotFound,
                        Message::ResultNotFoundHint,
                        Message::ResultRetry,
                    ),
                    Err(error) => (
                        Message::ResultUnavailable,
                        Message::ResultAccessHint {
                            path: path.display().to_string(),
                            error: error.to_string(),
                        },
                        Message::ResultCheck,
                    ),
                };
                let detail = if matches!(first, Message::ResultAccessHint { .. }) {
                    format!("{}\n{}", locale.text(first), locale.text(last))
                } else {
                    format!(
                        "{}\n{}\n{}",
                        locale.text(first),
                        path.display(),
                        locale.text(last)
                    )
                };
                (locale.text(title), detail)
            }
        };
        let response = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&detail),
            &[PromptButton::cancel(locale.text(Message::Cancel))],
            cx,
        );
        cx.spawn(async move |_, _| {
            let _ = response.await;
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
