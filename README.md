<div align="center">
  <img src="./icon.png" width="256" height="256" alt="Frame Icon" />
  <h1>Frame</h1>
</div>

<div align="center">
  <img src="https://img.shields.io/badge/GPUI--CE-native-2d3748?style=flat-square" alt="GPUI-CE" />
  <img src="https://img.shields.io/badge/Rust-Edition_2024-black?style=flat-square&logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/FFmpeg-runtime-007808?style=flat-square&logo=ffmpeg" alt="FFmpeg" />
  <img src="https://img.shields.io/badge/license-GPL--3.0-green?style=flat-square" alt="License" />
  <a href="https://github.com/sponsors/66HEX">
    <img src="https://img.shields.io/badge/Sponsor-GitHub-pink?style=flat-square&logo=githubsponsors" alt="GitHub Sponsors" />
  </a>
</div>

**Frame** is a native media conversion utility built in Rust. It provides a
desktop interface for local media conversion, with granular control over video,
audio, image, subtitle, and metadata settings. The application uses a GPUI-CE
front end, a Rust conversion planner and an isolated worker linked to the FFmpeg
libraries. The worker inspects, filters, encodes and muxes media.

<br />
<div align="center">
  <img src="./preview.png" alt="Frame Application Preview" width="800" />
</div>
<br />

> [!WARNING]
> **Unsigned Application Notice**
> Since the application is currently not Developer ID or certificate signed, your
> operating system may flag it:
>
> - **macOS:** Release artifacts are ad-hoc signed but not notarized. The system
>   can flag the app and bundled binaries with a quarantine attribute. To run the
>   app, remove the attribute manually after installing it:
>   ```bash
>   xattr -dr com.apple.quarantine /Applications/Frame.app
>   ```
> - **Windows:** Windows SmartScreen may prevent the application from starting.
>   Click **"More info"** and then **"Run anyway"** to proceed.

## GitHub Sponsors

If Frame helps you, consider supporting the project on GitHub Sponsors:

