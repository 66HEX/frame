#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use frame_app::app::launch_frame_app;
use frame_app::assets;
use frame_app::assets::FrameAssets;

fn main() {
    gpui_platform::application()
        .with_assets(FrameAssets)
        .run(|cx| {
            assets::load_frame_fonts(cx).expect("failed to load Frame fonts");
            launch_frame_app(cx);
        });
}
