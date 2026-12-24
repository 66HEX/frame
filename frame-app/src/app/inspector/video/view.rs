use crate::app::inspector::state::SettingsVideoInputFocuses;
use crate::app::inspector::video::encoding::{
    settings_video_encoder_section, settings_video_hw_section, settings_video_nvenc_section,
    settings_video_pixel_format_section, settings_video_preset_section,
    settings_video_quality_section, settings_video_videotoolbox_section,
};
use crate::app::inspector::video::geometry::{
    settings_video_fps_section, settings_video_gif_colors_section,
    settings_video_gif_dither_section, settings_video_gif_loop_section,
    settings_video_resolution_section, settings_video_scaling_section,
};
use crate::app::root::FrameRoot;
use crate::i18n::Locale;
use crate::settings::{
    ConversionConfig, is_gif_container, is_hardware_video_codec, is_nvenc_video_codec,
    is_videotoolbox_video_codec,
};
use crate::theme;
use frame_core::capabilities::AvailableEncoders;
use gpui::prelude::*;
use gpui::{Context, Window};

#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "The declarative video tab keeps its conditional sections in the same order as the UI."
)]
pub(in crate::app) fn settings_video_tab(
    locale: Locale,
    config: &ConversionConfig,
    settings_disabled: bool,
    available_encoders: &AvailableEncoders,
    hardware_capabilities: &crate::capabilities::HardwareCapabilities,
    capabilities_loading: bool,
    focuses: SettingsVideoInputFocuses<'_>,
    palette: &'static theme::ThemePalette,
    window: &mut Window,
    cx: &mut Context<FrameRoot>,
) -> gpui::Div {
    let is_gif_mode = is_gif_container(&config.container);
    let resolution = settings_video_resolution_section(
        locale,
        config,
        settings_disabled || focuses.resolution_locked,
        focuses.width,
        focuses.height,
        palette,
        window,
        cx,
    );
    let content = crate::app::inspector::panel::settings_fields_grid()
        .child(settings_video_scaling_section(
            locale,
            config,
            settings_disabled,
            palette,
            window,
            cx,
        ))
        .child(settings_video_fps_section(
            locale,
            config,
            settings_disabled,
            palette,
            window,
            cx,
        ));

    if is_gif_mode {
        let controls = content
            .child(settings_video_gif_colors_section(
                locale,
                config,
                settings_disabled,
                palette,
                window,
                cx,
            ))
            .child(settings_video_gif_dither_section(
                locale,
                config,
                settings_disabled,
                palette,
                window,
                cx,
            ))
            .child(settings_video_gif_loop_section(
                locale,
                config,
                settings_disabled,
                focuses.gif_loop,
                palette,
                window,
                cx,
            ));
        return crate::app::components::frame_field_group()
            .child(resolution)
            .child(controls);
    }

    let encoder = settings_video_encoder_section(
        locale,
        config,
        settings_disabled,
        available_encoders,
        hardware_capabilities,
        capabilities_loading,
        palette,
        window,
        cx,
    );
    let controls = crate::app::inspector::panel::settings_fields_grid()
        .child(settings_video_pixel_format_section(
            locale,
            config,
            hardware_capabilities,
            settings_disabled,
            palette,
            window,
            cx,
        ))
        .when(
            !is_videotoolbox_video_codec(&config.video_codec)
                && !frame_core::codec::requires_video_bitrate(&config.video_codec)
                && config.video_codec != "prores",
            |this| {
                this.child(settings_video_preset_section(
                    locale,
                    config,
                    settings_disabled,
                    palette,
                    window,
                    cx,
                ))
            },
        );
    crate::app::components::frame_field_group()
        .child(resolution)
        .child(content)
        .child(encoder)
        .child(controls)
        .when(config.video_codec != "prores", |this| {
            this.child(settings_video_quality_section(
                locale,
                config,
                settings_disabled,
                focuses.bitrate,
                palette,
                window,
                cx,
            ))
        })
        .when(is_nvenc_video_codec(&config.video_codec), |this| {
            this.child(settings_video_nvenc_section(
                locale,
                config,
                settings_disabled,
                palette,
                window,
                cx,
            ))
        })
        .when(is_videotoolbox_video_codec(&config.video_codec), |this| {
            this.child(settings_video_videotoolbox_section(
                locale,
                config,
                settings_disabled,
                palette,
                window,
                cx,
            ))
        })
        .when(is_hardware_video_codec(&config.video_codec), |this| {
            this.child(settings_video_hw_section(
                locale,
                config,
                settings_disabled,
                palette,
                window,
                cx,
            ))
        })
}