[**Sponsor Frame**](https://github.com/sponsors/66HEX)

Current funding goals:

- **Apple Developer Program:** `$99/year` to sign and notarize macOS builds.
- **Microsoft code-signing certificate:** estimated `$300-$700/year` to sign
  Windows builds and reduce SmartScreen friction.

Sponsor contributions are used first for these release-signing costs.

See [GitHub Sponsors](https://github.com/sponsors/66HEX) for full sponsorship
details, tier suggestions, and a launch checklist.

## Features

### Media Conversion Core

- **Media Types:** Video, audio, and image sources.
- **Supported Source Files:**
  - **Video:** `mp4`, `mov`, `mkv`, `avi`, `webm`, `mpg`, `mpeg`, `ts`, `mts`, `m2t`, `m2ts`, `gif`
  - **Audio:** `mp3`, `m4a`, `wav`, `flac`, `opus`
  - **Image:** `png`, `jpg`, `jpeg`, `webp`, `bmp`, `tif`, `tiff`, `avif`,
    `heic`, `heif`
- **Supported Output Formats:**
  - **Video:** `mp4`, `mkv`, `webm`, `mov`, `m2t` (188-byte MPEG-TS), `mts`
    and `m2ts` (192-byte M2TS), `gif`
  - **Audio:** `mp3`, `m4a`, `wav`, `flac`, `opus`
  - **Image:** `png`, `jpg`, `webp`, `bmp`, `tiff`, `jxl`
- **Video Encoders:**
  - `libx264` (H.264 / AVC)
  - `libx265` (H.265 / HEVC)
  - `vp9` (Google VP9)
  - `prores` (Apple ProRes)
  - `libsvtav1` (SVT-AV1)
  - `mpeg2video` (MPEG-2 Video for transport streams)
  - `gif` palette output
  - **Hardware Acceleration:** macOS supports VideoToolbox (H.264 and HEVC).
    Windows supports NVIDIA NVENC (H.264, HEVC and AV1) and AMD AMF (HEVC).
    Linux supports VA-API (H.264, HEVC and AV1). Available codecs and profiles
    depend on your GPU and driver.
- **Image Encoders:** `png`, `mjpeg` (JPEG), `libwebp` (WebP), `bmp`, `tiff`,
  `libjxl` (JPEG XL).
- **Audio Encoders:** `aac`, `ac3`, `libopus`, `mp3`, `mp2`, `alac`, `flac`,
  `pcm_s16le`, Blu-ray `pcm_bluray`, plus optional `libfdk_aac` when available.
- **Bitrate Control:** CRF, target bitrate, audio VBR where supported, and
  codec-specific presets.
- **Video Processing:** Resolution presets, custom dimensions, FPS conversion,
  pixel format selection, scaling, crop, rotate, flip, and image overlay.
- **Video Filters:** Brightness, contrast, saturation, gamma, hue, color
  temperature, sharpen, Gaussian blur, denoise, deband, vignette, grayscale,
  and deinterlace controls.
- **GIF Controls:** Frame rate, color count, dithering, and loop count.
- **Audio Controls:** Codec, bitrate, VBR quality, channel layout, volume, and
  explicit per-track selection; only checked source tracks are exported.
- **Audio Filters:** Normalize, limiter, compressor, bass, treble, high-pass,
  low-pass, noise reduction, de-esser, and stereo width controls.
- **Subtitles:** Explicit stream selection (only checked source tracks are exported),
  `.srt` / `.ass` / `.vtt` burn-in with font,
  size, color, outline, and position controls; selectable text sidecars for
  MP4/MOV/MKV/WebM; and `.sup`/PGS, DVB subtitle, DVB teletext, ARIB caption,
  and HDMV subtitle workflows for M2T/MTS/M2TS. M2T converts bitmap PGS/DVDSub
  to standard DVB subtitles instead of private data.
- **Metadata:** Preserve, clean, or replace generic metadata fields, plus
  MPEG-TS/M2TS program service name and provider metadata read from libavformat programs.
- **Metadata Probing:** Source inspection through the isolated `frame-media` worker.

### Architecture & Workflow

- **Native UI:** GPUI-CE application shell, custom titlebar, workspace/logs
  views, settings panels, and shared UI primitives.
- **Shared Conversion Core:** `frame-core` owns FFmpeg arguments, media rules,
  probing types, filter construction, and validation logic.
- **Concurrent Processing:** Rust task controller for queueing and limiting
  simultaneous media workers.
- **Real-time Telemetry:** Worker progress and log events are parsed and shown
  in the app while conversions run.
- **Runtime Binaries:** The desktop app launches its sibling `frame-media`. It reads
  codec and filter capabilities from the libraries loaded by that worker.

## Repository Layout

This repository contains the native application and the [Frame website](website/README.md),
including its public documentation. Each uses its own toolchain and lockfile.

| Directory | Responsibility |
| --- | --- |
| `frame-app/` | Native desktop application and bundled assets |
| `frame-core/` | Conversion logic and media compatibility rules |
| `frame-updater/` | Signed update verification and installation helper |
| `website/` | SvelteKit landing page, user documentation, and Cloudflare Worker |
| `tooling/`, `script/`, `packaging/` | CI generation, release tooling, and native packages |
| `vendor/` | Vendored native dependencies |
| `docs/` | Ignored local engineering notes and migration records |

Cargo commands run from the repository root. Website commands run from `website/`
or use `pnpm --dir website`; Node.js is not needed to build the desktop application.
The website's original history is preserved under the signed Git tag
`archive/website-pre-monorepo`.

## Technical Stack

### Native Application

- **Language:** Rust Edition 2024.
- **UI:** GPUI-CE.
- **Native Dialogs:** `rfd`, with extension filtering for supported media and
  subtitle files.
- **Assets:** Embedded SVG icons, bundled Overused Grotesk font, and native app
  icon resources for macOS, Windows, and Linux packages.

### Conversion Core

- **Media worker:** libavformat, libavcodec, libavfilter, libswscale, libswresample and libavutil.
- **Serialization:** `serde`, `serde_json`.
- **Error Handling:** `thiserror`.
- **Media Rules:** Shared JSON compatibility matrix consumed by Rust code.

## Installation

### Download Prebuilt Binaries

The easiest way to get started is to download the latest release for your
platform directly from GitHub. Frame requires macOS Monterey 12.0 or later
on both Intel and Apple Silicon Macs.

[**Download Latest Release**](https://github.com/66HEX/frame/releases)

> **Note:** Since the application is not yet code-signed, you may need to
> manually approve it in your system settings.

### Automatic Updates

Native release builds include a signed-manifest updater. Frame checks the latest
GitHub Release manifest, verifies its Ed25519 signature and the SHA-256 hash of
the selected platform asset, then installs through a small bundled helper.

### WinGet (Windows)

Frame is available in the official WinGet repository under the `66HEX.Frame`
identifier.

```powershell
winget install --id 66HEX.Frame -e
```

To update:

```powershell
winget upgrade --id 66HEX.Frame -e
```

### Homebrew (macOS & Linux)

Frame is available through the custom Homebrew tap on macOS (DMG, with
quarantine removed automatically) and Linux (AppImage):

```bash
brew install 66HEX/frame/frame
```

### Flathub (Linux)

The production Flatpak is distributed through Flathub under
`io.github._66HEX.Frame`. The Flathub build links the media worker against the Freedesktop media libraries.

```bash
flatpak install flathub io.github._66HEX.Frame
```

To update:

```bash
flatpak update io.github._66HEX.Frame
```

### Nixpkgs (Linux)

Frame is available as [`frame-media-converter` in Nixpkgs](https://github.com/NixOS/nixpkgs/blob/nixos-unstable/pkgs/by-name/fr/frame-media-converter/package.nix)
on `nixos-unstable`, for x86_64 and aarch64 Linux. The package uses the Nixpkgs media libraries, and Nix manages application updates.

With Nix installed and the [`nix-command` and `flakes` features enabled](https://nix.dev/concepts/flakes#running-commands),
run Frame without installing it in your profile:

```bash
nix run github:NixOS/nixpkgs/nixos-unstable#frame-media-converter
```

To install it in your user profile:

```bash
nix profile add github:NixOS/nixpkgs/nixos-unstable#frame-media-converter
```

Older Nix versions use `nix profile install` in place of `nix profile add`.
Launch the installed application with `frame`. To update it:

```bash
nix profile upgrade frame-media-converter
```

If your profile contains multiple copies, check the entry name with
`nix profile list`. For declarative NixOS installation, see the
[Nixpkgs installation guide](https://framegui.app/docs/installation#nixpkgs).

### Build from Source

If you prefer to build the application yourself or want to contribute, follow
these steps.

**1. Prerequisites**

- **Rust:** [Install Rust](https://www.rust-lang.org/tools/install)
- **Platform toolchain:** a C/C++ build toolchain and native desktop libraries
  required by Rust and GPUI-CE on your operating system.

**2. Clone the Repository**

```bash
git clone https://github.com/66HEX/frame.git
cd frame
```

**3. Prepare the media SDK**

Install the FFmpeg development headers and libraries for your target, including
the codecs you intend to use. Set `FFMPEG_DIR` to the SDK prefix or configure
pkg-config for the six libraries listed above. For a custom SDK, the local
loader also needs its shared libraries. Add the SDK's `bin` to `PATH` on
Windows, or its `lib` to `LD_LIBRARY_PATH` on Linux. macOS debug builds
record the SDK's library path. Native packaging uses pinned SDKs and stages
their libraries with the worker. See the [feature and platform matrix](MEDIA_MIGRATION.md)
for the test commands.

**4. Run or Build**

- **Development:**

  ```bash
  cargo xtask run
  ```

- **Production Build:**

  ```bash
  cargo xtask build --release
  ```

- **Regenerate release workflows:**

  ```bash
  cargo xtask workflows
  ```

- **macOS DMG:**

  ```bash
  cargo install cargo-bundle
  cargo xtask bundle macos
  ```

- **Linux tarball with `.desktop` metadata and hicolor icons:**

  ```bash
  cargo xtask bundle linux
  ```

- **Windows installer:**

  ```powershell
  cargo xtask bundle windows
  ```

  The release binary embeds the Frame `.ico` resource during the normal Cargo
  build so Explorer and the taskbar can resolve the application icon.

## Development Checks

Run the native checks before submitting application or release-tooling changes:

```bash
cargo xtask ci
```

For the website, use Node 24 and the pinned pnpm version in
[`website/package.json`](website/package.json):

```bash
pnpm --dir website install --frozen-lockfile
pnpm --dir website check
pnpm --dir website test
pnpm --dir website build
```

See [website setup and deployment](website/README.md) and the
[contribution guide](CONTRIBUTING.md) for the complete workflow.

## Star History

<a href="https://www.star-history.com/?repos=66HEX%2Fframe&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=66HEX/frame&type=date&theme=dark&legend=top-left&sealed_token=qQ6hXCFpFbLB0xQ3VJWBpqgd-1jWExYh5y8PjqpU_0neCRaXvspFp3hJVBWGu2bE8OFZNI3XkEOY_jXujwlg62x69RUZXxVTdCFMG-dc9-vEkFW5PmLD6yZ26l8w3zNRAyTRisu5PC1Bk5UY_k7P-YUkwvSwXbTQg8MXFhjeTGJS9FPo8OsSIlmS_6en" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=66HEX/frame&type=date&legend=top-left&sealed_token=qQ6hXCFpFbLB0xQ3VJWBpqgd-1jWExYh5y8PjqpU_0neCRaXvspFp3hJVBWGu2bE8OFZNI3XkEOY_jXujwlg62x69RUZXxVTdCFMG-dc9-vEkFW5PmLD6yZ26l8w3zNRAyTRisu5PC1Bk5UY_k7P-YUkwvSwXbTQg8MXFhjeTGJS9FPo8OsSIlmS_6en" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=66HEX/frame&type=date&legend=top-left&sealed_token=qQ6hXCFpFbLB0xQ3VJWBpqgd-1jWExYh5y8PjqpU_0neCRaXvspFp3hJVBWGu2bE8OFZNI3XkEOY_jXujwlg62x69RUZXxVTdCFMG-dc9-vEkFW5PmLD6yZ26l8w3zNRAyTRisu5PC1Bk5UY_k7P-YUkwvSwXbTQg8MXFhjeTGJS9FPo8OsSIlmS_6en" />
 </picture>
</a>

## Acknowledgments & Third-Party Code

- **FFmpeg**: Licensed under [GPLv3](https://www.ffmpeg.org/legal.html).
- **GPUI-CE**: Native Rust UI framework used by Frame.

## License

The native application and core use GPLv3. See [LICENSE](LICENSE).
The website retains its own [MIT template license](website/LICENSE);
fonts, icons, screenshots, and branding have the terms listed in
[the website's third-party notices](website/THIRD_PARTY_NOTICES.md).
