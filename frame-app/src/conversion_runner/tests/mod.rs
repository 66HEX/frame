#![expect(
    clippy::float_cmp,
    reason = "Conversion runner tests compare exact parsed metadata fixture values."
)]

use super::*;
use crate::settings::{
    AudioFiltersConfig, CropSettings, DeinterlaceMode, DelogoConfig, DenoiseMode,
    ExternalSubtitleTrack, FilterStrength, FilterValue, LensCorrectionConfig, LoudnormPreset,
    Lut3dConfig, Lut3dInterpolation, MetadataConfig, MetadataMode, ProcessingMode, SharpenMode,
    VideoColorFiltersConfig, VideoFiltersConfig,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use support::*;

mod alac;
mod completion;
mod config;
mod controller;
mod ffmpeg;
mod opus;
mod paths;
mod progress;

mod support;
