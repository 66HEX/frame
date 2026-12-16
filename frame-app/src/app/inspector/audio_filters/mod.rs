//! Audio filter inspector and its range controls.

mod controls;
mod range;
mod spec;
#[cfg(test)]
mod tests;
mod view;

pub(in crate::app) use view::settings_audio_filters_tab;
