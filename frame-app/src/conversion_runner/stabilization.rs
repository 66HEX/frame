//! Checks optional libav filters required by the selected export.

use super::controller::ConversionProcessController;
use crate::capabilities::detect_available_filters_with_control;
use frame_core::capabilities::AvailableFilters;
use frame_core::media_filters::is_speed_active;
use frame_core::media_rules::{container_supports_audio, is_image_container};
use frame_core::types::{ConversionConfig, DenoiseMode, SharpenMode};
use frame_core::utils::is_audio_only_container;
use frame_core::{error::ConversionError, events::ConversionEvent};

struct FilterRequirement {
    required: bool,
    supported: fn(&AvailableFilters) -> bool,
    error_message: &'static str,
}

const fn req(
    required: bool,
    supported: fn(&AvailableFilters) -> bool,
    error_message: &'static str,
) -> FilterRequirement {
    FilterRequirement {
        required,
        supported,
        error_message,
    }
}

fn visual_filter_requirements(config: &ConversionConfig) -> [FilterRequirement; 12] {
    let is_audio_only = is_audio_only_container(&config.container);
    let is_image = is_image_container(&config.container);
    let visual = !is_audio_only && !config.copies_video();
    let video = visual && !is_image;
    let speed = is_speed_active(config) && (25..=400).contains(&config.speed.value);
    let vf = &config.video_filters;
    let has_subtitles = config
        .subtitle_burn_path
        .as_deref()
        .is_some_and(|path| !path.trim().is_empty());
    let has_lut3d = config
        .lut3d
        .as_ref()
        .is_some_and(|lut| lut.enabled && !lut.path.trim().is_empty());

    [
        req(
            visual && has_subtitles,
            |f| f.subtitles,
            "This media runtime does not support subtitle burn-in. Remove the burn-in subtitle file before exporting.",
        ),
        req(
            video && vf.stabilization_enabled,
            |f| f.deshake,
            "This build of Frame does not support video stabilization. Turn off Stabilize video before exporting.",
        ),
        req(
            visual && has_lut3d,
            |f| f.lut3d,
            "This build of Frame does not support 3D LUTs. Turn off 3D LUT before exporting.",
        ),
        req(
            visual && vf.sharpen.enabled && vf.sharpen_mode == SharpenMode::Adaptive,
            |f| f.cas,
            "This build of Frame does not support adaptive sharpening (CAS). Switch sharpen mode or turn off Sharpen before exporting.",
        ),
        req(
            video && vf.denoise_enabled && vf.denoise_mode == DenoiseMode::Temporal,
            |f| f.atadenoise,
            "This build of Frame does not support temporal denoising (atadenoise). Switch denoise mode or turn off Denoise before exporting.",
        ),
        req(
            visual && vf.denoise_enabled && vf.denoise_mode == DenoiseMode::HighQuality,
            |f| f.nlmeans,
            "This build of Frame does not support high-quality denoising (nlmeans). Switch denoise mode or turn off Denoise before exporting.",
        ),
        req(
            visual && vf.deblock.enabled,
            |f| f.deblock,
            "This build of Frame does not support deblocking. Turn off Deblock before exporting.",
        ),
        req(
            video && vf.detelecine_enabled,
            |f| f.fieldmatch && f.decimate,
            "This build of Frame does not support inverse telecine (fieldmatch/decimate). Turn off Detelecine before exporting.",
        ),
        req(
            visual
                && vf.lens_correction.enabled
                && (vf.lens_correction.k1 != 0 || vf.lens_correction.k2 != 0),
            |f| f.lenscorrection,
            "This build of Frame does not support lens distortion correction. Turn off Lens correction before exporting.",
        ),
        req(
            visual && vf.delogo.enabled && vf.delogo.width > 0 && vf.delogo.height > 0,
            |f| f.delogo,
            "This build of Frame does not support logo removal (delogo). Turn off Delogo before exporting.",
        ),
        req(
            video && speed,
            |f| f.setpts,
            "This build of Frame does not support video playback speed adjustment (setpts). Reset Speed to 100% before exporting.",
        ),
        req(
            video
                && ((vf.fade_in_tenths.enabled && vf.fade_in_tenths.value > 0)
                    || (vf.fade_out_tenths.enabled && vf.fade_out_tenths.value > 0)),
            |f| f.fade,
            "This build of Frame does not support video fade transitions. Turn off Video fade before exporting.",
        ),
    ]
}

fn audio_filter_requirements(config: &ConversionConfig) -> [FilterRequirement; 5] {
    let audio = container_supports_audio(&config.container) && !config.copies_audio();
    let speed = is_speed_active(config) && (25..=400).contains(&config.speed.value);
    let af = &config.audio_filters;

    [
        req(
            audio && speed,
            |f| f.atempo,
            "This build of Frame does not support audio playback speed adjustment (atempo). Reset Speed to 100% before exporting.",
        ),
        req(
            audio
                && ((af.fade_in_tenths.enabled && af.fade_in_tenths.value > 0)
                    || (af.fade_out_tenths.enabled && af.fade_out_tenths.value > 0)),
            |f| f.afade,
            "This build of Frame does not support audio fade transitions. Turn off Audio fade before exporting.",
        ),
        req(
            audio && af.dynamic_normalize_enabled,
            |f| f.dynaudnorm,
            "This build of Frame does not support dynamic audio normalization (dynaudnorm). Turn off Dynamic normalize before exporting.",
        ),
        req(
            audio && af.silence_remove.enabled,
            |f| f.silenceremove,
            "This build of Frame does not support silence removal. Turn off Silence remove before exporting.",
        ),
        req(
            audio && af.de_click.enabled,
            |f| f.adeclick,
            "This build of Frame does not support audio de-click (adeclick). Turn off De-click before exporting.",
        ),
    ]
}

pub(super) fn check_with_control(
    config: &ConversionConfig,
    executable: &str,
    id: &str,
    controller: &ConversionProcessController,
    emit: &mut impl FnMut(ConversionEvent),
) -> Result<bool, ConversionError> {
    let result = check_support(config, executable, || controller.is_cancelled(id));
    if controller.take_cancelled(id)? {
        super::runner::emit_cancelled_task(id, emit);
        return Ok(false);
    }
    result?;
    Ok(true)
}

fn check_support(
    config: &ConversionConfig,
    executable: &str,
    cancelled: impl Fn() -> bool,
) -> Result<(), ConversionError> {
    let visual = visual_filter_requirements(config);
    let audio = audio_filter_requirements(config);
    if !visual.iter().chain(&audio).any(|req| req.required) {
        return Ok(());
    }
    let available =
        detect_available_filters_with_control(executable, cancelled).map_err(|error| {
            ConversionError::InvalidInput(format!(
                "Could not verify export filter support. Try again before exporting. {error}"
            ))
        })?;
    for req in visual.into_iter().chain(audio) {
        if req.required && !(req.supported)(&available) {
            return Err(ConversionError::InvalidInput(req.error_message.into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
